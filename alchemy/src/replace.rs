//! Only for disposable files in a private, explicitly isolated lab directory.
use crate::{
    config, probe,
    queue::{Shared, checkpoint},
    storage, verify,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

const JOURNAL: &str = ".alchemy-replacement.json";

// A journal is evidence, never authority to delete or resume. Do not follow its paths.
pub fn pending(dir: &Path) -> Result<Option<String>> {
    let p = dir.join(JOURNAL);
    if !p.is_symlink() && !p.try_exists()? {
        return Ok(None);
    }
    let phase = if !p.is_symlink() && p.is_file() && p.metadata()?.len() <= 16384 {
        let v: Value = serde_json::from_slice(&fs::read(&p)?).unwrap_or(Value::Null);
        match v["phase"].as_str() {
            Some("prepared") => "preparada: comprova la font i la possible publicació",
            Some("published") => "publicada: comprova les dues còpies abans de retirar-ne cap",
            Some("done") => "finalitzada: comprova el resultat abans d’arxivar el diari",
            _ => "diari no vàlid",
        }
    } else {
        "diari no vàlid"
    };
    Ok(Some(format!(
        "Substitució pendent de revisió ({phase}). Carpeta omesa: {}",
        dir.display()
    )))
}

pub fn publish(
    q: &Shared,
    src: &Path,
    dest: &Path,
    job: &Value,
    order: &[usize],
    encode: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let parent = src.parent().context("origen")?;
    ensure!(
        parent == dest.parent().context("destí")?
            && parent.canonicalize()? == parent
            && parent.metadata()?.mode() & 0o077 == 0,
        "Cal una carpeta privada 0700"
    );
    ensure!(pending(parent)?.is_none(), "Substitució pendent de revisió");
    let lock = fs::File::open(parent)?;
    fs2::FileExt::try_lock_exclusive(&lock)?;
    let input = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(src)?;
    fs2::FileExt::try_lock_exclusive(&input)?;
    let check = || -> Result<()> {
        ensure!(
            input.metadata()?.nlink() == 1
                && input.metadata()?.is_file()
                && storage::stamp(src)? == job["fingerprint"]
                && input.metadata()?.ino() == src.metadata()?.ino(),
            "Font modificada o compartida"
        );
        Ok(())
    };
    check()?;
    ensure!(
        src == dest || (!dest.try_exists()? && !dest.is_symlink()),
        "Col·lisió"
    );
    let dir = tempfile::Builder::new()
        .prefix(".alchemy-")
        .tempdir_in(parent)?;
    let part = dir.path().join("output");
    encode(&part)?;
    checkpoint(q)?;
    let mono: Vec<usize> =
        serde_json::from_value(job.get("mono_vo").cloned().unwrap_or(json!([])))?;
    verify::verify(src, &part, order, &mono)?;
    let media = probe::probe(&part)?;
    let v = probe::video(&media)?;
    let preset = &job["preset"];
    ensure!(
        v["width"].as_u64().context("ample")?
            <= preset["PictureWidth"].as_u64().context("ample")?
            && v["height"].as_u64().context("alt")?
                <= preset["PictureHeight"].as_u64().context("alt")?
            && v["profile"]
                .as_str()
                .context("perfil")?
                .to_ascii_lowercase()
                == preset["VideoProfile"]
            && v["level"].as_u64()
                == Some(if preset["VideoLevel"] == "4.1" {
                    41
                } else {
                    31
                })
            && v["avg_frame_rate"] == "30/1",
        "Sortida incompatible amb el perfil"
    );
    storage::sync(&part)?;
    let journal = parent.join(JOURNAL);
    let record = |phase: &str| {
        config::write(
            &journal,
            &serde_json::to_vec(
                &json!({"phase":phase,"source":src,"destination":dest,"fingerprint":job["fingerprint"]}),
            )?,
            phase != "prepared",
        )
    };
    checkpoint(q)?;
    check()?;
    record("prepared")?;
    #[cfg(test)]
    interrupt(job, "prepared");
    let state = q.lock().unwrap();
    ensure!(state.status["pipeline"] == "running");
    check()?;
    if src == dest {
        fs::rename(&part, dest)?;
        #[cfg(test)]
        interrupt(job, "renamed");
    } else {
        fs::hard_link(&part, dest)?;
        storage::sync(parent)?;
        record("published")?;
        #[cfg(test)]
        interrupt(job, "published");
        #[cfg(test)]
        ensure!(job["interrupt"] != true, "interrupció simulada");
        check()?;
        ensure!(dest.symlink_metadata()?.ino() == part.metadata()?.ino() && !dest.is_symlink());
        fs::remove_file(src)?;
    }
    storage::sync(parent)?;
    record("done")?;
    #[cfg(test)]
    interrupt(job, "done");
    fs::remove_file(journal)?;
    storage::sync(parent)
}

#[cfg(test)]
fn interrupt(job: &Value, phase: &str) {
    if job["exit_at"] == phase {
        // Child process only: skip Rust destructors, including TempDir cleanup.
        std::process::exit(77);
    }
}

#[cfg(test)]
fn fixture(src: &Path) -> Result<()> {
    ensure!(
        probe::tool("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=320x180:r=30:d=1",
                "-f",
                "lavfi",
                "-i",
                "sine=d=1",
                "-c:v",
                "libx264",
                "-profile:v",
                "high",
                "-level:v",
                "4.1",
                "-c:a",
                "aac",
                "-ac",
                "2",
                "-metadata:s:a:0",
                "language=cat",
                "-f",
                "mp4"
            ])
            .arg(&src)
            .status()?
            .success()
    );
    Ok(())
}

