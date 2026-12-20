//! Read-only inspection and track naming policy shared by the standalone CLI and web UI.
use crate::probe::{probe, tracks};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use std::{
    io::Write,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

pub fn media(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "mp4" | "m4v" | "mkv" | "avi" | "mov" | "ts" | "m2ts" | "mpg" | "mpeg" | "webm"
        )
    })
}

pub fn inventory(root: &Path) -> impl Iterator<Item = Result<PathBuf>> {
    WalkDir::new(root)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| match e {
            Ok(e) if e.file_type().is_file() && media(e.path()) => Some(Ok(e.into_path())),
            Err(e) => Some(Err(e.into())),
            _ => None,
        })
}

fn language_name(code: &str) -> Option<&'static str> {
    Some(match code {
        "ca" | "cat" => "Català",
        "en" | "eng" => "English",
        "fr" | "fra" | "fre" => "Français",
        "de" | "deu" | "ger" => "Deutsch",
        "eu" | "eus" | "baq" => "Euskara",
        "fi" | "fin" => "Suomi",
        "id" | "ind" => "Bahasa Indonesia",
        "ko" | "kor" => "한국어",
        "ja" | "jpn" => "日本語",
        "it" | "ita" => "Italiano",
        "pt" | "por" => "Português",
        "es-es" => "Castellano",
        _ => return None,
    })
}

pub(crate) fn track(s: &V, number: usize, assume_castellano: bool) -> V {
    let code = s["tags"]["language"]
        .as_str()
        .unwrap_or("und")
        .to_ascii_lowercase();
    let labels: Vec<_> = ["title", "name", "handler_name"]
        .into_iter()
        .filter_map(|k| s["tags"][k].as_str())
        .filter(|v| !v.is_empty())
        .collect();
    let label = labels.first().copied();
    let latin = matches!(code.as_str(), "es-419" | "es-mx" | "spa-419")
        || labels.iter().any(|label| {
            let lower = label.to_lowercase();
            let mut words = lower.split(|c: char| !c.is_alphanumeric()).peekable();
            while let Some(w) = words.next() {
                if matches!(w, "lat" | "latino" | "latinoamericano" | "latinoamericana")
                    || (w == "latin" && words.peek() == Some(&"american"))
                {
                    return true;
                }
            }
            false
        });
    let cast = labels.iter().any(|label| {
        label
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| matches!(w, "castellano" | "castilian"))
    });
    let spanish = matches!(code.as_str(), "spa" | "es" | "es-es");
    let commentary = s["disposition"]["comment"].as_i64() == Some(1);
    let commentary_hint = !commentary
        && labels.iter().any(|l| {
            l.to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| {
                    matches!(
                        w,
                        "commentary"
                            | "comentarios"
                            | "comentaris"
                            | "commentaire"
                            | "audiocomentari"
                    )
                })
        });
    let (status, proposed) = if latin {
        ("possible_latino", None)
    } else if cast && !spanish && code != "und" {
        ("language_conflict", None)
    } else if code == "und" || code.is_empty() {
        ("unknown_language", None)
    } else if commentary_hint {
        ("unconfirmed_commentary", None)
    } else if spanish && (cast || code == "es-es") {
        ("tagged", Some("Castellano"))
    } else if spanish && assume_castellano {
        ("castellano_inferred", Some("Castellano"))
    } else if spanish {
        ("unspecified_spanish", None)
    } else if let Some(name) = language_name(&code) {
        ("tagged", Some(name))
    } else {
        ("unmapped_language", None)
    };
    let proposed = proposed.map(|n| {
        if commentary {
            format!("{n} (commentary)")
        } else {
            n.to_owned()
        }
    });
    json!({"number":number,"index":s["index"],"code":code,"coded_label":language_name(&code),"label":label,"labels":labels,"proposed_label":proposed,
        "status":status,"codec":s["codec_name"],"channels":s["channels"],"commentary":commentary})
}

pub fn canonical_code(code: &str) -> Option<&str> {
    Some(match code {
        "ca" => "cat",
        "en" => "eng",
        "fr" | "fre" => "fra",
        "de" | "ger" => "deu",
        "eu" | "baq" => "eus",
        "fi" => "fin",
        "id" => "ind",
        "ko" => "kor",
        "ja" => "jpn",
        "it" => "ita",
        "pt" => "por",
        "es" | "es-es" | "es-419" | "es-mx" | "spa-419" => "spa",
        v if v.len() == 3 && v.bytes().all(|b| b.is_ascii_lowercase()) => v,
        _ => return None,
    })
}

