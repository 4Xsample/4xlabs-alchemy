//! Secrets are never configuration fields. No implicit fallback if systemd is active.
use crate::config;
use anyhow::{Result, ensure};
use std::{
    fs,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
fn read(dir: &Path, id: &str, systemd: bool) -> Result<String> {
    ensure!(matches!(id, "radarr" | "sonarr" | "qbittorrent"));
    ensure!(dir.is_absolute() && dir.canonicalize()? == dir);
    let d = dir.symlink_metadata()?;
    let uid = unsafe { libc::geteuid() };
    ensure!(d.is_dir() && (d.uid() == uid || (systemd && d.uid() == 0)) && d.mode() & 0o077 == 0);
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(dir.join(id))?;
    let m = file.metadata()?;
    ensure!(
        m.is_file()
            && m.nlink() == 1
            && (m.uid() == uid || (systemd && m.uid() == 0))
            && (if systemd {
                m.mode() & 0o077 == 0
            } else {
                m.mode() & 0o777 == 0o600
            })
    );
    let mut value = String::new();
    file.take(8193).read_to_string(&mut value)?;
    ensure!(value.len() <= 8192);
    let value = value.trim_end_matches(['\n', '\r']);
    ensure!(!value.is_empty() && !value.contains(['\n', '\r', '\0']));
    Ok(value.to_owned())
}
pub fn get(id: &str) -> Result<String> {
    match std::env::var_os("CREDENTIALS_DIRECTORY") {
        Some(p) => read(&PathBuf::from(p), id, true),
        None => read(&config::base("CONFIG")?.join("credentials"), id, false),
    }
}
pub fn managed() -> bool {
    std::env::var_os("CREDENTIALS_DIRECTORY").is_some()
}
fn web_dir() -> Result<PathBuf> {
    Ok(config::base("CONFIG")?.join("web-credentials"))
}
pub fn web(id: &str) -> Result<Option<serde_json::Value>> {
    ensure!(matches!(id, "radarr" | "sonarr" | "qbittorrent"));
    if managed() {
        return Ok(None);
    }
    let dir = web_dir()?;
    if !dir.join(id).try_exists()? {
        return Ok(None);
    }
    Ok(Some(serde_json::from_str(&read(&dir, id, false)?)?))
}
pub fn save_web(id: &str, data: &[u8]) -> Result<()> {
    ensure!(!managed() && matches!(id, "radarr" | "sonarr" | "qbittorrent"));
    let dir = web_dir()?;
    config::mkdir(&dir)?;
    let m = dir.symlink_metadata()?;
    ensure!(
        dir.canonicalize()? == dir
            && m.mode() & 0o077 == 0
            && m.uid() == unsafe { libc::geteuid() },
        "Directori de credencials no privat"
    );
    config::write(&dir.join(id), data, true)
}
#[test]
fn private_only() -> Result<()> {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let t = tempfile::tempdir()?;
    let p = t.path().join("credentials");
    config::mkdir(&p)?;
    let f = p.join("radarr");
    fs::write(&f, b"synthetic")?;
    fs::set_permissions(&f, fs::Permissions::from_mode(0o644))?;
    assert!(read(&p, "radarr", false).is_err());
    fs::set_permissions(&f, fs::Permissions::from_mode(0o600))?;
    assert_eq!(read(&p, "radarr", false)?, "synthetic");
    symlink(&f, p.join("sonarr"))?;
    assert!(read(&p, "sonarr", false).is_err());
    assert!(read(&p, "../radarr", false).is_err());
    Ok(())
}
