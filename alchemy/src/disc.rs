use crate::{
    probe::*,
    queue::{self, Shared},
    storage,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{path::Path, process::Command};

pub fn stamp(p: &Path) -> Result<String> {
    if !p.is_dir() {
        return storage::stamp(p);
    }
    let mut h = Sha256::new();
    for e in walkdir::WalkDir::new(p).sort_by_file_name() {
        let e = e?;
        ensure!(e.file_type().is_dir() || e.file_type().is_file());
        h.update(storage::stamp(e.path())?);
    }
    Ok(format!("{:x}", h.finalize()))
}
fn group(mut rows: Vec<V>) -> Result<Vec<V>> {
    rows.sort_by_key(|r| r["playlist"].as_u64());
    let mut groups = std::collections::BTreeMap::<String, Vec<V>>::new();
    for r in rows {
        let clips = r["clips"].as_array().context("clips")?;
        let Some(first) = clips.first() else { continue };
        let a = first["audio"].as_array().context("àudio")?;
        if r["angles"] != 1
            || a.is_empty()
            || first["video"]["sub"] != 255
            || a.iter().any(|t| t["sub"] != 255)
            || !clips.iter().all(|c| {
                c["video"] == first["video"]
                    && c["dv_pid"] == first["dv_pid"]
                    && c["audio"] == first["audio"]
                    && c["time"][0] != 0
            })
        {
            continue;
        }
        let timeline = clips.iter().map(|c| &c["time"]).collect::<Vec<_>>();
        let key = json!([
            timeline,
            r["chapters"],
            r["ticks"],
            first["video"],
            first["dv_pid"]
        ])
        .to_string();
        let ticks = r["ticks"].as_u64().context("temps")?;
        let chapters = r["chapters"].as_array().context("capítols")?.len();
        let d = json!({"playlist":r["playlist"],"playlists":[r["playlist"]],"duration":ticks as f64/90000.,"group":format!("{ticks}:{chapters}"),"chapters":chapters,"clips":clips.len(),"hdr10_base":first["dv_pid"].is_number(),"hdr":first["video"]["hdr"]!=0,"pid":first["video"]["pid"],"audio":a});
        groups.entry(key).or_default().push(d);
    }
    let mut result = vec![];
    for variants in groups.into_values() {
        let mut union = Vec::<V>::new();
        let mut conflict = false;
        for v in &variants {
            let mut seen = std::collections::HashSet::new();
            for t in v["audio"].as_array().unwrap() {
                ensure!(seen.insert(t["pid"].as_u64().context("PID")?));
                if let Some(prev) = union.iter().find(|p| p["pid"] == t["pid"]) {
                    conflict |= prev != t;
                } else {
                    union.push(t.clone())
                }
            }
        }
        if conflict || union.len() > 255 {
            result.extend(variants)
        } else {
            let mut d = variants[0].clone();
            d["audio"] = json!(union);
            d["playlists"] = json!(variants.iter().map(|v| &v["playlist"]).collect::<Vec<_>>());
            result.push(d)
        }
    }
    ensure!(!result.is_empty(), "Cap edició estable compatible");
    Ok(result)
}
pub fn scan(p: &Path) -> Result<Vec<V>> {
    stamp(p)?;
    let reader = std::env::current_exe()?.with_file_name("alchemy-bd");
    group(serde_json::from_slice(&capture(
        tool(reader.to_str().context("lector")?).arg(p),
        45,
        false,
    )?)?)
}
fn input<'a>(cmd: &'a mut Command, p: &Path, d: &V) -> &'a mut Command {
    cmd.args([
        "-v",
        "error",
        "-protocol_whitelist",
        "bluray,file",
        "-playlist",
        &d["playlist"].to_string(),
        "-i",
        &format!("bluray:{}", p.display()),
    ])
}
fn check_base(d: &V, s: &V) -> Result<()> {
    if d["hdr10_base"] == true {
        ensure!(
            hdr(s)?
                && s["codec_name"] == "hevc"
                && s["color_transfer"] == "smpte2084"
                && s["color_primaries"] == "bt2020"
                && s["color_space"] == "bt2020nc"
                && s["pix_fmt"] == "yuv420p10le",
            "Capa base HDR10 no confirmada"
        );
    }
    Ok(())
}

