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
// Older conversions lack a receipt. Reconstruct only a unique encoder mapping
// corroborated by the retained input; the encoded byte count is unrelated.
fn recover(cfg: &V, j: &V, local: &Path) -> Result<V> {
    use crate::storage::{root, target};
    let cat = j["category"].as_str().unwrap();
    let tmp = root(cfg, "tmp_staging", cat)?;
    let rel = local.strip_prefix(tmp.join(".processed"))?;
    let base = root(cfg, "torrent_base", cat)?;
    let parent = target(&base, rel)?.parent().unwrap().to_owned();
    let mut candidates = Vec::new();
    for entry in std::fs::read_dir(parent)? {
        let src = entry?.path();
        let ext = src
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let mut output = src.strip_prefix(&base)?.to_owned();
        match (cat, ext.as_str()) {
            ("lidarr", "flac" | "wav" | "alac" | "aiff") => {
                output.set_extension("mp3");
            }
            ("lidarr", "mp3" | "aac" | "ogg" | "opus" | "m4a") => {}
            ("lidarr", _) => continue,
            (_, "mp4" | "m4v" | "mkv" | "mov" | "avi" | "webm" | "ts") => {
                output.set_extension("mp4");
            }
            _ => continue,
        }
        if output == rel && src.is_file() {
            candidates.push(src);
        }
    }
    ensure!(candidates.len() == 1, "Original absent o ambigu");
    let src = &candidates[0];
    let staged = target(&tmp, src.strip_prefix(&base)?)?;
    ensure!(
        staged.is_file() && staged.metadata()?.len() == src.metadata()?.len(),
        "Falta la còpia original o la mida no coincideix"
    );
    Ok(
        json!({"path":src,"category":cat,"stamp":stamp(local)?,"fingerprint":crate::disc::stamp(src)?}),
    )
}
fn completion(cfg: &V, local: &Path, published: &Path) -> Result<V> {
    Ok(json!([
        stamp(local)?,
        published,
        stamp(published)?,
        cfg["qbittorrent"]["processed_category"],
        cfg["qbittorrent"]["url"]
    ]))
}
pub fn completed(cfg: &V, local: &Path, published: &Path) -> Result<()> {
    let file = receipt(local)?;
    crate::config::write(
        &file.with_extension("done"),
        &serde_json::to_vec(&completion(cfg, local, published)?)?,
        true,
    )?;
    if file.try_exists()? {
        std::fs::remove_file(file)?;
    }
    Ok(())
}
pub fn confirm(cfg: &V, j: &V, local: &Path, published: &Path) -> Result<bool> {
    if j["disc"].is_object()
        || cfg["qbittorrent"]["enabled"] != true
        || cfg["qbittorrent"]["modify_torrent_category"] != true
    {
        return Ok(false);
    }
    if j["direct"] == true {
        crate::jobs::path(j)?;
        return crate::adapters::confirm(cfg, j, published);
    }
    if j["load"] != true {
        return Ok(false);
    }
    let file = receipt(local)?;
    let done = file.with_extension("done");
    let marker = completion(cfg, local, published)?;
    let saved = file.try_exists()?;
    let mut origin: V = if saved {
        serde_json::from_slice(&std::fs::read(&file)?)?
    } else {
        if done.try_exists()? {
            let previous: V = serde_json::from_slice(&std::fs::read(&done)?)?;
            // Delivery already verified the content. Recreating the same copy changes
            // its inode, not the completed category action for this local output.
            if previous.as_array().is_some_and(|fields| fields.len() == 5)
                && [0, 1, 3, 4].iter().all(|&n| previous[n] == marker[n])
            {
                return Ok(false);
            }
        }
        recover(cfg, j, local)?
    };
    ensure!(
        origin["stamp"] == stamp(local)? && origin["category"] == j["category"],
        "El resultat local ha canviat"
    );
    crate::jobs::path(&origin)?;
    for key in ["import", "convert", "load"] {
        origin[key] = json!(true);
    }
    crate::adapters::confirm(cfg, &origin, published)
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
