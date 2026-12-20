use crate::config::{CATS, mkdir};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};
pub fn stamp(p: &Path) -> Result<String> {
    let m = p.symlink_metadata()?;
    ensure!(!m.is_symlink(), "Enllaç no admès");
    Ok(format!(
        "{:x}",
        Sha256::digest(format!(
            "{}:{}:{}:{}:{}:{}:{}",
            m.dev(),
            m.ino(),
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec()
        ))
    ))
}
pub fn root(cfg: &Value, base: &str, cat: &str) -> Result<PathBuf> {
    ensure!(CATS.contains(&cat));
    let p = Path::new(cfg["paths"][base].as_str().context("Falta ruta")?);
    let folder = cfg["categories"][cat].as_str().context("Falta categoria")?;
    ensure!(
        p.is_absolute()
            && p.parent().is_some()
            && !p.components().any(|c| c == Component::ParentDir)
    );
    ensure!(
        matches!(
            Path::new(folder).components().next(),
            Some(Component::Normal(_))
        ) && !folder.contains('/')
    );
    let dir = p.canonicalize()?.join(folder);
    ensure!(!dir.is_symlink());
    Ok(dir)
}
pub fn target(root: &Path, rel: &Path) -> Result<PathBuf> {
    ensure!(
        rel.components().all(|c| matches!(c, Component::Normal(_))) && rel.file_name().is_some()
    );
    let mut dest = root.to_owned();
    for c in rel.components() {
        dest.push(c);
        ensure!(!dest.is_symlink(), "No se segueixen enllaços");
    }
    Ok(dest)
}
#[cfg(test)]
pub fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}
pub fn sync(p: &Path) -> Result<()> {
    fs::File::open(p)?.sync_all()?;
    Ok(())
}
fn stream(
    q: Option<&crate::queue::Shared>,
    src: &Path,
    mut dest: impl std::io::Write,
    step: &str,
) -> Result<[u8; 32]> {
    use std::{io::Read, time::Instant};
    let mut file = fs::File::open(src)?;
    let total = file.metadata()?.len();
    let mut buf = vec![0; 1024 * 1024];
    let mut hash = Sha256::new();
    let mut done = 0u64;
    let start = Instant::now();
    let mut last = start;
    let mut yield_to_import = false;
    loop {
        if let Some(queue) = q {
            crate::queue::checkpoint(queue)?;
        }
        // Give the incoming copy a head start without waiting for it to finish.
        if yield_to_import {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ensure!(
            done.saturating_add(n as u64) <= total,
            "La font ha crescut durant la transferència"
        );
        dest.write_all(&buf[..n])?;
        hash.update(&buf[..n]);
        done += n as u64;
        if let Some(queue) = q
            && (done == n as u64 || done == total || last.elapsed().as_millis() >= 250)
        {
            last = Instant::now();
            let speed = done as f64 / start.elapsed().as_secs_f64().max(0.001);
            let eta = (total.saturating_sub(done) as f64 / speed) as u64;
            let mut state = queue.lock().unwrap();
            crate::queue::restore(&mut state);
            yield_to_import = state.status["phase"] == "load"
                && state.status["files"].as_array().is_some_and(|rows| {
                    rows.iter()
                        .any(|r| r["status"] == "running" && r["phase"] == "extract")
                });
            state.status["transfer"] =
                serde_json::json!({"step":step,"bytes":done,"total":total,"speed":speed});
            state.status["current_eta"] =
                serde_json::json!(format!("{}:{:02}", eta / 60, eta % 60));
            crate::queue::progress(&mut state, 100. * done as f64 / total.max(1) as f64);
        }
    }
    crate::diagnostics::log(
        2,
        "transfer",
        serde_json::json!({"step":step,"bytes":done,"expected":total,"seconds":start.elapsed().as_secs_f64()}),
    );
    ensure!(done == total, "Mida modificada durant la transferència");
    Ok(hash.finalize().into())
}
pub fn verify_copy(q: Option<&crate::queue::Shared>, p: &Path, step: &str) -> Result<[u8; 32]> {
    stream(q, p, std::io::sink(), step)
}
pub fn transfer(q: Option<&crate::queue::Shared>, src: &Path, dest: &Path) -> Result<()> {
    let initial = stamp(src)?;
    ensure!(src.is_file() && src != dest);
    let dir = dest.parent().context("Falta carpeta")?;
    mkdir(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    if q.is_some() {
        crate::staging_budget::track(tmp.path())?;
    }
    let digest = stream(q, src, &mut tmp, "Còpia")?;
    tmp.as_file().sync_all()?;
    let matching = digest == verify_copy(q, tmp.path(), "Verificació")?;
    let unchanged = stamp(src)? == initial;
    crate::diagnostics::log(
        if matching && unchanged { 3 } else { 0 },
        "transfer.integrity",
        serde_json::json!({"sha256_match":matching,"source_unchanged":unchanged}),
    );
    ensure!(
        matching && unchanged,
        "La còpia no coincideix amb l’original"
    );
    if let Some(queue) = q {
        crate::queue::checkpoint(queue)?;
    }
    tmp.persist_noclobber(dest)?;
    sync(dir)
}
#[test]
fn pause_stop_copy() -> Result<()> {
    use std::{
        sync::{Arc, Mutex},
        thread,
        time::Duration,
    };
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("source");
    let dst = dir.path().join("dest");
    fs::File::create(&src)?.set_len(64 * 1024 * 1024)?;
    let q = Arc::new(Mutex::new(crate::queue::Queue::open(
        dir.path().join("state"),
    )?));
    q.lock().unwrap().status =
        serde_json::json!({"pipeline":"running","files":[{"status":"running"}]});
    thread::scope(|s| -> Result<()> {
        let worker = s.spawn(|| transfer(Some(&q), &src, &dst));
        while !worker.is_finished() && q.lock().unwrap().status["transfer"].is_null() {
            thread::sleep(Duration::from_millis(1));
        }
        q.lock().unwrap().control("pause")?;
        thread::sleep(Duration::from_millis(60));
        let paused = q.lock().unwrap().status.clone();
        thread::sleep(Duration::from_millis(70));
        let stable = q.lock().unwrap().status.clone();
        q.lock().unwrap().control("stop")?;
        assert!(worker.join().unwrap().is_err());
        assert!(paused["files"][0]["progress"].as_f64().unwrap() > 0.);
        assert_eq!(paused, stable);
        Ok(())
    })?;
    assert!(!dst.exists());
    assert_eq!(dir.path().read_dir()?.count(), 2);
    Ok(())
}
#[test]
fn safe_transfer() -> Result<()> {
    let t = tempfile::tempdir()?;
    let a = t.path().join("a");
    let b = t.path().join("b");
    fs::write(&a, b"first")?;
    transfer(None, &a, &b)?;
    fs::write(&a, b"second")?;
    assert!(transfer(None, &a, &b).is_err());
    assert_eq!(fs::read(b)?, b"first");
    assert!(target(t.path(), Path::new("../bad")).is_err());
    std::os::unix::fs::symlink(&a, t.path().join("link"))?;
    assert!(target(t.path(), Path::new("link")).is_err());
    Ok(())
}
