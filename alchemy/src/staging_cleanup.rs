//! Remove only managed files bound to a verified successful delivery.
use crate::storage::{stamp, sync};
use anyhow::{Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Staged {
    path: PathBuf,
    stamp: String,
}
impl Staged {
    pub fn record(path: &Path) -> Result<Self> {
        Ok(Self {
            path: path.to_owned(),
            stamp: stamp(path)?,
        })
    }
    pub fn remove(
        &self,
        root: &Path,
        original: Option<&Path>,
        published: &Path,
        published_stamp: &str,
    ) -> Result<()> {
        ensure!(
            Some(self.path.as_path()) != original
                && self.path != published
                && self.path.starts_with(root),
            "Neteja fora del staging gestionat"
        );
        ensure!(
            self.path.canonicalize()? == self.path
                && self.path.is_file()
                && stamp(&self.path)? == self.stamp,
            "Còpia temporal modificada; no s’esborrarà"
        );
        ensure!(
            stamp(published)? == published_stamp,
            "El fitxer publicat ha canviat; es conserva el temporal"
        );
        fs::remove_file(&self.path)?;
        sync(self.path.parent().unwrap())
    }
}

fn receipt(output: &Path) -> Result<PathBuf> {
    use sha2::{Digest, Sha256};
    let key = format!(
        "{:x}",
        Sha256::digest(output.as_os_str().as_encoded_bytes())
    );
    Ok(crate::config::base("STATE")?
        .join("staged-inputs")
        .join(format!("{key}.json")))
}

pub fn remember_input(output: &Path, input: &Staged) -> Result<()> {
    let info = serde_json::json!({"output":stamp(output)?,"path":input.path,"stamp":input.stamp});
    crate::config::write(&receipt(output)?, &serde_json::to_vec(&info)?, true)
}

pub fn input_for(output: &Path) -> Result<Option<Staged>> {
    use anyhow::Context;
    let path = receipt(output)?;
    if !path.try_exists()? {
        return Ok(None);
    }
    let info: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    let input = PathBuf::from(info["path"].as_str().context("Falta entrada registrada")?);
    if info["output"] != stamp(output)? || !input.try_exists()? {
        return Ok(None);
    }
    Ok(Some(Staged {
        path: input,
        stamp: info["stamp"]
            .as_str()
            .context("Falta empremta temporal")?
            .into(),
    }))
}

pub fn forget(output: &Path) -> Result<()> {
    let p = receipt(output)?;
    if p.try_exists()? {
        fs::remove_file(p)?;
    }
    Ok(())
}

#[test]
fn cleanup_preserves_changed_and_original_files() -> Result<()> {
    let t = tempfile::tempdir()?;
    let root = t.path().join("work");
    fs::create_dir(&root)?;
    let out = t.path().join("published");
    fs::write(&out, b"verified")?;
    let origin = t.path().join("download");
    fs::write(&origin, b"seed")?;
    let local = root.join("copy");
    fs::write(&local, b"verified")?;
    let copy = Staged::record(&local)?;
    let downloaded = Staged::record(&origin)?;
    assert!(
        downloaded
            .remove(&root, Some(&origin), &out, &stamp(&out)?)
            .is_err()
    );
    assert!(copy.remove(&root, Some(&origin), &out, "stale").is_err());
    copy.remove(&root, Some(&origin), &out, &stamp(&out)?)?;
    assert!(!local.exists());
    assert_eq!(fs::read(&origin)?, b"seed");
    assert_eq!(fs::read(&out)?, b"verified");
    Ok(())
}
