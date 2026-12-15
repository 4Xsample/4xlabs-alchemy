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
    crate::diagnostics::command(command);
    let mut tmp = tempfile::tempfile()?;
    let c = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if stderr {
        c.stderr(tmp.try_clone()?);
    } else {
        c.stdout(tmp.try_clone()?).stderr(Stdio::piped());
    }
    let mut child = c.spawn()?;
    let errors = child
        .stderr
        .take()
        .map(|pipe| std::thread::spawn(move || crate::diagnostics::tail(pipe)));
    let t = Instant::now();
    loop {
        if let Some(result) = child.try_wait()? {
            let bytes = if let Some(e) = errors {
                e.join().unwrap_or_default()
            } else {
                tmp.seek(std::io::SeekFrom::End(
                    -(tmp.metadata()?.len().min(32768) as i64),
                ))?;
                crate::diagnostics::tail(&mut tmp)
            };
            crate::diagnostics::output(result.success(), &result.to_string(), &bytes);
            ensure!(result.success(), "Ha fallat la inspecció multimèdia");
            break;
        }
        if t.elapsed() > Duration::from_secs(secs) || tmp.metadata()?.len() > 16 * 1024 * 1024 {
            let _ = child.kill();
            child.wait()?;
            crate::diagnostics::log(
                0,
                "probe.limit",
                serde_json::json!({"timeout":secs,"bytes":tmp.metadata()?.len()}),
            );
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
                if crate::diagnostics::trace() {
                    "info"
                } else {
                    "error"
                },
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
    crate::diagnostics::metadata("probe", &v);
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
    let hdr = matches!(
        s["color_transfer"].as_str(),
        Some("smpte2084" | "arib-std-b67")
    );
    let wide = s["color_primaries"] == "bt2020"
        || matches!(s["color_space"].as_str(), Some("bt2020nc" | "bt2020c"));
    let evidence = s["side_data_list"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|x| {
            x["dv_profile"].is_number()
                || matches!(
                    x["side_data_type"].as_str(),
                    Some("Mastering display metadata" | "Content light level metadata")
                )
        });
    ensure!(
        hdr || !(wide || evidence),
        "Color ambigu: revisa la transferència i el gamut abans de convertir a SDR"
    );
    Ok(hdr)
}
// Only infer the measured cases. Never fill gaps in a partially labelled source.
pub fn sdr_defaults(s: &Value) -> Result<Option<(&'static str, &'static str)>> {
    if hdr(s)?
        || s["pix_fmt"] != "yuv420p"
        || ["color_primaries", "color_transfer", "color_space"]
            .iter()
            .any(|k| !s[*k].is_null())
    {
        return Ok(None);
    }
    let pal = match s["avg_frame_rate"].as_str() {
        Some("25/1") => true,
        Some("30000/1001" | "24000/1001") => false,
        _ => return Ok(None),
    };
    Ok(match (s["width"].as_u64(), s["height"].as_u64()) {
        (Some(640), Some(360))
        | (Some(720), Some(480 | 576))
        | (Some(960), Some(540))
        | (Some(1024), Some(576)) => Some((if pal { "bt470bg" } else { "smpte170m" }, "smpte170m")),
        (Some(1280), Some(720)) | (Some(1920), Some(1080)) | (Some(3840), Some(2160)) => {
            Some(("bt709", "bt709"))
        }
        _ => None,
    })
}
#[test]
fn do_not_relabel_hdr_or_partial_tags() -> Result<()> {
    use serde_json::json;
    let mut s = json!({"width":720,"height":576,"pix_fmt":"yuv420p","avg_frame_rate":"25/1"});
    assert_eq!(sdr_defaults(&s)?, Some(("bt470bg", "smpte170m")));
    s["color_space"] = json!("bt709");
    assert_eq!(sdr_defaults(&s)?, None);
    s["color_space"] = Value::Null;
    s["color_transfer"] = json!("smpte2084");
    assert_eq!(sdr_defaults(&s)?, None);
    s["color_transfer"] = Value::Null;
    s["pix_fmt"] = json!("yuv420p10le");
    assert_eq!(sdr_defaults(&s)?, None);
    Ok(())
}
#[test]
fn color_not_resolution() -> Result<()> {
    use serde_json::json;
    assert!(!hdr(
        &json!({"width":3840,"height":2160,"color_transfer":"bt709"})
    )?);
    assert!(hdr(&json!({"color_primaries":"bt2020"})).is_err());
    assert!(
        hdr(&json!({"side_data_list":[{"side_data_type":"Mastering display metadata"}]})).is_err()
    );
    assert!(hdr(&json!({"width":1280,"color_transfer":"smpte2084"}))?);
    Ok(())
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