pub fn inspect(path: &Path, assume_castellano: bool) -> Result<V> {
    ensure!(media(path), "Format no disponible per a l’auditoria");
    let stamp = crate::storage::stamp(path)?;
    let m = probe(path)?;
    ensure!(
        crate::storage::stamp(path)? == stamp,
        "El fitxer ha canviat durant l’auditoria"
    );
    let video = tracks(&m, "video")
        .filter(|s| s["disposition"]["attached_pic"].as_i64() != Some(1))
        .map(|s| json!({"width":s["width"],"height":s["height"],"codec":s["codec_name"]}))
        .collect::<Vec<_>>();
    let audio = tracks(&m, "audio")
        .enumerate()
        .map(|(i, s)| track(s, i + 1, assume_castellano))
        .collect::<Vec<_>>();
    let catalog = crate::metadata_catalog::inspect(path);
    let nominal = video.first().and_then(|v| {
        let (w, h) = (v["width"].as_u64()?, v["height"].as_u64()?);
        Some(if w >= 3000 || h >= 1600 {
            2160
        } else if w >= 1600 || h >= 900 {
            1080
        } else if w >= 1150 || h >= 650 {
            720
        } else {
            return None;
        })
    });
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let advertised = stem
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|s| match s {
            "720p" => Some(720),
            "1080p" => Some(1080),
            "2160p" => Some(2160),
            _ => None,
        });
    let resolution_review = nominal
        .zip(advertised)
        .is_some_and(|(real, listed)| real != listed);
    Ok(
        json!({"stamp":stamp,"path":path,"duration":crate::probe::duration(&m).ok(),"title":m["format"]["tags"]["title"],"video":video,"audio":audio,"catalog":catalog,"resolution_review":resolution_review}),
    )
}

pub fn cli(mut args: impl Iterator<Item = String>) -> Result<()> {
    let Some(action) = args.next() else {
        println!(
            "Ús: 4xlabs-alchemy metadata audit <fitxer-o-carpeta> [--assume-castellano]\n     4xlabs-alchemy metadata prepare <original> <còpia> <pista> <codi> <etiqueta>\n     4xlabs-alchemy metadata apply <pla.json> --confirm"
        );
        return Ok(());
    };
    if action == "apply" {
        let plan = args.next().context("Falta el pla JSON")?;
        ensure!(
            args.next().as_deref() == Some("--confirm") && args.next().is_none(),
            "Cal confirmar: metadata apply <pla.json> --confirm"
        );
        return crate::metadata_apply::apply_plan(Path::new(&plan));
    }
    if action == "prepare" {
        let values: Vec<_> = args.collect();
        ensure!(
            values.len() == 5,
            "Cal original, còpia, pista d’àudio, codi i etiqueta"
        );
        let result = crate::metadata_candidate::prepare(
            Path::new(&values[0]),
            Path::new(&values[1]),
            values[2].parse()?,
            &values[3],
            &values[4],
        )?;
        println!("{result}");
        return Ok(());
    }
    ensure!(action == "audit", "Subordre desconeguda: {action}");
    let input = PathBuf::from(args.next().context("Falta fitxer o carpeta")?).canonicalize()?;
    let assume = match args.next().as_deref() {
        None => false,
        Some("--assume-castellano") => true,
        _ => anyhow::bail!("Opció desconeguda"),
    };
    ensure!(args.next().is_none(), "Massa arguments");
    let mut out = std::io::stdout().lock();
    let mut failed = 0;
    let mut scan = |path: &Path| -> Result<()> {
        let row = match inspect(path, assume) {
            Ok(row) => row,
            Err(e) => {
                failed += 1;
                json!({"path":path,"error":e.to_string()})
            }
        };
        writeln!(out, "{row}")?;
        Ok(())
    };
    if input.is_file() {
        scan(&input)?;
    } else {
        ensure!(input.is_dir());
        for p in inventory(&input) {
            scan(&p?)?;
        }
    }
    ensure!(
        failed == 0,
        "{failed} fitxers no llegits; consulta l’informe JSONL"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(code: &str, name: &str, commentary: i32, assume: bool) -> V {
        track(
            &json!({"tags":{"language":code,"title":name},"disposition":{"comment":commentary}}),
            1,
            assume,
        )
    }
    #[test]
    fn distinguishes_review_from_inference() {
        assert_eq!(
            t("fra", "Castellano FLAC", 0, true)["status"],
            "language_conflict"
        );
        assert_eq!(
            t("spa", "Latino Neutro", 0, true)["status"],
            "possible_latino"
        );
        assert_eq!(t("spa", "Stereo", 0, true)["status"], "castellano_inferred");
        assert_eq!(t("spa", "Stereo", 0, false)["proposed_label"], V::Null);
        assert_eq!(
            t("eng", "LatinoMegaHD", 0, true)["proposed_label"],
            "English"
        );
        assert_eq!(
            t("eng", "DTS", 1, true)["proposed_label"],
            "English (commentary)"
        );
        assert_eq!(
            t("eng", "Commentary", 0, true)["status"],
            "unconfirmed_commentary"
        );
        assert_eq!(t("und", "", 0, true)["proposed_label"], V::Null);
    }
}
