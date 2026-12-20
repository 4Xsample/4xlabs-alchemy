//! Prepare a verified metadata-only candidate without replacing its source.
use crate::{
    probe::{capture, probe, tool, tracks},
    storage::stamp,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use std::{fs, path::Path};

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
            "0",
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
    ensure!(
        code.len() == 3 && code.bytes().all(|b| b.is_ascii_lowercase()),
        "Cal un codi d’idioma de tres lletres"
    );
    ensure!(
        !name.is_empty() && name.len() <= 100 && !name.chars().any(char::is_control),
        "Nom de pista no vàlid"
    );
    let before_stamp = stamp(src)?;
    let before = probe(src)?;
    let target = tracks(&before, "audio")
        .nth(track_no.checked_sub(1).context("Pista comença a 1")?)
        .context("Pista inexistent")?;
    let all = inventory(&before)?;
    ensure!(
        all.iter().all(|s| matches!(
            s["codec_type"].as_str(),
            Some("audio" | "video" | "subtitle")
        )) && (!mp4 || before["chapters"].as_array().is_some_and(Vec::is_empty)),
        "Contenidor amb pistes auxiliars o capítols MP4: no s’ha preparat cap còpia"
    );
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let tmp = tempfile::Builder::new()
        .prefix(".alchemy-metadata-")
        .tempdir_in(parent)?;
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
    for (i, s) in all.iter().enumerate() {
        let selected = s["index"] == target["index"];
        let tag = &s["tags"];
        let key = format!("-metadata:s:{i}");
        if mp4 {
            for k in ["title", "handler_name"] {
                let value = if selected {
                    Some(name)
                } else if k == "title" {
                    tag["title"].as_str().or(tag["name"].as_str())
                } else {
                    tag[k].as_str()
                };
                if let Some(value) = value {
                    ff.args([&key, &format!("{k}={value}")]);
                }
            }
        } else if selected {
            ff.args([&key, &format!("title={name}")]);
        }
        if selected {
            ff.args([&key, &format!("language={code}")]);
        }
    }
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
        if a["index"] == target["index"] {
            ensure!(
                b["tags"]["language"] == code
                    && (if mp4 {
                        b["tags"]["handler_name"] == name && b["tags"]["name"] == name
                    } else {
                        b["tags"]["title"] == name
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
        before["chapters"] == after["chapters"],
        "Han canviat els capítols"
    );
    for k in ["title", "comment", "description", "copyright"] {
        ensure!(
            before["format"]["tags"][k] == after["format"]["tags"][k],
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
    fs::hard_link(&part, destination)
        .context("No s’ha pogut publicar la còpia sense sobreescriure")?;
    Ok(
        json!({"candidate":destination,"source":src,"track":track_no,"code":code,"label":name,"verified":true}),
    )
}
