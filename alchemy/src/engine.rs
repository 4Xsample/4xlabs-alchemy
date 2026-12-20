use crate::{
    probe::*,
    profiles,
    queue::{Shared, execute},
};
use anyhow::{Context, Result, ensure};
use serde_json::Value as V;
use std::path::Path;
fn crop(input: &Path, w: u64, h: u64, seconds: f64) -> Result<(u64, u64, u64, u64)> {
    let mut bounds = (w, h, 0, 0);
    for n in 1..=3 {
        let log = capture(
            tool("ffmpeg")
                .args([
                    "-nostdin",
                    "-protocol_whitelist",
                    "file",
                    "-ss",
                    &(seconds * f64::from(n) / 4.).to_string(),
                    "-i",
                ])
                .arg(input)
                .args([
                    "-t",
                    "1",
                    "-vf",
                    "cropdetect=round=2",
                    "-an",
                    "-sn",
                    "-dn",
                    "-f",
                    "null",
                    "-",
                ]),
            40,
            true,
        )?;
        let text = String::from_utf8_lossy(&log);
        let Some((_, tail)) = text.rsplit_once("crop=") else {
            return Ok((w, h, 0, 0));
        };
        let dims: Vec<u64> = tail
            .split_whitespace()
            .next()
            .unwrap_or("")
            .split(':')
            .filter_map(|s| s.parse().ok())
            .collect();
        let [cw, ch, x, y] = dims[..] else {
            return Ok((w, h, 0, 0));
        };
        if cw == 0 || ch == 0 || x + cw > w || y + ch > h {
            return Ok((w, h, 0, 0));
        }
        bounds = (
            bounds.0.min(x),
            bounds.1.min(y),
            bounds.2.max(x + cw),
            bounds.3.max(y + ch),
        );
    }
    let (x, y, r, b) = bounds;
    Ok((r - x, b - y, x, y))
}
pub fn video_job(
    q: &Shared,
    src: &Path,
    out: &Path,
    p: &V,
    order: &[usize],
    mono: &[usize],
    labels: &V,
    editorial_title: Option<&str>,
    output_ceiling: Option<u64>,
) -> Result<()> {
    profiles::validate(p)?;
    let v = probe(src)?;
    let s = video(&v)?;
    let is_hdr = hdr(s)?;
    let secs = duration(&v)?;
    let tracks: Vec<_> = tracks(&v, "audio").collect();
    ensure!(
        !order.is_empty()
            && order.iter().all(|i| *i > 0 && *i <= tracks.len())
            && order.iter().collect::<std::collections::HashSet<_>>().len() == order.len(),
        "Tria d’àudio invàlida"
    );
    let a = &p["AudioList"][0];
    let mut cmd = tool("ffmpeg");
    cmd.args([
        "-nostdin",
        "-n",
        "-v",
        if crate::diagnostics::trace() {
            "info"
        } else {
            "error"
        },
        "-nostats",
        "-progress",
        "pipe:1",
        "-protocol_whitelist",
        "file",
    ]);
    if !is_hdr {
        for i in order {
            if matches!(tracks[*i - 1]["codec_name"].as_str(), Some("ac3" | "eac3")) {
                cmd.args([
                    format!("-drc_scale:a:{}", i - 1),
                    a["AudioTrackDRCSlider"].to_string(),
                ]);
            }
        }
    }
    cmd.arg("-i").arg(src).args(["-map", "0:V:0"]);
    for i in order {
        cmd.args(["-map", &format!("0:a:{}", i - 1)]);
    }
    let (w, h, x, y) = crop(
        src,
        s["width"].as_u64().context("ample")?,
        s["height"].as_u64().context("alt")?,
        secs,
    )?;
    ensure!(w >= 2 && h >= 2);
    let scale = (p["PictureWidth"].as_f64().unwrap() / w as f64)
        .min(p["PictureHeight"].as_f64().unwrap() / h as f64)
        .min(1.);
    let even = |d: u64| ((d as f64 * scale / 2.).round() as u64 * 2).max(2);
    let (ow, oh) = (even(w), even(h));
    let mut vf = format!("crop={w}:{h}:{x}:{y},");
    if is_hdr {
        let tin = s["color_transfer"].as_str().unwrap();
        let matrix = if s["color_space"] == "bt2020c" {
            "bt2020c"
        } else {
            "bt2020nc"
        };
        let range = if s["color_range"] == "pc" {
            "full"
        } else {
            "limited"
        };
        vf += &format!(
            "zscale=tin={tin}:min={matrix}:pin=bt2020:rin={range}:t=linear:npl=100:w={ow}:h={oh}:f=lanczos,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=limited,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv"
        );
    } else {
        vf += &format!(
            "bwdif=mode=send_frame:deint=interlaced,scale={ow}:{oh}:flags=lanczos:out_range=tv,fps=30,format=yuv420p"
        );
        if let Some((primaries, matrix)) = sdr_defaults(s)? {
            vf += &format!(
                ",setparams=color_primaries={primaries}:color_trc=bt709:colorspace={matrix}:range=tv"
            );
        }
    }
    crate::diagnostics::log(
        3,
        "video.filters",
        serde_json::json!({"hdr":is_hdr,"filter":vf,"gain":a["AudioTrackGainSlider"],"bitrate_kbps":a["AudioBitrate"],"profile":p["VideoProfile"],"level":p["VideoLevel"]}),
    );
    cmd.args([
        "-map_metadata",
        "0",
        "-map_chapters",
        "0",
        "-sn",
        "-dn",
        "-vf",
        &vf,
        "-c:v",
        "libx264",
        "-preset",
        "slow",
        "-crf",
        &p["VideoQualitySlider"].to_string(),
        "-profile:v",
        p["VideoProfile"].as_str().unwrap(),
        "-level:v",
        p["VideoLevel"].as_str().unwrap(),
    ]);
    if let Some(title) = editorial_title {
        cmd.args(["-metadata", &format!("title={title}")]);
    }
    if is_hdr {
        // Match the dedicated HDR branch, including container/VUI signalling.
        cmd.args([
            "-pix_fmt",
            "yuv420p",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-colorspace",
            "bt709",
            "-color_range",
            "tv",
            "-movflags",
            "+faststart",
        ]);
    } else if p["VideoTune"] == "fastdecode" {
        cmd.args(["-tune", "fastdecode"]);
    }
    let limiter = if is_hdr {
        ",alimiter=limit=0.89:level=disabled"
    } else {
        ""
    };
    for (pos, i) in order.iter().enumerate() {
        let normalized = crate::metadata::track(tracks[*i - 1], *i, false);
        if let Some(name) = labels[&i.to_string()]
            .as_str()
            .or_else(|| normalized["proposed_label"].as_str())
        {
            for key in ["title", "name", "handler_name"] {
                cmd.args([format!("-metadata:s:a:{pos}"), format!("{key}={name}")]);
            }
        }
        let (layout, channels) = if mono.contains(i) {
            ensure!(tracks[*i - 1]["channels"] == 1);
            ("mono", "1")
        } else {
            ("stereo", "2")
        };
        cmd.args([
            &format!("-filter:a:{pos}"),
            &format!(
                "aformat=channel_layouts={layout},volume={}dB{limiter}",
                a["AudioTrackGainSlider"]
            ),
            &format!("-ac:a:{pos}"),
            channels,
        ]);
    }
    cmd.args([
        "-c:a",
        "aac",
        "-b:a",
        &format!("{}k", a["AudioBitrate"]),
        "-f",
        "mp4",
    ])
    .arg(out);
    crate::staging_budget::limit_file(&mut cmd, output_ceiling);
    execute(q, &mut cmd, secs)
}
pub fn music(q: &Shared, src: &Path, out: &Path, output_ceiling: Option<u64>) -> Result<()> {
    let secs = duration(&probe(src)?)?;
    let mut c = tool("ffmpeg");
    c.args([
        "-nostdin",
        "-n",
        "-v",
        if crate::diagnostics::trace() {
            "info"
        } else {
            "error"
        },
        "-progress",
        "pipe:1",
        "-protocol_whitelist",
        "file",
        "-i",
    ])
    .arg(src)
    .args([
        "-map",
        "0:a:0",
        "-vn",
        "-c:a",
        "libmp3lame",
        "-b:a",
        "320k",
        "-f",
        "mp3",
    ])
    .arg(out);
    crate::staging_budget::limit_file(&mut c, output_ceiling);
    execute(q, &mut c, secs)
}
#[cfg(test)]
#[test]
fn profiles_smoke() -> Result<()> {
    let Some(path) = std::env::var_os("ALCHEMY_TEST_PRESETS") else {
        return Ok(());
    };
    let doc: V = serde_json::from_slice(&std::fs::read(path)?)?;
    let dir = tempfile::tempdir()?;
    let mut queue = crate::queue::Queue::open(dir.path().join("queue"))?;
    queue.status["pipeline"] = serde_json::json!("running");
    let q = std::sync::Arc::new(std::sync::Mutex::new(queue));
    for transfer in ["bt709", "smpte2084", "arib-std-b67"] {
        let input = dir.path().join(format!("{transfer}.mkv"));
        ensure!(
            tool("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=320x180:r=25:d=2",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=d=2",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=f=880:d=2",
                    "-map",
                    "0:v",
                    "-map",
                    "1:a",
                    "-map",
                    "2:a",
                    "-metadata:s:a:0",
                    "language=spa",
                    "-metadata:s:a:1",
                    "language=cat",
                    "-c:v",
                    "ffv1", "-vf", &if transfer=="bt709" {"format=yuv420p10le,setparams=color_primaries=bt709:colorspace=bt709:color_trc=bt709".to_owned()}else{format!("format=yuv420p10le,setparams=color_primaries=bt2020:colorspace=bt2020nc:color_trc={transfer}")},
                    "-color_trc",
                    transfer,
                    "-c:a",
                    "ac3"
                ])
                .arg(&input)
                .status()?
                .success()
        );
        assert_eq!(video(&probe(&input)?)?["color_transfer"], transfer);
        for name in ["4Xmovie", "4Xseries"] {
            let out = dir.path().join(format!("{transfer}{name}.mp4"));
            video_job(
                &q,
                &input,
                &out,
                profiles::select(&doc, name)?,
                &[2, 1],
                &[1],
                &V::Null,
                Some("Mostra de conversió"),
                None,
            )?;
            crate::verify::verify(&input, &out, &[2, 1], &[1])?;
            let probe = probe(&out)?;
            assert_eq!(probe["format"]["tags"]["title"], "Mostra de conversió");
            assert_eq!(
                tracks(&probe, "audio")
                    .map(|x| x["tags"]["language"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                ["cat", "spa"]
            );
            if transfer != "bt709" {
                assert_eq!(video(&probe)?["color_transfer"], "bt709");
            }
        }
        if transfer == "bt709" {
            let out = dir.path().join("music.mp3");
            music(&q, &input, &out, None)?;
            assert_eq!(
                tracks(&probe(&out)?, "audio").next().unwrap()["codec_name"],
                "mp3"
            );
        }
    }
    Ok(())
}
