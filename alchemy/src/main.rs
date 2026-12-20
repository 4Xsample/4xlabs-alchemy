mod adapters;
mod audio;
mod config;
mod delivery;
mod diagnostics;
mod disc;
mod engine;
mod jobs;
mod metadata;
mod metadata_apply;
mod metadata_candidate;
mod metadata_catalog;
mod probe;
mod profiles;
mod providers;
mod queue;
mod replace;
mod reports;
mod secrets;
mod staging_budget;
mod staging_cleanup;
mod storage;
mod verify;
mod web;
use anyhow::{Result, bail};
use std::process::Command;
fn doctor() -> Result<()> {
    for (tool, flag, needed) in [
        ("ffprobe", "-version", vec!["ffprobe version"]),
        (
            "ffmpeg",
            "-encoders",
            vec![" libx264 ", " aac ", " libmp3lame "],
        ),
        (
            "ffmpeg",
            "-filters",
            vec![
                " zscale ",
                " tonemap ",
                " cropdetect ",
                " setparams ",
                " alimiter ",
                " bwdif ",
            ],
        ),
    ] {
        let out = Command::new(tool).args(["-hide_banner", flag]).output()?;
        if !out.status.success() {
            bail!("{tool} no disponible")
        }
        for name in needed {
            if !String::from_utf8_lossy(&out.stdout).contains(name) {
                bail!("Falta {name}")
            }
        }
        println!("{tool} {flag}: OK");
    }
    Ok(())
}
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("doctor") => doctor(),
        Some("metadata") => metadata::cli(std::env::args().skip(2)),
        Some("web") => {
            let mut a = std::env::args().skip(2);
            let root = a
                .next()
                .ok_or_else(|| anyhow::anyhow!("Cal una carpeta de proves"))?;
            let client = a.next().ok_or_else(|| anyhow::anyhow!("Falta client"))?;
            web::serve(
                root.into(),
                client.into(),
                a.next().unwrap_or("0".into()).parse()?,
            )
        }
        Some("import-presets") => profiles::import(std::path::Path::new(
            &std::env::args()
                .nth(2)
                .ok_or_else(|| anyhow::anyhow!("Cal la ruta del JSON"))?,
        )),
        Some("import-config") => config::import(std::path::Path::new(
            &std::env::args()
                .nth(2)
                .ok_or_else(|| anyhow::anyhow!("Cal la ruta del YAML"))?,
        )),
        Some("paths") => {
            for k in ["CONFIG", "DATA", "STATE", "CACHE"] {
                println!("{k}: {}", config::base(k)?.display());
            }
            Ok(())
        }
        Some("--version") => {
            println!("4xlabs-alchemy {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => bail!("Ús: 4xlabs-alchemy doctor | metadata | --version"),
    }
}

#[test]
fn external_tools() {
    doctor().unwrap();
}
