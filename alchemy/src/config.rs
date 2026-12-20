use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

pub const CATS: [&str; 3] = ["lidarr", "tv-sonarr", "radarr"];
pub fn base(kind: &str) -> Result<PathBuf> {
    let default = match kind {
        "CONFIG" => ".config",
        "DATA" => ".local/share",
        "STATE" => ".local/state",
        "CACHE" => ".cache",
        _ => anyhow::bail!("Tipus XDG desconegut"),
    };
    let dir = env::var_os(format!("XDG_{kind}_HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(default))
        })
        .context("Cal una ruta XDG absoluta")?;
    Ok(dir.join("4xlabs-alchemy"))
}
pub fn mkdir(p: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(p)?;
    ensure!(!p.is_symlink() && p.is_dir(), "Directori no vàlid");
    Ok(())
}
pub fn write(path: &Path, data: &[u8], replace: bool) -> Result<()> {
    let parent = path.parent().context("Falta directori")?;
    mkdir(parent)?;
    let mut f = tempfile::NamedTempFile::new_in(parent)?;
    f.write_all(data)?;
    f.as_file().sync_all()?;
    if replace {
        f.persist(path)?;
    } else {
        f.persist_noclobber(path)?;
    }
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}
pub fn file() -> Result<PathBuf> {
    Ok(base("CONFIG")?.join("config.json"))
}
pub fn defaults() -> V {
    let mut v = json!({"paths":{"torrent_base":"","tmp_staging":"","plex_destination":""},"video":{"preset_movies":"4Xmovie","preset_series":"4Xseries"},"categories":{},"audio_priority":["cat","spa","vo"],"pipeline_selection":{},"qbittorrent":{"enabled":false,"host":"","port":8080,"url":"","username":"","processed_category":"processat","modify_torrent_category":false,"categories":{}},"radarr":{"enabled":false,"url":""},"sonarr":{"enabled":false,"url":""}});
    v["local_staging"] = json!(false);
    v["staging_limit_gib"] = json!(200);
    v["diagnostics"] = json!({"level":"DEBUG","days":14});
    v["concurrency"] = json!({"video":1,"audio":1,"serial":true});
    for c in CATS {
        v["categories"][c] = json!(c);
        v["qbittorrent"]["categories"][c] = json!(c);
        v["pipeline_selection"][c] = json!({"importar":false,"convertir":false,"enviar":false});
    }
    v
}
// Only known keys and the corresponding types; never ingest passwords or API keys.
pub fn update(dst: &mut V, input: &V) -> Result<()> {
    if let Some(obj) = dst.as_object_mut() {
        let src = input.as_object().context("Cal un objecte")?;
        for (k, d) in obj {
            if let Some(v) = src.get(k) {
                update(d, v)?;
            }
        }
    } else {
        ensure!(
            (dst.is_string() && input.is_string())
                || (dst.is_boolean() && input.is_boolean())
                || (dst.is_number() && input.as_u64().is_some_and(|n| n <= 65535))
                || (dst.is_array() && input.as_array().is_some_and(|a| a.iter().all(V::is_string))),
            "Tipus incompatible"
        );
        *dst = input.clone();
    }
    Ok(())
}
fn validate_endpoints(cfg: &V) -> Result<()> {
    for id in ["radarr", "sonarr", "qbittorrent"] {
        for field in ["url", "host"] {
            ensure!(
                !cfg[id][field]
                    .as_str()
                    .unwrap_or("")
                    .contains(['@', '?', '#']),
                "URL no admesa"
            );
        }
    }
    Ok(())
}
pub fn limits(cfg: &V) -> Result<[usize; 2]> {
    crate::diagnostics::validate(&cfg["diagnostics"])?;
    crate::staging_budget::cap(cfg)?;
    let mut limits = [1; 2];
    for (i, key) in ["video", "audio"].into_iter().enumerate() {
        let n = cfg["concurrency"][key].as_u64().unwrap_or(0);
        ensure!(
            (1..=16).contains(&n),
            "{key}: tria entre 1 i 16 processos simultanis"
        );
        limits[i] = n as usize;
    }
    Ok(limits)
}
pub fn load() -> Result<V> {
    let mut cfg = defaults();
    let f = file()?;
    if f.try_exists()? {
        let v: V = serde_json::from_slice(&fs::read(f)?)?;
        merge_saved(&mut cfg, &v)?;
    }
    limits(&cfg)?;
    validate_endpoints(&cfg)?;
    Ok(cfg)
}
fn merge_saved(cfg: &mut V, v: &V) -> Result<()> {
    // Pre-D024 installations always staged. Never silently change their workflow.
    if v.get("local_staging").is_none()
        && v["paths"]["tmp_staging"]
            .as_str()
            .is_some_and(|p| !p.is_empty())
    {
        cfg["local_staging"] = json!(true);
    }
    update(cfg, v)
}
#[test]
fn staging_migration() -> Result<()> {
    for (saved, expected) in [
        (json!({}), false),
        (json!({"paths":{"tmp_staging":"/work"}}), true),
        (
            json!({"paths":{"tmp_staging":"/work"},"local_staging":false}),
            false,
        ),
    ] {
        let mut cfg = defaults();
        merge_saved(&mut cfg, &saved)?;
        assert_eq!(cfg["local_staging"], expected);
    }
    Ok(())
}
pub fn import(path: &Path) -> Result<()> {
    let legacy: V = serde_yaml_ng::from_slice(&fs::read(path)?)
        .map_err(|_| anyhow::anyhow!("YAML no vàlid"))?;
    let mut cfg = defaults();
    update(&mut cfg, &legacy)?;
    limits(&cfg)?;
    validate_endpoints(&cfg)?;
    if let Some(a) = legacy.pointer("/audio/priority") {
        update(&mut cfg["audio_priority"], a)?;
    }
    for k in ["radarr", "sonarr", "qbittorrent"] {
        cfg[k]["enabled"] = json!(false);
    }
    for p in cfg["paths"].as_object_mut().unwrap().values_mut() {
        if let Some(rel) = p.as_str().and_then(|s| s.strip_prefix("~/")) {
            *p = json!(PathBuf::from(env::var_os("HOME").context("HOME")?).join(rel));
        }
    }
    write(&file()?, &serde_json::to_vec_pretty(&cfg)?, false)?;
    println!(
        "Configuració nova; revisa els camins, instal·la els presets i configura credencials externes. Integracions desactivades."
    );
    Ok(())
}
#[test]
fn safe_merge() {
    let mut v = defaults();
    update(
        &mut v,
        &json!({"radarr":{"api_key":"synthetic","enabled":true}}),
    )
    .unwrap();
    assert!(v["radarr"]["enabled"] == true);
    assert!(!v.to_string().contains("synthetic"));
    assert!(update(&mut v, &json!({"paths":3})).is_err());
}
#[test]
fn no_clobber() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("file");
    write(&f, b"old", false).unwrap();
    assert!(write(&f, b"new", false).is_err());
    assert_eq!(fs::read(f).unwrap(), b"old");
}
