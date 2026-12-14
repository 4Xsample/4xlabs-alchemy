//! Provider definitions are data, never shell commands or credential values.
use crate::config;
use anyhow::{Context, Result, ensure};
use serde_json::Value;

pub fn manifest() -> Result<Value> {
    let path = config::base("CONFIG")?.join("providers.json");
    let doc = if path.try_exists()? {
        serde_json::from_slice(&std::fs::read(path)?)?
    } else {
        serde_json::from_str(include_str!("../providers.json"))?
    };
    validate(&doc)?;
    Ok(doc)
}
fn validate(doc: &Value) -> Result<()> {
    ensure!(doc["version"] == 1, "Versió de proveïdors desconeguda");
    let providers = doc["definitions"]
        .as_object()
        .context("Falten proveïdors")?;
    for spec in providers.values() {
        let fields = spec.as_object().context("Definició no vàlida")?;
        ensure!(
            fields
                .keys()
                .all(|k| matches!(k.as_str(), "adapter" | "capability" | "collection" | "item"))
        );
        match spec["adapter"].as_str() {
            Some("arr-v3") => {
                ensure!(spec["capability"] == "original-language");
                for field in ["collection", "item"] {
                    let key = spec[field].as_str().context("Falta camp")?;
                    ensure!(
                        !key.is_empty()
                            && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    );
                }
            }
            Some("qbt-v2") => ensure!(spec["capability"] == "recategorize"),
            _ => anyhow::bail!("Adaptador no admès"),
        }
    }
    for (category, b) in doc["bindings"].as_object().context("Falten vincles")? {
        let name = b["provider"].as_str().context("Falta proveïdor")?;
        let instance = b["instance"].as_str().context("Falta instància")?;
        ensure!(matches!(
            (category.as_str(), instance),
            ("radarr", "radarr") | ("tv-sonarr", "sonarr") | ("delivery", "qbittorrent")
        ));
        let cap = if category == "delivery" {
            "recategorize"
        } else {
            "original-language"
        };
        ensure!(doc["definitions"][name]["capability"] == cap);
    }
    Ok(())
}
pub fn binding<'a>(doc: &'a Value, cat: &str) -> Option<(&'a str, &'a Value)> {
    let b = doc["bindings"].get(cat)?;
    Some((
        b["instance"].as_str()?,
        doc["definitions"].get(b["provider"].as_str()?)?,
    ))
}
#[test]
fn declarative() -> Result<()> {
    let mut doc: Value = serde_json::from_str(include_str!("../providers.json"))?;
    validate(&doc)?;
    assert_eq!(binding(&doc, "tv-sonarr").unwrap().0, "sonarr");
    doc["definitions"]["movies-v3"]["collection"] = serde_json::json!("../bad");
    assert!(validate(&doc).is_err());
    Ok(())
}
