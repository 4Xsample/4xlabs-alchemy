use crate::config;
use anyhow::{Context, Result, ensure};
use serde_json::Value as V;
use std::{fs, path::Path};
fn walk<'a>(list: &'a V, out: &mut Vec<&'a V>, depth: u8) -> Result<()> {
    ensure!(depth < 24);
    for item in list.as_array().context("Falta llista de perfils")? {
        if item["Folder"] == true {
            walk(&item["ChildrenArray"], out, depth + 1)?;
        } else {
            out.push(item);
        }
    }
    Ok(())
}
pub fn select<'a>(doc: &'a V, name: &str) -> Result<&'a V> {
    ensure!(doc["VersionMajor"] == 72, "Versió HandBrake no verificada");
    let mut profiles = vec![];
    walk(&doc["PresetList"], &mut profiles, 0)?;
    profiles.retain(|p| p["PresetName"] == name);
    ensure!(profiles.len() == 1, "Perfil absent o ambigu: {name}");
    let p = profiles[0];
    validate(p)?;
    Ok(p)
}
pub fn validate(p: &V) -> Result<()> {
    let a = &p["AudioList"][0];
    ensure!(
        p["FileFormat"] == "av_mp4"
            && p["VideoEncoder"] == "x264"
            && p["VideoQualityType"] == 2
            && p["VideoQualitySlider"]
                .as_f64()
                .is_some_and(|x| (0.0..=51.0).contains(&x)),
        "Cal MP4/x264 RF"
    );
    ensure!(
        p["VideoFramerate"] == "30"
            && p["VideoFramerateMode"] == "cfr"
            && p["VideoPreset"] == "slow"
            && matches!(p["VideoProfile"].as_str(), Some("high" | "main"))
            && matches!(p["VideoLevel"].as_str(), Some("4.1" | "3.1"))
            && matches!(p["VideoTune"].as_str(), Some("" | "fastdecode")),
        "Configuració x264 no validada"
    );
    for key in ["PictureWidth", "PictureHeight"] {
        ensure!(
            p[key]
                .as_u64()
                .is_some_and(|x| (2..=1920).contains(&x) && x % 2 == 0),
            "Dimensió no admesa"
        );
    }
    ensure!(
        p["PictureKeepRatio"] == true
            && p["PictureAllowUpscaling"] != true
            && p["PictureAutoCrop"] == true
            && p["PictureDeinterlaceFilter"] == "decomb"
            && p["PictureDenoiseFilter"] == "off"
            && p["PictureDetelecine"] == "off"
            && p["PictureRotate"] == "angle=0:hflip=0"
            && p["VideoOptionExtra"].as_str().unwrap_or("").is_empty(),
        "Filtres no validats"
    );
    ensure!(
        p["AudioList"].as_array().is_some_and(|x| x.len() == 1)
            && a["AudioEncoder"] == "av_aac"
            && a["AudioMixdown"] == "stereo"
            && a["AudioSamplerate"] == "auto"
            && a["AudioTrackQualityEnable"] == false
            && a["AudioBitrate"]
                .as_u64()
                .is_some_and(|x| (32..=320).contains(&x))
            && a["AudioTrackGainSlider"]
                .as_f64()
                .is_some_and(|x| (-20.0..=20.0).contains(&x))
            && a["AudioTrackDRCSlider"]
                .as_f64()
                .is_some_and(|x| (0.0..=4.0).contains(&x)),
        "Perfil d’àudio incompatible"
    );
    Ok(())
}
pub fn read() -> Result<V> {
    Ok(serde_json::from_slice(&fs::read(
        config::base("DATA")?.join("presets.json"),
    )?)?)
}
pub fn import(path: &Path) -> Result<()> {
    let bytes = fs::read(path)?;
    ensure!(bytes.len() < 16 * 1024 * 1024);
    let doc = serde_json::from_slice(&bytes)?;
    let cfg = config::load()?;
    for k in ["preset_movies", "preset_series"] {
        let name = cfg["video"][k].as_str().context("Nom absent")?;
        select(&doc, name)?;
        println!(
            "{name}: candidat experimental; decomb, retall, DRC, color i alineació sense garantia de paritat; subtítols exclosos."
        );
    }
    config::write(&config::base("DATA")?.join("presets.json"), &bytes, false)
}
#[test]
fn ambiguous() {
    let item = serde_json::json!({"PresetName":"A"});
    let doc = serde_json::json!({"VersionMajor":72,"PresetList":[{"Folder":true,"ChildrenArray":[item]},item]});
    assert!(
        select(&doc, "A")
            .unwrap_err()
            .to_string()
            .contains("ambigu")
    );
}
