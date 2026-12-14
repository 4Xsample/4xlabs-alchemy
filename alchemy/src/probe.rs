use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{
    io::{Read, Seek},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub fn tool(name: &str) -> Command {
    let mut cmd = Command::new(name);
    cmd.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C");
    cmd
}
pub fn capture(command: &mut Command, secs: u64, stderr: bool) -> Result<Vec<u8>> {
    let mut tmp = tempfile::tempfile()?;
    let mut c = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if stderr {
        c.stderr(tmp.try_clone()?);
    } else {
        c.stdout(tmp.try_clone()?);
    }
    let mut child = c.spawn()?;
    let t = Instant::now();
    loop {
        if let Some(result) = child.try_wait()? {
            ensure!(result.success(), "Ha fallat la inspecció multimèdia");
            break;
        }
        if t.elapsed() > Duration::from_secs(secs) || tmp.metadata()?.len() > 16 * 1024 * 1024 {
            let _ = child.kill();
            child.wait()?;
            bail!("Límit de la inspecció");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    ensure!(tmp.metadata()?.len() <= 16 * 1024 * 1024);
    tmp.rewind()?;
    let mut b = vec![];
    tmp.read_to_end(&mut b)?;
    Ok(b)
}
pub fn probe(p: &Path) -> Result<Value> {
    ensure!(p.is_file());
    let data = capture(
        tool("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-show_streams",
                "-show_format",
                "-show_chapters",
                "-of",
                "json",
                "-i",
            ])
            .arg(p),
        45,
        false,
    )?;
    let v: Value = serde_json::from_slice(&data)?;
    ensure!(v["streams"].as_array().is_some_and(|s| !s.is_empty()));
    Ok(v)
}
pub fn duration(v: &Value) -> Result<f64> {
    let t: f64 = v["format"]["duration"]
        .as_str()
        .context("Falta durada")?
        .parse()?;
    ensure!(t.is_finite() && t > 0.);
    Ok(t)
}
pub fn tracks<'a>(v: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    v["streams"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(move |s| s["codec_type"] == kind && s["disposition"]["attached_pic"] != 1)
}
pub fn video(v: &Value) -> Result<&Value> {
    tracks(v, "video").next().context("Falta vídeo")
}
pub fn hdr(s: &Value) -> Result<bool> {
    for x in s["side_data_list"].as_array().into_iter().flatten() {
        ensure!(x["dv_profile"] != 5, "Dolby Vision 5 sense capa compatible");
    }
    Ok(matches!(
        s["color_transfer"].as_str(),
        Some("smpte2084" | "arib-std-b67")
    ))
}
#[test]
fn synthetic_probe() -> Result<()> {
    let d = tempfile::tempdir()?;
    let f = d.path().join("tone.wav");
    ensure!(
        tool("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "sine=d=1"])
            .arg(&f)
            .status()?
            .success()
    );
    let v = probe(&f)?;
    assert_eq!(duration(&v)?, 1.);
    assert_eq!(tracks(&v, "audio").count(), 1);
    assert!(hdr(&serde_json::json!({"side_data_list":[{"dv_profile":5}]})).is_err());
    Ok(())
}
