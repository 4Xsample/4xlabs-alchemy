use crate::storage::{stamp, transfer, verify_copy};
use anyhow::{Result, ensure};
use std::path::Path;
/// Idempotent delivery. Keep output until retention has been approved.
pub fn deliver(q: Option<&crate::queue::Shared>, src: &Path, dest: &Path) -> Result<bool> {
    let initial = stamp(src)?;
    ensure!(src != dest && !dest.is_symlink() && src.is_file());
    if dest.try_exists()? {
        let published = stamp(dest)?;
        ensure!(
            dest.is_file()
                && verify_copy(q, src, "Verificació de la font")?
                    == verify_copy(q, dest, "Verificació del destí")?
                && stamp(src)? == initial
                && stamp(dest)? == published,
            "Conflicte al lliurament"
        );
        return Ok(false);
    }
    transfer(q, src, dest)?;
    ensure!(stamp(src)? == initial);
    Ok(true)
}
#[test]
fn resend_without_encoding() -> Result<()> {
    let d = tempfile::tempdir()?;
    let src = d.path().join("source");
    let dest = d.path().join("library/result");
    std::fs::write(&src, b"unchanged")?;
    assert!(deliver(None, &src, &dest)?);
    assert!(!deliver(None, &src, &dest)?);
    std::fs::write(&dest, b"other")?;
    assert!(deliver(None, &src, &dest).is_err());
    assert_eq!(std::fs::read(&src)?, b"unchanged");
    Ok(())
}
