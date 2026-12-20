use crate::probe::{capture, tool, tracks};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use std::path::Path;
pub fn plan(v: &V, priority: &V, metadata: Option<&str>) -> V {
    let mut rows = vec![];
    let mut original = vec![];
    for (i, s) in tracks(v, "audio").enumerate() {
        let raw = s["tags"]["language"].as_str().unwrap_or("und");
        let title = s["tags"]["title"].as_str().unwrap_or("");
        let t = title.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
        let code = match raw {
            "ca" => "cat",
            "es" => "spa",
            "und" | "" if has(&["català", "catalan", "tv3", "3cat", "valencià"]) => "cat",
            other => other,
        };
        let description =
            s["disposition"]["visual_impaired"] == 1 || has(&["audiodesc", "audio desc"]);
        let comment =
            description || s["disposition"]["comment"] == 1 || has(&["commentary", "comentari"]);
        let explicit = s["disposition"]["original"] == 1
            || t.split(|c: char| !c.is_alphanumeric())
                .any(|x| x == "vo" || x == "original");
        if !comment && explicit && code != "und" && !original.contains(&code) {
            original.push(code);
        }
        let codec = s["codec_name"].as_str().unwrap_or("?");
        let channels = s["channels"].as_u64().unwrap_or(0);
        rows.push(json!({"hb_index":i+1,"stream_index":s["index"],"lang_code":code,"raw_lang":raw,"name":code,"title":title,"codec":codec,"channels":channels,"detail":format!("{codec} · {channels} ch"),"is_commentary":comment,"is_description":description,"is_dub":false,"is_latino":has(&["latino","es-419","latam"]),"castilian":has(&["castellano","es-es"])}));
    }
    let vo = metadata
        .filter(|x| !x.is_empty() && *x != "und")
        .or_else(|| {
            if original.len() == 1 {
                Some(original[0])
            } else {
                None
            }
        });
    let mut chosen = vec![];
    let mut warnings = vec![];
    for r in &mut rows {
        let matched = vo.is_some_and(|x| r["lang_code"] == x);
        r["is_vo"] = json!(matched);
        r["is_dub"] = json!(vo.is_some() && !matched);
    }
    for k in priority
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(V::as_str)
    {
        let lang = if k == "vo" {
            let Some(l) = vo else {
                warnings.push("VO sense confirmar");
                continue;
            };
            l
        } else {
            k
        };
        let found = rows
            .iter()
            .filter(|r| r["lang_code"] == lang && r["is_commentary"] == false)
            .max_by_key(|r| {
                (
                    lang == "spa" && r["castilian"] == true,
                    r["is_latino"] == false,
                    r["channels"].as_u64(),
                    std::cmp::Reverse(r["hb_index"].as_u64()),
                )
            });
        if let Some(row) = found {
            if !chosen.contains(&row["hb_index"]) {
                chosen.push(row["hb_index"].clone());
            }
        } else if k == "vo" {
            warnings.push("VO no disponible");
        }
    }
    if chosen.is_empty() && !rows.is_empty() {
        let r = rows
            .iter()
            .find(|r| r["is_commentary"] == false)
            .unwrap_or(&rows[0]);
        chosen.push(r["hb_index"].clone());
        warnings.push("Revisa la pista de reserva");
    }
    let originals: Vec<_> = rows
        .iter()
        .filter(|r| r["is_vo"] == true && r["is_commentary"] == false)
        .collect();
    let mono = if !originals.is_empty() && originals.iter().all(|r| r["channels"] == 1) {
        warnings.push("VO només disponible en mono: es conserva en AAC mono");
        originals
            .iter()
            .map(|r| r["hb_index"].clone())
            .collect::<Vec<_>>()
    } else {
        vec![]
    };
    json!({"mono_vo":mono,"tracks":rows,"vo_lang":vo,"vo_name":vo,"vo_source":if metadata.is_some(){Some("metadata")}else{vo.map(|_|"container")},"selected_tracks":chosen,"warnings":warnings})
}
pub fn audition(src: &Path, track: usize, start: f64) -> Result<Vec<u8>> {
    ensure!((1..=255).contains(&track) && (0.0..=86400.).contains(&start));
    let data = capture(
        tool("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-ss",
                &start.to_string(),
                "-i",
            ])
            .arg(src)
            .args([
                "-map",
                &format!("0:a:{}", track - 1),
                "-t",
                "10",
                "-ac",
                "2",
                "-ar",
                "48000",
                "-c:a",
                "pcm_s16le",
                "-f",
                "wav",
                "pipe:1",
            ]),
        25,
        false,
    )?;
    ensure!(data.len() > 100 && data.starts_with(b"RIFF"));
    Ok(data)
}
pub fn dialogue(src: &Path, start: f64) -> Result<V> {
    ensure!((0.0..=86400.).contains(&start));
    let data = capture(
        tool("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-select_streams",
                "s:0",
                "-read_intervals",
                &format!("{start}%+180"),
                "-show_entries",
                "packet=pts_time",
                "-of",
                "json",
                "-i",
            ])
            .arg(src),
        25,
        false,
    )?;
    let v: V = serde_json::from_slice(&data)?;
    let times: Vec<_> = v["packets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x["pts_time"].as_str()?.parse::<f64>().ok())
        .filter(|t| *t >= start)
        .take(100)
        .collect();
    Ok(json!({"times":times}))
}
fn srt_time(line: &str) -> Option<f64> {
    let (begin, _) = line.split_once(" --> ")?;
    let mut parts = begin.trim().split([':', ',', '.']);
    let h = parts.next()?.parse::<u32>().ok()?;
    let m = parts.next()?.parse::<u32>().ok()?;
    let s = parts.next()?.parse::<u32>().ok()?;
    let ms = parts.next()?;
    if m >= 60 || s >= 60 || ms.len() != 3 || parts.next().is_some() {
        return None;
    }
    Some(h as f64 * 3600. + m as f64 * 60. + s as f64 + ms.parse::<u32>().ok()? as f64 / 1000.)
}

