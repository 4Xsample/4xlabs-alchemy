//! Space accounting for managed media scratch files. An estimate is also an enforced writer ceiling.
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    fs,
    os::unix::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

pub const GIB: u64 = 1 << 30;
const HEADROOM: u64 = 64 << 20;

pub fn bound(input: u64) -> Result<u64> {
    input
        .checked_mul(2)
        .and_then(|n| n.checked_add(HEADROOM))
        .context("Mida de reserva fora de rang")
}

pub fn limit_file(cmd: &mut Command, limit: Option<u64>) {
    if let Some(bytes) = limit {
        // Child-only limit. No process-wide RLIMIT changes and no allocator in pre_exec.
        unsafe {
            cmd.pre_exec(move || {
                let cur = libc::rlimit {
                    rlim_cur: bytes,
                    rlim_max: bytes,
                };
                if libc::setrlimit(libc::RLIMIT_FSIZE, &cur) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
}

pub fn bytes(root: &Path) -> Result<u64> {
    let mut inodes = std::collections::HashSet::new();
    let mut total = 0u64;
    for e in walkdir::WalkDir::new(root).follow_links(false) {
        let e = match e {
            Ok(e) => e,
            Err(e)
                if e.io_error()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
            {
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        if e.file_type().is_file() {
            let m = match e.metadata() {
                Ok(m) => m,
                Err(e)
                    if e.io_error()
                        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
                {
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            if inodes.insert((m.dev(), m.ino())) {
                total = total
                    .checked_add(m.len())
                    .context("Mida del temporal fora de rang")?;
            }
        }
    }
    Ok(total)
}

pub fn cap(cfg: &Value) -> Result<u64> {
    let n = cfg["staging_limit_gib"].as_u64().unwrap_or(200);
    ensure!(
        (1..=16_384).contains(&n),
        "El límit temporal ha de ser entre 1 i 16.384 GiB"
    );
    Ok(n * GIB)
}

pub fn lock() -> Result<fs::File> {
    let dir = crate::config::base("STATE")?;
    crate::config::mkdir(&dir)?;
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("staging-budget.lock"))?;
    fs2::FileExt::try_lock_exclusive(&f).context(
        "Ja hi ha un lot o una actualització de metadades que utilitza el pressupost temporal",
    )?;
    Ok(f)
}

// Record scratch paths before writing any payload. A crash can leave bytes on a
// second volume; the next reservation still counts those bytes without scanning it.
fn ledger() -> Result<PathBuf> {
    Ok(crate::config::base("STATE")?.join("staging-scratch"))
}

pub fn track(path: &Path) -> Result<()> {
    use sha2::{Digest, Sha256};
    let p = path.canonicalize()?;
    let key = format!("{:x}", Sha256::digest(p.as_os_str().as_encoded_bytes()));
    let data = serde_json::to_vec(&p)?;
    crate::config::write(&ledger()?.join(format!("{key}.json")), &data, true)
}

fn total(root: Option<&Path>) -> Result<u64> {
    let mut roots = Vec::new();
    if let Some(root) = root {
        roots.push(root.to_owned());
    }
    let dir = ledger()?;
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.path().extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let p: PathBuf = serde_json::from_slice(&fs::read(entry.path())?)?;
            match p.symlink_metadata() {
                Ok(m) if !m.is_symlink() && (m.is_file() || m.is_dir()) => roots.push(p),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    fs::remove_file(entry.path())?;
                }
                Err(e) => return Err(e.into()),
                _ => anyhow::bail!("Temporal registrat canviat: {}", p.display()),
            }
        }
    }
    roots.sort_by_key(|p| p.components().count());
    let mut unique: Vec<PathBuf> = Vec::new();
    for p in roots {
        if !unique.iter().any(|r| p.starts_with(r)) {
            unique.push(p);
        }
    }
    unique.iter().try_fold(0u64, |sum, p| {
        sum.checked_add(bytes(p)?)
            .context("Mida temporal total fora de rang")
    })
}

pub struct Budget {
    root: Option<PathBuf>,
    cap: u64,
    reserved: Mutex<u64>,
    wake: Condvar,
}
pub struct Lease {
    budget: Arc<Budget>,
    size: u64,
}
impl Drop for Lease {
    fn drop(&mut self) {
        let mut r = self.budget.reserved.lock().unwrap();
        *r -= self.size;
        self.budget.wake.notify_all();
    }
}
impl Budget {
    pub fn from_config(cfg: &Value) -> Result<Arc<Self>> {
        let root = cfg["paths"]["tmp_staging"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(|s| {
                let p = Path::new(s);
                let canonical = match p.canonicalize() {
                    Ok(path) => path,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::NotFound
                            && p.is_absolute()
                            && p.parent().is_some()
                            && p.components()
                                .all(|c| !matches!(c, std::path::Component::ParentDir)) =>
                    {
                        return Ok(p.to_owned());
                    }
                    Err(e) => return Err(e.into()),
                };
                ensure!(
                    canonical.is_dir() && canonical.parent().is_some(),
                    "Arrel temporal no vàlida"
                );
                Ok::<_, anyhow::Error>(canonical)
            })
            .transpose()?;
        Ok(Arc::new(Self {
            root,
            cap: cap(cfg)?,
            reserved: Mutex::new(0),
            wake: Condvar::new(),
        }))
    }
    pub fn acquire(self: &Arc<Self>, size: u64, q: Option<&crate::queue::Shared>) -> Result<Lease> {
        ensure!(
            size <= self.cap,
            "Aquest fitxer necessita {size} bytes temporals, més que el límit de {} bytes",
            self.cap
        );
        loop {
            if let Some(q) = q {
                crate::queue::checkpoint(q)?;
            }
            let mut active = self.reserved.lock().unwrap();
            let used = total(self.root.as_deref())?;
            // Count all real staging files plus all outstanding reservations. Double-counting
            // already written bytes of active work is conservative and clears after completion.
            if used.saturating_add(*active).saturating_add(size) <= self.cap {
                *active += size;
                return Ok(Lease {
                    budget: self.clone(),
                    size,
                });
            }
            ensure!(
                *active > 0,
                "Pressupost temporal: {used} bytes ocupats + {size} reservats superarien {} bytes; no s’han esborrat dades",
                self.cap
            );
            let _waiting = self
                .wake
                .wait_timeout(active, Duration::from_secs(2))
                .unwrap();
        }
    }
}

#[test]
fn existing_files_and_child_writer_ceiling() -> Result<()> {
    let d = tempfile::tempdir()?;
    fs::write(d.path().join("already"), vec![0; 64])?;
    let b = Arc::new(Budget {
        root: Some(d.path().into()),
        cap: 100,
        reserved: Mutex::new(0),
        wake: Condvar::new(),
    });
    assert!(b.acquire(37, None).is_err());
    let lease = b.acquire(36, None)?;
    assert_eq!(*b.reserved.lock().unwrap(), 36);
    drop(lease);
    let path = d.path().join("bounded");
    let mut cmd = Command::new("dd");
    cmd.arg("if=/dev/zero")
        .arg(format!("of={}", path.display()))
        .args(["bs=4096", "count=2", "status=none"]);
    limit_file(&mut cmd, Some(4096));
    assert!(!cmd.status()?.success());
    assert_eq!(path.metadata()?.len(), 4096);
    Ok(())
}
