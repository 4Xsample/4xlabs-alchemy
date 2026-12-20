//! Prepare a verified metadata-only candidate without replacing its source.
use crate::{
    probe::{capture, probe, tool, tracks},
    storage::stamp,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use std::{collections::BTreeMap, fs, path::Path};

pub struct Edit {
    pub number: usize,
    pub code: String,
    pub label: String,
}

fn remux_tool(src: &Path) -> std::process::Command {
    let mut cmd = tool("ffmpeg");
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-xerror",
        "-protocol_whitelist",
        "file",
        "-i",
    ])
    .arg(src);
    cmd
}

fn fingerprints(path: &Path) -> Result<Vec<u8>> {
    capture(
        remux_tool(path).args([
            "-map",
            "0:v?",
            "-map",
            "0:a?",
            "-map",
            "0:s?",
            "-c",
            "copy",
            "-f",
            "streamhash",
            "-hash",
            "sha256",
            "pipe:1",
        ]),
        600,
        false,
    )
}

fn chapter_packets(path: &Path) -> Result<Vec<u8>> {
    capture(
        tool("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-select_streams",
                "d",
                "-show_packets",
                "-show_data_hash",
                "sha256",
                "-show_entries",
                "packet=stream_index,data_hash",
                "-of",
                "json",
                "-i",
            ])
            .arg(path),
        120,
        false,
    )
}

fn chapter_signature(m: &V) -> Result<Vec<(i64, i64, V)>> {
    m["chapters"]
        .as_array()
        .context("Falten capítols")?
        .iter()
        .map(|c| {
            let millis = |key| -> Result<i64> {
                Ok((c[key]
                    .as_str()
                    .context("Temps de capítol invàlid")?
                    .parse::<f64>()?
                    * 1000.)
                    .round() as i64)
            };
            Ok((
                millis("start_time")?,
                millis("end_time")?,
                c["tags"].clone(),
            ))
        })
        .collect()
}

fn inventory(probed: &V) -> Result<&Vec<V>> {
    probed["streams"].as_array().context("Falten pistes")
}

fn properties(stream: &V) -> V {
    let mut s = stream.clone();
    let fields = s.as_object_mut().expect("ffprobe stream object");
    fields.retain(|k, _| {
        matches!(
            k.as_str(),
            "index"
                | "codec_type"
                | "codec_name"
                | "profile"
                | "width"
                | "height"
                | "pix_fmt"
                | "sample_aspect_ratio"
                | "color_range"
                | "color_space"
                | "color_transfer"
                | "color_primaries"
                | "sample_rate"
                | "channels"
                | "channel_layout"
                | "disposition"
                | "side_data_list"
        )
    });
    s
}

pub(super) fn prepare(
    src: &Path,
    destination: &Path,
    track_no: usize,
    code: &str,
    name: &str,
) -> Result<V> {
    let _budget_lock = crate::staging_budget::lock()?;
    let cfg = crate::config::load()?;
    let budget = crate::staging_budget::Budget::from_config(&cfg)?;
    let _lease = budget.acquire(crate::staging_budget::bound(src.metadata()?.len())?, None)?;
    prepare_many(
        src,
        destination,
        &[Edit {
            number: track_no,
            code: code.into(),
            label: name.into(),
        }],
        None,
        true,
    )
}