pub fn metadata_dialogue(src: &Path, start: f64) -> Result<V> {
    use std::{fs, io::Read};
    ensure!((0.0..=86400.).contains(&start));
    let parent = src.parent().context("Falta carpeta")?;
    let stem = src
        .file_stem()
        .and_then(|v| v.to_str())
        .context("Falta nom de fitxer")?;
    let mut times = Vec::new();
    // Only sibling SRTs with this exact stem or a language suffix. No symlinks.
    let mut scanned = 0;
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let path = entry.path();
        if path
            .extension()
            .and_then(|v| v.to_str())
            .is_none_or(|v| !v.eq_ignore_ascii_case("srt"))
        {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|v| v.to_str()) else {
            continue;
        };
        let tail = name.strip_prefix(stem);
        if !matches!(tail, Some(""))
            && !tail.is_some_and(|s| {
                s.starts_with('.')
                    && s.len() <= 40
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
            })
        {
            continue;
        }
        if !entry.file_type()?.is_file() {
            continue;
        }
        let file = fs::File::open(&path)?;
        if file.metadata()?.len() > 2 * 1024 * 1024 {
            continue;
        }
        let mut data = Vec::new();
        file.take(2 * 1024 * 1024).read_to_end(&mut data)?;
        times.extend(
            String::from_utf8_lossy(&data)
                .lines()
                .filter_map(srt_time)
                .filter(|t| *t > start + 2. && *t <= start + 180.)
                .take(100),
        );
        scanned += 1;
        if scanned >= 12 {
            break;
        }
    }
    if times.is_empty() {
        return dialogue(src, start);
    }
    times.sort_by(f64::total_cmp);
    times.dedup();
    times.truncate(100);
    Ok(json!({"times":times}))
}

#[test]
fn external_dialogue_marks() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("Mostra.mkv");
    std::fs::write(
        dir.path().join("Altres.es.srt"),
        "1\n00:00:03,000 --> 00:00:04,000\nFora\n",
    )?;
    std::fs::write(
        dir.path().join("Mostra.ca.srt"),
        "1\n00:00:12,500 --> 00:00:14,000\nHola\n2\n00:02:32,000 --> 00:02:33,000\nAdéu\n",
    )?;
    assert_eq!(metadata_dialogue(&p, 0.)?["times"], json!([12.5, 152.]));
    assert!(srt_time("00:72:00,000 --> 00:01:00,000").is_none());
    Ok(())
}

#[test]
fn mono_vo_only() {
    let mut v = json!({"streams":[{"codec_type":"audio","channels":1,"tags":{"language":"cat"}},{"codec_type":"audio","channels":1,"tags":{"language":"jpn"}},{"codec_type":"audio","channels":2,"tags":{"language":"jpn","title":"commentary"}}]});
    let pr = json!(["cat", "vo"]);
    assert_eq!(plan(&v, &pr, None)["mono_vo"], json!([]));
    let selected = plan(&v, &pr, Some("jpn"));
    assert_eq!(selected["mono_vo"], json!([2]));
    assert_eq!(selected["selected_tracks"], json!([1, 2]));
    v["streams"][2]["tags"]["title"] = json!("Original");
    let stereo = plan(&v, &pr, None);
    assert_eq!(stereo["mono_vo"], json!([]));
    assert_eq!(stereo["selected_tracks"], json!([1, 3]));
}
#[test]
fn language_evidence() {
    let src = json!({"streams":[{"codec_type":"audio","tags":{"language":"eng"}},{"codec_type":"audio","tags":{"language":"spa","title":"Latino"}},{"codec_type":"audio","tags":{"title":"TV3"}},{"codec_type":"audio","tags":{"language":"spa","title":"Castellano"}},{"codec_type":"audio","tags":{"language":"cat","title":"comentari"}}]});
    let pr = json!(["cat", "spa", "vo"]);
    let unknown = plan(&src, &pr, None);
    assert!(unknown["vo_lang"].is_null());
    assert_eq!(unknown["selected_tracks"], json!([3, 4]));
    assert_eq!(
        plan(&src, &pr, Some("eng"))["selected_tracks"],
        json!([3, 4, 1])
    );
}
