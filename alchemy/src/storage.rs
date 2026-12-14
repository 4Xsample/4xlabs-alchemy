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
pub fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}
pub fn sync(p: &Path) -> Result<()> {
    fs::File::open(p)?.sync_all()?;
    Ok(())
}
pub fn transfer(src: &Path, dest: &Path) -> Result<()> {
    let initial = stamp(src)?;
    ensure!(src.is_file() && src != dest);
    let dir = dest.parent().context("Falta carpeta")?;
    mkdir(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    std::io::copy(&mut fs::File::open(src)?, &mut tmp)?;
    tmp.as_file().sync_all()?;
    ensure!(digest(src)? == digest(tmp.path())? && stamp(src)? == initial);
    tmp.persist_noclobber(dest)?;
    sync(dir)
}
#[test]
fn safe_transfer() -> Result<()> {
    let t = tempfile::tempdir()?;
    let a = t.path().join("a");
    let b = t.path().join("b");
    fs::write(&a, b"first")?;
    transfer(&a, &b)?;
    fs::write(&a, b"second")?;
    assert!(transfer(&a, &b).is_err());
    assert_eq!(fs::read(b)?, b"first");
    assert!(target(t.path(), Path::new("../bad")).is_err());
    std::os::unix::fs::symlink(&a, t.path().join("link"))?;
    assert!(target(t.path(), Path::new("link")).is_err());
    Ok(())
}