#[test]
fn interrupted_process() -> Result<()> {
    use crate::queue::Queue;
    use std::os::unix::fs::PermissionsExt;
    if let Ok(phase) = std::env::var("ALCHEMY_TEST_CHILD_EXIT") {
        // Always create a fresh private directory; never use caller files.
        let temp = tempfile::tempdir_in(std::env::current_dir()?)?;
        let dir = temp.path();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        let dest = dir.join("video.mp4");
        let src = if phase == "renamed" {
            dest.clone()
        } else {
            dir.join("video.mkv")
        };
        fixture(&src)?;
        let mut state = Queue::open(dir.join("state"))?;
        state.status["pipeline"] = json!("running");
        state.save()?;
        let q = std::sync::Arc::new(std::sync::Mutex::new(state));
        let job = json!({"exit_at":phase,"fingerprint":storage::stamp(&src)?,"preset":{"PictureWidth":1920,"PictureHeight":1080,"VideoProfile":"high","VideoLevel":"4.1"}});
        fs::write(dir.join("before"), storage::digest(&src)?)?;
        publish(&q, &src, &dest, &job, &[1], |part| {
            ensure!(
                probe::tool("ffmpeg")
                    .args(["-v", "error", "-i"])
                    .arg(&src)
                    .args(["-c", "copy", "-metadata", "title=Converted", "-f", "mp4"])
                    .arg(part)
                    .status()?
                    .success()
            );
            fs::write(dir.join("after"), storage::digest(part)?)?;
            Ok(())
        })?;
        anyhow::bail!("missed exit point");
    }
    for phase in ["prepared", "renamed", "published", "done"] {
        let parent = tempfile::tempdir()?;
        let status = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "replace::interrupted_process", "--nocapture"])
            .current_dir(parent.path())
            .env("ALCHEMY_TEST_CHILD_EXIT", phase)
            .status()?;
        assert_eq!(status.code(), Some(77), "{phase}");
        let dir = fs::read_dir(parent.path())?
            .next()
            .context("missing fixture")??
            .path();
        let before = fs::read_to_string(dir.join("before"))?;
        let after = fs::read_to_string(dir.join("after"))?;
        assert_ne!(before, after);
        let src = dir.join("video.mkv");
        let dest = dir.join("video.mp4");
        assert_eq!(
            Queue::open(dir.join("state"))?.status["pipeline"],
            "stopped"
        );
        let journal = fs::read(dir.join(JOURNAL))?;
        assert!(pending(&dir)?.is_some());
        assert_eq!(fs::read(dir.join(JOURNAL))?, journal);
        assert_eq!(
            serde_json::from_slice::<Value>(&journal)?["phase"],
            if phase == "renamed" {
                "prepared"
            } else {
                phase
            }
        );
        if matches!(phase, "prepared" | "published") {
            assert_eq!(storage::digest(&src)?, before);
        } else {
            assert!(!src.try_exists()?);
        }
        if phase != "prepared" {
            assert_eq!(storage::digest(&dest)?, after);
        } else {
            assert!(!dest.try_exists()?);
        }
    }
    Ok(())
}

#[test]
fn failures_preserve_source() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let src = dir.join("video.mkv");
    let dest = dir.join("video.mp4");
    fixture(&src)?;
    let digest = storage::digest(&src)?;
    let mut s = crate::queue::Queue::open(dir.join("state"))?;
    s.status["pipeline"] = json!("running");
    let q = std::sync::Arc::new(std::sync::Mutex::new(s));
    let mut j = json!({"fingerprint":storage::stamp(&src)?,"preset":{"PictureWidth":1920,"PictureHeight":1080,"VideoProfile":"high","VideoLevel":"4.1"}});
    let copy = |p: &Path| -> Result<()> {
        fs::copy(&src, p)?;
        Ok(())
    };
    assert!(
        publish(&q, &src, &dest, &j, &[1], |_| Err(
            std::io::Error::from_raw_os_error(libc::ENOSPC).into()
        ))
        .is_err()
    );
    assert!(publish(&q, &src, &dest, &j, &[1], |p| Ok(fs::write(p, b"corrupt")?)).is_err());
    assert!(
        publish(&q, &src, &dest, &j, &[1], |p| {
            copy(p)?;
            q.lock().unwrap().status["pipeline"] = json!("stopping");
            Ok(())
        })
        .is_err()
    );
    q.lock().unwrap().status["pipeline"] = json!("running");
    assert!(
        publish(&q, &src, &dest, &j, &[1], |p| {
            copy(p)?;
            fs::set_permissions(&src, fs::Permissions::from_mode(0o600))?;
            Ok(())
        })
        .is_err()
    );
    assert!(!dest.exists());
    j["fingerprint"] = json!(storage::stamp(&src)?);
    j["interrupt"] = json!(true);
    let failure = publish(&q, &src, &dest, &j, &[1], copy).unwrap_err();
    assert_eq!(failure.to_string(), "interrupció simulada", "{failure:#}");
    assert_eq!(storage::digest(&dest)?, digest);
    assert!(dir.join(".alchemy-replacement.json").exists());
    assert!(publish(&q, &src, &dest, &j, &[1], copy).is_err());
    assert_eq!(storage::digest(&src)?, digest);
    Ok(())
}
