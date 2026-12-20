use crate::{
    config::mkdir,
    probe::*,
    queue::{Shared, checkpoint},
    storage::{stamp, sync},
};
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path};
macro_rules! check {
    ($rule:expr,$message:literal) => {{
        let ok=$rule;
        crate::diagnostics::log(if ok {3}else{0},"verify.check",serde_json::json!({"rule":stringify!($rule),"ok":ok}));
        ensure!(ok,$message);
    }};
    ($rule:expr)=>{check!($rule,"Validació de pistes incorrecta")};
}
pub fn verify(src: &Path, out: &Path, order: &[usize], mono: &[usize]) -> Result<()> {
    let before = probe(src)?;
    let after = probe(out)?;
    let a = duration(&before)?;
    let b = duration(&after)?;
    crate::diagnostics::metadata("verify.input", &before);
    crate::diagnostics::metadata("verify.output", &after);
    crate::diagnostics::log(
        if (a - b).abs() < 0.25 { 3 } else { 0 },
        "verify.duration",
        serde_json::json!({"input_s":a,"output_s":b,"delta_s":b-a,"tolerance_s":0.25,"ok":(a-b).abs()<0.25}),
    );
    ensure!((a - b).abs() < 0.25, "Durada de sortida incorrecta");
    let audios: Vec<_> = tracks(&after, "audio").collect();
    check!(tracks(&after, "subtitle").count() == 0);
    if order.is_empty() {
        check!(audios.len() == 1 && audios[0]["codec_name"] == "mp3");
    } else {
        let v = video(&after)?;
        check!(
            v["codec_name"] == "h264"
                && v["pix_fmt"] == "yuv420p"
                && tracks(&after, "video").count() == 1
        );
        if hdr(video(&before)?)? {
            check!(
                v["color_transfer"] == "bt709"
                    && v["color_space"] == "bt709"
                    && v["color_primaries"] == "bt709"
                    && v["color_range"] == "tv"
            );
        } else if let Some((primaries, matrix)) = sdr_defaults(video(&before)?)? {
            check!(
                v["color_primaries"] == primaries
                    && v["color_space"] == matrix
                    && v["color_transfer"] == "bt709"
                    && v["color_range"] == "tv",
                "Color SDR de sortida incorrecte"
            );
        }
        check!(audios.len() == order.len());
        let original: Vec<_> = tracks(&before, "audio").collect();
        for (idx, s) in order.iter().zip(audios) {
            let source = original
                .get(idx.checked_sub(1).context("índex zero")?)
                .context("pista inexistent")?;
            let expected = if mono.contains(idx) {
                check!(source["channels"] == 1);
                1
            } else {
                2
            };
            check!(s["codec_name"] == "aac" && s["channels"] == expected);
            check!(
                source["tags"]["language"].as_str().unwrap_or("und")
                    == s["tags"]["language"].as_str().unwrap_or("und"),
                "Idioma de sortida incorrecte"
            );
        }
    }
    crate::diagnostics::log(
        3,
        "verify.streams_ok",
        serde_json::json!({"order":order,"mono":mono}),
    );
    capture(
        tool("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-xerror",
                "-protocol_whitelist",
                "file",
                "-i",
            ])
            .arg(out)
            .args(["-map", "0:V?", "-map", "0:a", "-f", "null", "-"]),
        (b as u64).saturating_mul(2).max(60),
        false,
    )?;
    crate::diagnostics::log(3, "verify.decode_ok", serde_json::json!(true));
    Ok(())
}
// Never accept a destination supplied directly by the browser.
pub fn publish(
    q: &Shared,
    src: &Path,
    dest: &Path,
    order: &[usize],
    mono: &[usize],
    convert: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let initial = stamp(src)?;
    let parent = dest.parent().context("Falta carpeta")?;
    mkdir(parent)?;
    ensure!(
        !dest.try_exists()? && !dest.is_symlink(),
        "La sortida ja existeix"
    );
    let temp = tempfile::Builder::new()
        .prefix(".alchemy-")
        .tempdir_in(parent)?;
    crate::staging_budget::track(temp.path())?;
    let part = temp.path().join("output");
    convert(&part)?;
    crate::diagnostics::log(
        2,
        "encode.bytes",
        serde_json::json!({"original":src.metadata().ok().map(|m|m.len()),"candidate":part.metadata().ok().map(|m|m.len())}),
    );
    checkpoint(q)?;
    crate::diagnostics::phase("verify");
    verify(src, &part, order, mono)?;
    sync(&part)?;
    checkpoint(q)?;
    ensure!(initial == stamp(src)?, "La font ha canviat");
    fs::hard_link(&part, dest)?;
    sync(parent)
}
#[test]
fn bad_output_is_not_published() -> Result<()> {
    let t = tempfile::tempdir()?;
    let src = t.path().join("input.wav");
    let dest = t.path().join("output.mp3");
    ensure!(
        tool("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "sine=d=1"])
            .arg(&src)
            .status()?
            .success()
    );
    let mut s = crate::queue::Queue::open(t.path().join("state"))?;
    s.status["pipeline"] = serde_json::json!("running");
    let q = std::sync::Arc::new(std::sync::Mutex::new(s));
    assert!(publish(&q, &src, &dest, &[], &[], |p| Ok(fs::write(p, b"invalid")?)).is_err());
    assert!(src.exists() && !dest.exists());
    publish(&q, &src, &dest, &[], &[], |p| {
        crate::engine::music(&q, &src, p, None)
    })?;
    assert!(src.exists() && dest.exists());
    Ok(())
}