pub fn media(p: &Path, d: &V) -> Result<V> {
    let v: V = serde_json::from_slice(&capture(
        input(&mut tool("ffprobe"), p, d).args(["-show_streams", "-of", "json"]),
        45,
        false,
    )?)?;
    let mut streams = vec![];
    for t in std::iter::once(d).chain(d["audio"].as_array().unwrap()) {
        let id = format!("0x{:x}", t["pid"].as_u64().context("pid")?);
        let mut s = v["streams"]
            .as_array()
            .context("fluxos")?
            .iter()
            .find(|s| s["id"] == id)
            .context("PID absent")?
            .clone();
        if !streams.is_empty() {
            ensure!(s["codec_type"] == "audio");
            s["tags"]["language"] = t["language"].clone()
        } else {
            ensure!(s["codec_type"] == "video");
            check_base(d, &s)?;
        }
        streams.push(s);
    }
    Ok(json!({"streams":streams}))
}
pub fn audition(p: &Path, d: &V, n: usize, start: f64) -> Result<Vec<u8>> {
    ensure!(n > 0 && start >= 0. && start < d["duration"].as_f64().context("temps")?);
    let pid = d["audio"][n - 1]["pid"].as_u64().context("pista")?;
    let wav = capture(
        input(&mut tool("ffmpeg"), p, d).args([
            "-ss",
            &start.to_string(),
            "-map",
            &format!("0:i:{pid}"),
            "-t",
            "10",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "wav",
            "pipe:1",
        ]),
        30,
        false,
    )?;
    ensure!(wav.len() > 100 && wav.starts_with(b"RIFF"));
    Ok(wav)
}
pub fn remux(q: &Shared, p: &Path, d: &V, out: &Path, ceiling: u64) -> Result<()> {
    let mut cmd = tool("ffmpeg");
    input(&mut cmd, p, d).args([
        "-n",
        "-nostdin",
        "-progress",
        "pipe:1",
        "-map",
        &format!("0:i:{}", d["pid"]),
    ]);
    let a = d["audio"].as_array().context("àudio")?;
    for (i, t) in a.iter().enumerate() {
        cmd.args([
            "-map",
            &format!("0:i:{}", t["pid"]),
            &format!("-metadata:s:a:{i}"),
            &format!("language={}", t["language"].as_str().context("idioma")?),
        ]);
    }
    let secs = d["duration"].as_f64().context("temps")?;
    crate::staging_budget::limit_file(&mut cmd, Some(ceiling));
    queue::execute(q, cmd.args(["-c", "copy"]).arg(out), secs)?;
    let v = probe(out)?;
    check_base(d, video(&v)?)?;
    ensure!(
        (duration(&v)? - secs).abs() < 0.25
            && tracks(&v, "video").count() == 1
            && tracks(&v, "audio").count() == a.len()
    );
    for (s, t) in tracks(&v, "audio").zip(a) {
        ensure!(s["tags"]["language"].as_str().unwrap_or("und") == t["language"])
    }
    queue::execute(
        q,
        tool("ffmpeg")
            .args([
                "-v",
                "error",
                "-xerror",
                "-nostdin",
                "-progress",
                "pipe:1",
                "-i",
            ])
            .arg(out)
            .args(["-map", "0", "-f", "null", "-"]),
        secs,
    )
}
#[test]
#[ignore = "requires an explicitly supplied unencrypted dual-layer test disc"]
fn inspect_dual_layer() -> Result<()> {
    let source = std::env::var_os("ALCHEMY_TEST_ISO").context("ISO")?;
    let p = Path::new(&source);
    let reader = std::env::var_os("ALCHEMY_TEST_READER").context("lector")?;
    let groups = group(serde_json::from_slice(&capture(
        tool(reader.to_str().context("lector")?).arg(p),
        45,
        false,
    )?)?)?;
    let d = groups
        .iter()
        .find(|r| r["hdr10_base"] == true)
        .context("Falta una base HDR10")?;
    let v = media(p, d)?;
    let s = video(&v)?;
    let count = tracks(&v, "audio").count();
    ensure!(count > 0 && tracks(&v, "video").count() == 1);
    println!(
        "PL {}: {}x{} {}, {} àudios",
        d["playlist"], s["width"], s["height"], s["color_transfer"], count
    );
    Ok(())
}

#[test]
fn dual_layer_requires_hdr10() -> Result<()> {
    let disc = json!({"hdr10_base":true});
    let mut s = json!({"codec_name":"hevc","color_transfer":"smpte2084","color_primaries":"bt2020","color_space":"bt2020nc","pix_fmt":"yuv420p10le"});
    check_base(&disc, &s)?;
    s["side_data_list"] = json!([{"dv_profile":5}]);
    assert!(check_base(&disc, &s).is_err());
    s["side_data_list"] = json!([]);
    s["color_transfer"] = json!("bt709");
    assert!(check_base(&disc, &s).is_err());
    Ok(())
}

#[test]
fn variants() -> Result<()> {
    let a = json!({"playlist":1,"angles":1,"ticks":90000,"chapters":[],"clips":[{"time":[48,49],"video":{"sub":255,"pid":1},"audio":[{"pid":2,"sub":255,"language":"cat"}]}]});
    let mut b = a.clone();
    b["playlist"] = json!(2);
    b["clips"][0]["audio"][0]["pid"] = json!(3);
    let merged = group(vec![a.clone(), b.clone()])?;
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0]["audio"].as_array().unwrap().len(), 2);
    b["clips"][0]["time"][1] = json!(50);
    assert_eq!(group(vec![a, b])?.len(), 2);
    Ok(())
}