pub fn prepare_many(
    src: &Path,
    destination: &Path,
    edits: &[Edit],
    title: Option<&str>,
    standalone: bool,
) -> Result<V> {
    let extension = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mp4 = matches!(extension.as_str(), "mp4" | "m4v");
    ensure!(
        mp4 || extension == "mkv",
        "Preparació disponible només per a MP4, M4V i MKV"
    );
    ensure!(
        destination
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case(&extension)),
        "Conserva l’extensió de l’original"
    );
    ensure!(!destination.try_exists()?, "La sortida ja existeix");
    for Edit {
        code, label: name, ..
    } in edits
    {
        ensure!(
            code.len() == 3 && code.bytes().all(|b| b.is_ascii_lowercase()),
            "Cal un codi d’idioma de tres lletres"
        );
        ensure!(
            !name.is_empty() && name.len() <= 100 && !name.chars().any(char::is_control),
            "Nom de pista no vàlid"
        );
    }
    if let Some(title) = title {
        ensure!(
            !title.is_empty() && title.len() <= 400 && !title.chars().any(char::is_control),
            "Títol no vàlid"
        );
    }
    let before_stamp = stamp(src)?;
    let before = probe(src)?;
    let mut targets = BTreeMap::new();
    for edit in edits {
        let t = tracks(&before, "audio")
            .nth(edit.number.checked_sub(1).context("Pista comença a 1")?)
            .context("Pista inexistent")?;
        ensure!(
            targets
                .insert(t["index"].as_u64().context("Falta índex")?, edit)
                .is_none(),
            "Pista repetida"
        );
    }
    let all = inventory(&before)?;
    let auxiliary: Vec<_> = all
        .iter()
        .filter(|s| {
            !matches!(
                s["codec_type"].as_str(),
                Some("audio" | "video" | "subtitle")
            )
        })
        .collect();
    ensure!(
        auxiliary.is_empty()
            || (mp4
                && auxiliary.len() == 1
                && auxiliary[0]["codec_type"] == "data"
                && auxiliary[0]["codec_tag_string"] == "text"
                && auxiliary[0]["index"].as_u64() == Some((all.len() - 1) as u64)
                && before["chapters"].as_array().is_some_and(|c| !c.is_empty())),
        "Pista auxiliar no reconeguda; no es pot garantir la conservació"
    );
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let tmp = tempfile::Builder::new()
        .prefix(".alchemy-metadata-")
        .tempdir_in(parent)?;
    crate::staging_budget::track(tmp.path())?;
    let part = tmp.path().join(if mp4 {
        "candidate.mp4"
    } else {
        "candidate.mkv"
    });
    let mut ff = remux_tool(src);
    ff.args([
        "-map",
        "0",
        "-map_metadata",
        "0",
        "-map_chapters",
        "0",
        "-c",
        "copy",
    ]);
    if !auxiliary.is_empty() {
        ff.args(["-map", &format!("-0:{}", all.len() - 1)]);
    }
    if let Some(title) = title {
        ff.args(["-metadata", &format!("title={title}")]);
    }
    for (i, s) in all.iter().filter(|s| s["codec_type"] != "data").enumerate() {
        let selected = s["index"].as_u64().and_then(|i| targets.get(&i));
        let tag = &s["tags"];
        let key = format!("-metadata:s:{i}");
        if mp4 {
            for k in ["title", "handler_name"] {
                let value = if let Some(edit) = selected {
                    Some(edit.label.as_str())
                } else if k == "title" {
                    tag["title"].as_str().or(tag["name"].as_str())
                } else {
                    tag[k].as_str()
                };
                if let Some(value) = value {
                    ff.args([&key, &format!("{k}={value}")]);
                }
            }
        } else if let Some(edit) = selected {
            ff.args([&key, &format!("title={}", edit.label)]);
        }
        if let Some(edit) = selected {
            ff.args([&key, &format!("language={}", edit.code)]);
        }
    }
    crate::staging_budget::limit_file(
        &mut ff,
        Some(crate::staging_budget::bound(src.metadata()?.len())?),
    );
    capture(ff.arg(&part), 600, false)?;
    let after = probe(&part)?;
    let output = inventory(&after)?;
    ensure!(all.len() == output.len(), "Ha canviat el nombre de pistes");
    for (a, b) in all.iter().zip(output) {
        ensure!(
            properties(a) == properties(b),
            "Han canviat les propietats de la pista {}",
            a["index"]
        );
        if let Some(edit) = a["index"].as_u64().and_then(|i| targets.get(&i)) {
            let (code, name) = (&edit.code, &edit.label);
            ensure!(
                b["tags"]["language"] == code.as_str()
                    && (if mp4 {
                        b["tags"]["handler_name"] == name.as_str()
                            && b["tags"]["name"] == name.as_str()
                    } else {
                        b["tags"]["title"] == name.as_str()
                    }),
                "No s’ha escrit el codi o el nom esperat"
            );
        } else {
            for k in ["language", "title", "name", "handler_name"] {
                ensure!(
                    a["tags"][k] == b["tags"][k],
                    "Ha canviat una etiqueta d’una altra pista"
                );
            }
        }
    }
    ensure!(
        chapter_signature(&before)? == chapter_signature(&after)?,
        "Han canviat els capítols"
    );
    if !auxiliary.is_empty() {
        ensure!(
            chapter_packets(src)? == chapter_packets(&part)?,
            "Ha canviat la pista de capítols"
        );
    }
    for k in ["title", "comment", "description", "copyright"] {
        let expected = if k == "title" {
            title
                .map(|v| json!(v))
                .unwrap_or_else(|| before["format"]["tags"][k].clone())
        } else {
            before["format"]["tags"][k].clone()
        };
        ensure!(
            expected == after["format"]["tags"][k],
            "Ha canviat una etiqueta del contenidor"
        );
    }
    ensure!(
        fingerprints(src)? == fingerprints(&part)?,
        "Ha canviat el contingut codificat de les pistes"
    );
    ensure!(
        stamp(src)? == before_stamp,
        "L’original ha canviat durant la preparació"
    );
    fs::File::open(&part)?.sync_all()?;
    // An atomic no-clobber operation on the destination filesystem. No fallback to overwrite.
    if standalone {
        fs::hard_link(&part, destination)
            .context("No s’ha pogut publicar la còpia sense sobreescriure")?;
    } else {
        // Destination is in a private, uniquely created staging directory.
        fs::rename(&part, destination)?;
    }
    Ok(json!({"candidate":destination,"source":src,"verified":true}))
}
