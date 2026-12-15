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
// Bind pending recategorisation to this exact verified file, not just its name.
use serde_json::{Value as V, json};
fn receipt(local: &Path) -> Result<std::path::PathBuf> {
    use sha2::{Digest, Sha256};
    let key = Sha256::digest(local.as_os_str().as_encoded_bytes());
    Ok(crate::config::base("STATE")?
        .join("pending-delivery")
        .join(format!("{key:x}.json")))
}
pub fn remember(local: &Path, j: &V) -> Result<()> {
    let r = json!({"stamp":stamp(local)?,"path":j["path"],"category":j["category"],"fingerprint":j["fingerprint"]});
    crate::config::write(&receipt(local)?, &serde_json::to_vec(&r)?, true)
}
pub fn confirm(cfg: &V, j: &V, local: &Path) -> Result<bool> {
    if j["direct"] == true
        && !j["disc"].is_object()
        && cfg["qbittorrent"]["enabled"] == true
        && cfg["qbittorrent"]["modify_torrent_category"] == true
    {
        crate::jobs::path(j)?;
        return crate::adapters::confirm(cfg, j);
    }
    if j["load"] != true
        || j["disc"].is_object()
        || cfg["qbittorrent"]["enabled"] != true
        || cfg["qbittorrent"]["modify_torrent_category"] != true
    {
        return Ok(false);
    }
    let file = receipt(local)?;
    if !file.try_exists()? {
        return Ok(false);
    }
    let mut origin: V = serde_json::from_slice(&std::fs::read(&file)?)?;
    ensure!(
        origin["stamp"] == stamp(local)? && origin["category"] == j["category"],
        "El resultat local ha canviat"
    );
    let src = crate::jobs::path(&origin)?;
    ensure!(src.starts_with(crate::storage::root(
        cfg,
        "torrent_base",
        j["category"].as_str().unwrap()
    )?));
    for key in ["import", "convert", "load"] {
        origin[key] = json!(true);
    }
    let sent = crate::adapters::confirm(cfg, &origin)?;
    if sent {
        std::fs::remove_file(file)?;
    }
    Ok(sent)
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
