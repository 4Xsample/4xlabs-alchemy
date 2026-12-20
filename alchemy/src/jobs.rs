use crate::{
    audio,
    config::{self, CATS},
    delivery, engine, probe, profiles,
    queue::{Shared, checkpoint},
    reports, storage, verify,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};
pub fn now() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64 / 1000.
}
pub fn host_paths() -> bool {
    std::env::var("ALCHEMY_HOST_PATHS").as_deref() == Ok("1")
}
pub fn bases(scope: &Path, key: &str) -> Vec<PathBuf> {
    if host_paths() {
        return vec![PathBuf::from("/")];
    }
    let mut roots = Vec::new();
    if std::env::var_os("ALCHEMY_SUPERVISED_LAN").is_some() {
        for name in ["Entrada", "Treball", "Lliurament"] {
            if name != "Entrada" || key == "torrent_base" {
                roots.push(scope.join(name));
            }
        }
    } else if let Ok(entries) = scope.read_dir() {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir()
                && !p.is_symlink()
                && !e.file_name().to_string_lossy().starts_with('.')
                && !["CONFIG", "STATE", "DATA", "CACHE"]
                    .iter()
                    .filter_map(|k| config::base(k).ok())
                    .any(|x| x.starts_with(&p))
            {
                roots.push(p);
            }
        }
    }
    if key == "torrent_base"
        && let Some(paths) = std::env::var_os("ALCHEMY_SOURCES")
    {
        roots.extend(
            std::env::split_paths(&paths)
                .filter(|p| p.is_absolute() && p.parent().is_some() && p.is_dir()),
        );
    }
    if matches!(key, "plex_destination" | "report")
        && let Some(paths) = std::env::var_os("ALCHEMY_TARGETS")
    {
        roots.extend(
            std::env::split_paths(&paths)
                .filter(|p| p.is_absolute() && p.parent().is_some() && p.is_dir()),
        );
    }
    roots.sort();
    roots
}
pub fn checked(scope: &Path, key: &str, path: &str) -> Result<PathBuf> {
    let p = Path::new(path);
    ensure!(p.is_absolute(), "{key}: cal una ruta absoluta");
    let canonical = p
        .canonicalize()
        .map_err(|e| anyhow::anyhow!("{key}: {path}: {e}"))?;
    ensure!(
        (host_paths() || p == canonical)
            && canonical.is_dir()
            && bases(scope, key).iter().any(|r| canonical.starts_with(r)),
        "{key}: ruta no disponible al pilot: {path}"
    );
    canonical
        .read_dir()
        .context("No es pot llegir la carpeta")?;
    Ok(canonical)
}
fn root(cfg: &V, key: &str, c: &str, scope: &Path) -> Result<PathBuf> {
    // A verified copy is temporary work, not a fourth configurable location.
    if key == "processed" {
        return storage::target(
            &root(cfg, "tmp_staging", c, scope)?,
            Path::new(".processed"),
        );
    }
    checked(scope, key, cfg["paths"][key].as_str().unwrap_or(""))?;
    let d = storage::root(cfg, key, c)?;
    ensure!(
        host_paths()
            || ((matches!(key, "torrent_base" | "plex_destination") || d.starts_with(scope))
                && d != scope),
        "Ruta fora de la carpeta de proves"
    );
    Ok(d)
}
pub fn plan(cfg: &V, selection: &V, scope: &Path) -> Result<(V, V)> {
    let batch = chrono::Utc::now()
        .timestamp_nanos_opt()
        .unwrap()
        .to_string();
    crate::diagnostics::cleanup(cfg);
    let _log = crate::diagnostics::begin(cfg, &batch, V::Null);
    crate::diagnostics::phase("plan");
    let mut sel = cfg["pipeline_selection"].clone();
    if !selection.is_null() {
        config::update(&mut sel, selection)?;
    }
    let direct = cfg["local_staging"] == false;
    if direct {
        for c in CATS {
            sel[c]["importar"] = json!(false);
            sel[c]["enviar"] = json!(false);
        }
    }
    let mut catalog = json!({});
    let mut items = vec![];
    let offline = json!({"enabled":false,"online":false,"count":0,"error":""});
    let mut services = json!({"radarr":offline,"sonarr":offline});
    let mut music = 0;
    let mut lossless = 0;
    let mut errors = vec![];
    let mut send = 0;
    let mut imports = 0;
    for c in CATS {
        let s = &sel[c];
        let import = s["importar"] == true;
        let convert = s["convertir"] == true;
        let load = s["enviar"] == true;
        if !import && !convert && !load {
            continue;
        }
        let key = if import || direct {
            "torrent_base"
        } else if convert {
            "tmp_staging"
        } else {
            "processed"
        };
        let dir = root(cfg, key, c, scope)?;
        if !dir.try_exists()? {
            continue;
        }
        let destination = if direct {
            Some(root(cfg, "plex_destination", c, scope)?)
        } else {
            None
        };
        // Never scan the output tree nested under a direct input.
        let mut walk = walkdir::WalkDir::new(&dir)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| {
                (e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
                    && !e.file_type().is_symlink()
                    && e.file_name() != "BDMV"
                    && !(e.depth() > 0 && destination.as_deref() == Some(e.path()))
            });
        while let Some(entry) = walk.next() {
            let entry = entry?;
            let p = entry.path();
            if entry.file_type().is_dir()
                && let Some(message) = crate::replace::pending(p)?
            {
                errors.push(message);
                walk.skip_current_dir();
                continue;
            }
            let bdmv = p.is_dir() && p.join("BDMV").is_dir() && p != dir;
            if !p.is_file() && !bdmv {
                continue;
            }
            let rel = p.strip_prefix(&dir)?;
            let ext = p
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            let song = c == "lidarr";
            let transcode = matches!(ext.as_str(), "flac" | "wav" | "alac" | "aiff");
            if song && !transcode && !matches!(ext.as_str(), "mp3" | "aac" | "ogg" | "opus" | "m4a")
            {
                continue;
            }
            if !song
                && !bdmv
                && !matches!(
                    ext.as_str(),
                    "mp4" | "m4v" | "mkv" | "mov" | "avi" | "webm" | "ts" | "iso"
                )
            {
                continue;
            }
            let id = format!("{c}:{}", rel.to_str().context("Nom no UTF-8")?);
            crate::diagnostics::file(json!(id));
            crate::diagnostics::log(
                2,
                "source",
                json!({"category":c,"bytes":p.metadata()?.len()}),
            );
            let name = p.file_name().unwrap().to_string_lossy();
            let discs = if !song && (ext == "iso" || bdmv) {
                if !convert {
                    errors.push(format!("{name}: cal seleccionar conversió"));
                    continue;
                }
                match crate::disc::scan(p) {
                    Ok(rows) => rows,
                    Err(e) => {
                        errors.push(format!("{name}: {e}"));
                        continue;
                    }
                }
            } else {
                vec![V::Null]
            };
            for mut disc in discs {
                let id = if disc.is_object() {
                    disc["id"] = json!(id);
                    format!("disc:{id}:{}", disc["playlist"])
                } else {
                    id.clone()
                };
                crate::diagnostics::file(json!(id));
                let mut job = json!({"id":id,"path":p,"name":name,"category":c,"relative":rel,"fingerprint":crate::disc::stamp(p)?,"status":"pending","progress":0,"music":song,"lossless":transcode,"import":import,"convert":convert,"load":load,"direct":direct});
                if convert && !song {
                    let media = if disc.is_object() {
                        job["disc"] = disc.clone();
                        match crate::disc::media(p, &disc) {
                            Ok(v) => v,
                            Err(e) => {
                                errors.push(format!("{name} {}: {e}", disc["playlist"]));
                                continue;
                            }
                        }
                    } else {
                        probe::probe(p)?
                    };
                    let v = probe::video(&media)?;
                    if let Err(error) = probe::hdr(v) {
                        errors.push(format!("{name}: {error}"));
                        continue;
                    }
                    let (vo, editorial_title) =
                        crate::adapters::original(cfg, c, &name, &mut services);
                    job["editorial_title"] = json!(editorial_title);
                    let mut info = audio::plan(&media, &cfg["audio_priority"], vo.as_deref());
                    if disc["hdr10_base"] == true {
                        info["warnings"].as_array_mut().unwrap().push(json!("Dolby Vision de doble capa: s’utilitza només la base HDR10 verificada per convertir a SDR."));
                    }
                    info["warnings"].as_array_mut().unwrap().push(json!("Prova experimental: decomb, retall, color, DRC i alineació sense paritat garantida."));
                    let profile = if c == "radarr" {
                        "preset_movies"
                    } else {
                        "preset_series"
                    };
                    let doc = profiles::read()?;
                    let preset = profiles::select(
                        &doc,
                        cfg["video"][profile].as_str().context("Falta perfil")?,
                    )?;
                    if let Some((primaries, matrix)) = probe::sdr_defaults(v)? {
                        info["warnings"].as_array_mut().unwrap().push(json!(format!("SDR sense etiquetes: primàries {primaries}, matriu {matrix}, transferència BT.709 segons la referència HandBrake")));
                    }
                    let mut candidates = info["tracks"].clone();
                    for row in candidates.as_array_mut().unwrap() {
                        row.as_object_mut().unwrap().remove("title");
                    }
                    crate::diagnostics::log(
                        3,
                        "audio.plan",
                        json!({"priority":cfg["audio_priority"],"vo":info["vo_lang"],"source":info["vo_source"],"selected":info["selected_tracks"],"mono":info["mono_vo"],"warnings":info["warnings"],"candidates":candidates}),
                    );
                    job["preset"] = preset.clone();
                    job["mono_vo"] = info["mono_vo"].clone();
                    job["selected_tracks"] = info["selected_tracks"].clone();
                    job["count"] = json!(info["tracks"].as_array().unwrap().len());
                    let mut item = json!({"id":id,"fingerprint":job["fingerprint"],"name":name,"display_title":name,"category":c,"path":p,"series_group":if c=="tv-sonarr"{rel.parent()}else{None},"origin":if direct{"local"}else if import{"torrent"}else{"tmp"},"source_resolution":format!("{}x{}",v["width"],v["height"]),"target_resolution":format!("{}x{}",preset["PictureWidth"],preset["PictureHeight"])});
                    item.as_object_mut()
                        .unwrap()
                        .extend(info.as_object().unwrap().clone());
                    if disc.is_object() {
                        item["disc"] = disc;
                    } else if !direct
                        && !import
                        && !load
                        && cfg["qbittorrent"]["enabled"] == false
                        && scope.join(".exclusive-synthetic").is_file()
                        && !dir.starts_with(root(cfg, "torrent_base", c, scope)?)
                    {
                        job["replacement_target"] = json!(p.with_extension("mp4"));
                        item["replacement_target"] = job["replacement_target"].clone();
                    }
                    items.push(item);
                } else if song && convert {
                    music += 1;
                    if transcode {
                        lossless += 1;
                    }
                }
                if import && !convert {
                    imports += 1;
                }
                if load && !convert && !import {
                    send += 1;
                }
                catalog[&id] = job;
            }
        }
    }
    crate::diagnostics::file(V::Null);
    for e in &errors {
        crate::diagnostics::log(1, "plan.warning", json!(e));
    }
    crate::diagnostics::log(
        2,
        "plan.ready",
        json!({"count":catalog.as_object().unwrap().len(),"selection":sel}),
    );
    let categories = |field: &str| {
        CATS.into_iter()
            .filter(|c| sel[*c][field] == true)
            .collect::<Vec<_>>()
    };
    Ok((
        json!({"plan_id":batch,"selection":sel,"audio_priority":cfg["audio_priority"],"services":services,"video_items":items,"disc_errors":errors,"music_summary":{"enabled":sel["lidarr"]["convertir"]==true,"total_tracks":music,"lossless_to_convert":lossless,"target_format":"MP3","target_bitrate":"320k"},"transfer_summary":{"import_categories":categories("importar"),"convert_categories":categories("convertir"),"send_categories":categories("enviar"),"import_only_files":imports,"send_ready_files":send}}),
        catalog,
    ))
}
pub fn path(job: &V) -> Result<PathBuf> {
    let p = PathBuf::from(job["path"].as_str().context("Sense font")?);
    ensure!(
        p.canonicalize()? == p && crate::disc::stamp(&p)? == job["fingerprint"],
        "Font modificada"
    );
    Ok(p)
}
fn phase(q: &Shared, stage: &'static str) -> Result<()> {
    crate::diagnostics::phase(stage);
    checkpoint(q)?;
    let mut state = q.lock().unwrap();
    state.status["phase"] = json!(stage);
    state.status["transfer"] = V::Null;
    state.status["current_eta"] = json!("");
    crate::queue::progress(&mut state, 0.);
    state.save()
}
// A handoff carries the verified local path, never a dependency on the remote source.
struct Work {
    job: V,
    src: PathBuf,
    rel: PathBuf,
    before: Instant,
    original_size: Option<u64>,
    remux: Option<tempfile::TempDir>,
    stamp: Option<String>,
    budget: Option<crate::staging_budget::Lease>,
    ceiling: u64,
    cleanup: Vec<crate::staging_cleanup::Staged>,
    delivered_stamp: Option<String>,
}
impl Work {
    fn new(job: V) -> Self {
        let src = PathBuf::from(job["path"].as_str().unwrap());
        let rel = PathBuf::from(job["relative"].as_str().unwrap());
        Self {
            job,
            src,
            rel,
            before: Instant::now(),
            original_size: None,
            remux: None,
            stamp: None,
            budget: None,
            ceiling: 0,
            cleanup: vec![],
            delivered_stamp: None,
        }
    }
    fn begin(&self, q: &Shared, cfg: &V, batch: &str) -> crate::diagnostics::Scope {
        let row = self.job["row"].as_u64().unwrap() as usize;
        crate::queue::select(row);
        q.lock().unwrap().status["files"][row]["status"] = json!("running");
        crate::diagnostics::begin(cfg, batch, self.job["id"].clone())
    }
    fn waiting(&self, q: &Shared, next: &str) {
        let mut s = q.lock().unwrap();
        let row = &mut s.status["files"][self.job["row"].as_u64().unwrap() as usize];
        row["status"] = json!("waiting");
        row["phase"] = json!(next);
        row["progress"] = json!(0);
        row["transfer"] = V::Null;
        row["eta"] = json!("");
    }
    fn reserve(
        &mut self,
        q: &Shared,
        budget: &std::sync::Arc<crate::staging_budget::Budget>,
    ) -> Result<()> {
        let source = path(&self.job)?;
        let bytes = if source.is_dir() {
            crate::staging_budget::bytes(&source)?
        } else {
            source.metadata()?.len()
        };
        self.ceiling = crate::staging_budget::bound(bytes)?;
        let mut size = 0u64;
        let mut add = |n| -> Result<()> {
            size = size
                .checked_add(n)
                .context("Reserva temporal fora de rang")?;
            Ok(())
        };
        if self.job["disc"].is_object() {
            add(self.ceiling)?;
        } else if self.job["import"] == true {
            add(bytes)?;
        }
        if self.job["convert"] == true {
            add(self.ceiling)?;
        }
        if self.job["load"] == true && self.job["direct"] != true {
            add(
                if self.job["convert"] == true || self.job["disc"].is_object() {
                    self.ceiling
                } else {
                    bytes
                },
            )?;
        }
        if size != 0 {
            self.budget = Some(budget.acquire(size, Some(q))?);
        }
        Ok(())
    }
    fn prepare(&mut self, q: &Shared, cfg: &V, scope: &Path) -> Result<()> {
        let j = &self.job;
        let c = j["category"].as_str().context("Categoria")?;
        let src = path(j)?;
        self.original_size = Some(src.metadata()?.len());
        if j["disc"].is_object() {
            phase(q, "extract")?;
            let stage = root(
                cfg,
                if j["direct"] == true {
                    "plex_destination"
                } else {
                    "tmp_staging"
                },
                c,
                scope,
            )?;
            config::mkdir(&stage)?;
            let tmp = tempfile::tempdir_in(stage)?;
            crate::staging_budget::track(tmp.path())?;
            self.src = tmp.path().join("remux.mkv");
            crate::disc::remux(q, &src, &j["disc"], &self.src, self.ceiling)?;
            path(j)?;
            self.remux = Some(tmp);
        } else if j["import"] == true {
            phase(q, "extract")?;
            self.src = storage::target(&root(cfg, "tmp_staging", c, scope)?, &self.rel)?;
            delivery::deliver(Some(q), &src, &self.src)?;
            self.cleanup
                .push(crate::staging_cleanup::Staged::record(&self.src)?);
        } else if j["load"] == true && j["convert"] != true && j["direct"] != true {
            // A send-only job is planned from the managed .processed directory.
            if let Some(input) = crate::staging_cleanup::input_for(&self.src)? {
                self.cleanup.push(input);
            }
            self.cleanup
                .push(crate::staging_cleanup::Staged::record(&self.src)?);
        }
        self.stamp = Some(storage::stamp(&self.src)?);
        if j["import"] == true || j["disc"].is_object() {
            increment(q, "extract_done");
        }
        Ok(())
    }
    fn check(&self) -> Result<()> {
        ensure!(
            self.stamp.as_ref() == Some(&storage::stamp(&self.src)?),
            "Còpia modificada entre fases"
        );
        Ok(())
    }
    fn transform(&mut self, q: &Shared, cfg: &V, scope: &Path) -> Result<()> {
        let j = &self.job;
        let c = j["category"].as_str().context("Categoria")?;
        phase(q, "transform")?;
        self.check()?;
        let src = self.src.clone();
        let mut rel = self.rel.clone();
        let video = j["music"] != true;
        if video {
            rel.set_extension("mp4");
        } else if j["lossless"] == true {
            rel.set_extension("mp3");
        }
        let out = storage::target(
            &root(
                cfg,
                if j["direct"] == true {
                    "plex_destination"
                } else if j["overwrite"] == true {
                    "tmp_staging"
                } else {
                    "processed"
                },
                c,
                scope,
            )?,
            &rel,
        )?;
        ensure!(
            src != out || j["overwrite"] == true,
            "Origen i sortida coincidents: es conserva l’original. Tria un altre destí."
        );
        if !video && j["lossless"] != true {
            storage::transfer(Some(q), &src, &out)?;
        } else {
            let order: Vec<usize> =
                serde_json::from_value(j.get("selected_tracks").cloned().unwrap_or(json!([])))?;
            let mono: Vec<usize> =
                serde_json::from_value(j.get("mono_vo").cloned().unwrap_or(json!([])))?;
            let encode = |temp: &Path| {
                if video {
                    engine::video_job(
                        q,
                        &src,
                        temp,
                        &j["preset"],
                        &order,
                        &mono,
                        &j["audio_labels"],
                        j["editorial_title"].as_str(),
                        Some(self.ceiling),
                    )
                } else {
                    engine::music(q, &src, temp, Some(self.ceiling))
                }
            };
            if j["overwrite"] == true {
                ensure!(
                    scope.join(".exclusive-synthetic").is_file()
                        && j["replacement_target"] == json!(out)
                        && path(j)? == src
                );
                crate::replace::publish(q, &src, &out, j, &order, encode)?;
            } else {
                verify::publish(q, &src, &out, &order, &mono, encode)?;
            }
        }
        if j["direct"] != true && j["overwrite"] != true {
            if let Some(input) = self.cleanup.first() {
                crate::staging_cleanup::remember_input(&out, input)?;
            }
            self.cleanup
                .push(crate::staging_cleanup::Staged::record(&out)?);
        }
        self.src = out;
        self.rel = rel;
        self.remux = None;
        self.stamp = Some(storage::stamp(&self.src)?);
        increment(q, "transform_done");
        if j["import"] == true
            && j["load"] == true
            && !j["disc"].is_object()
            && cfg["qbittorrent"]["enabled"] == true
            && cfg["qbittorrent"]["modify_torrent_category"] == true
        {
            delivery::remember(&self.src, j)?;
        }
        Ok(())
    }
    fn send(&mut self, q: &Shared, cfg: &V, scope: &Path) -> Result<()> {
        phase(q, "load")?;
        self.check()?;
        let c = self.job["category"].as_str().context("Categoria")?;
        let library = storage::target(&root(cfg, "plex_destination", c, scope)?, &self.rel)?;
        delivery::deliver(Some(q), &self.src, &library)?;
        self.delivered_stamp = Some(storage::stamp(&library)?);
        self.src = library;
        increment(q, "load_done");
        Ok(())
    }
}
fn increment(q: &Shared, k: &str) {
    let mut state = q.lock().unwrap();
    state.status[k] = json!(state.status[k].as_u64().unwrap_or(0) + 1);
}
pub fn start(q: &Shared, cfg: V, scope: PathBuf, body: V) -> Result<V> {
    let mut state = q.lock().unwrap();
    ensure!(
        !state.active() && state.plan.is_object(),
        "Cal revisar el pla"
    );
    ensure!(
        body["pipeline_selection"].is_null()
            || body["pipeline_selection"] == state.plan["selection"]
    );
    ensure!(
        body["overwrite"] != true,
        "Substitució bloquejada en proves"
    );
    ensure!(
        state.plan["plan_id"].is_string() && state.plan["plan_id"] == body["plan_id"],
        "Pla caducat: revisa la selecció"
    );
    let overwrite: Vec<String> =
        serde_json::from_value(body.get("overwrite_ids").cloned().unwrap_or(json!([])))?;
    ensure!(
        overwrite
            .iter()
            .all(|id| state.catalog[id]["replacement_target"].is_string()),
        "Substitució no autoritzada"
    );
    let budget_lock = crate::staging_budget::lock()?;
    let budget = crate::staging_budget::Budget::from_config(&cfg)?;
    let mut files = vec![];
    for (id, j) in state.catalog.as_object_mut().unwrap() {
        j["overwrite"] = json!(overwrite.contains(id));
        if body["excluded_ids"]
            .as_array()
            .is_some_and(|x| x.iter().any(|a| a == id))
        {
            continue;
        }
        if j["disc"].is_object() {
            let Some(label) = body["disc_editions"].get(id).and_then(V::as_str) else {
                continue;
            };
            ensure!(
                label.len() <= 90
                    && label
                        .chars()
                        .all(|c| c.is_alphanumeric() || " -_".contains(c)),
                "Etiqueta no vàlida"
            );
            let p = Path::new(j["path"].as_str().context("disc")?);
            let rel = p.strip_prefix(root(
                &cfg,
                if j["import"] == true || j["direct"] == true {
                    "torrent_base"
                } else {
                    "tmp_staging"
                },
                j["category"].as_str().context("categoria")?,
                &scope,
            )?)?;
            let name = format!(
                "{} - PL{:05}{}.mp4",
                rel.file_stem().context("disc")?.to_string_lossy(),
                j["disc"]["playlist"].as_u64().context("playlist")?,
                if label.is_empty() {
                    String::new()
                } else {
                    format!(" - {label}")
                }
            );
            j["relative"] = json!(rel.with_file_name(&name));
            j["name"] = json!(name);
        }
        path(j)?;
        if let Some(n) = j["count"].as_u64() {
            let tracks = body["audio_plan"].get(id).unwrap_or(&j["selected_tracks"]);
            let order: Vec<u64> = serde_json::from_value(tracks.clone())?;
            ensure!(
                !order.is_empty()
                    && order.iter().all(|i| *i > 0 && *i <= n)
                    && order.iter().collect::<std::collections::HashSet<_>>().len() == order.len()
            );
            let mut labels = json!({});
            if let Some(raw) = body["audio_labels"].get(id) {
                for (key, value) in raw.as_object().context("Noms de pista no vàlids")? {
                    let index = key.parse::<u64>()?;
                    ensure!(
                        order.contains(&index) && index.to_string() == *key,
                        "Pista no seleccionada"
                    );
                    let name = value.as_str().context("Nom de pista no vàlid")?.trim();
                    ensure!(
                        name.chars().count() <= 100 && !name.chars().any(char::is_control),
                        "Nom de pista no vàlid"
                    );
                    if !name.is_empty() {
                        labels[key] = json!(name);
                    }
                }
            }
            j["audio_labels"] = labels;
            j["override"] = json!(j["selected_tracks"] != json!(order));
            j["selected_tracks"] = json!(order);
        }
        j["row"] = json!(files.len());
        files.push(json!({"id":id,"media_type":if j["music"]==true{"audio"}else{"video"},"name":j["name"],"category":j["category"],"status":"pending","progress":0}));
    }
    ensure!(!files.is_empty(), "Pla buit");
    let mut limits = config::limits(&cfg)?;
    let serial = cfg["concurrency"]["serial"] == true || !overwrite.is_empty();
    for (index, kind) in ["video", "audio"].into_iter().enumerate() {
        limits[index] = limits[index].min(files.iter().filter(|f| f["media_type"] == kind).count());
    }
    state.ordered = files
        .iter()
        .map(|f| f["id"].as_str().unwrap().to_owned())
        .collect();
    let count = |field: &str| {
        state
            .ordered
            .iter()
            .filter(|id| state.catalog[*id][field] == true)
            .count()
    };
    state.status = json!({"pipeline":"running","phase":null,"files":files,"files_count":files.len(),"current_file":"","current_progress":0,"current_eta":"","last_error":"","started_at":now(),"finished_at":null,"selection":state.plan["selection"],"results":{"ok":0,"fail":0},"extract_done":0,"extract_total":state.ordered.iter().filter(|id|state.catalog[*id]["import"]==true || state.catalog[*id]["disc"].is_object()).count(),"transform_done":0,"transform_total":count("convert"),"load_done":0,"load_total":count("load"),"qbittorrent":{"enabled":cfg["qbittorrent"]["enabled"]==true,"pending":0,"successes":0,"failures":0,"actions":[]}});
    let batch = body["plan_id"].as_str().unwrap().to_owned();
    state.status["diagnostic_id"] = json!(batch);
    state.status["concurrency"] = cfg["concurrency"].clone();
    state.status["local_staging"] = cfg["local_staging"].clone();
    state.save()?;
    let status = state.status.clone();
    drop(state);
    let q = q.clone();
    std::thread::spawn(move || {
        let _budget_lock = budget_lock;
        let _batch_log = crate::diagnostics::begin(&cfg, &batch, V::Null);
        crate::diagnostics::log(
            2,
            "batch.start",
            json!({"concurrency":cfg["concurrency"],"serial":serial,"limits":limits}),
        );
        let rows = std::sync::Mutex::new(Vec::new());
        let finish = |work: Work, local: PathBuf, result: Result<()>| {
            let Work {
                job: j,
                src,
                before,
                original_size,
                cleanup,
                budget: _lease,
                delivered_stamp,
                ..
            } = work;
            let out = result.map(|_| src);
            let bytes = out
                .as_ref()
                .ok()
                .and_then(|p| p.metadata().ok())
                .map(|m| m.len());
            let level = if out.is_err() {
                0
            } else if bytes.zip(original_size).is_some_and(|(b, a)| b > a) {
                1
            } else {
                2
            };
            crate::diagnostics::log(
                level,
                "job.result",
                json!({"input_bytes":original_size,"output_bytes":bytes,"seconds":before.elapsed().as_secs_f64(),"success":out.is_ok(),"error":out.as_ref().err().map(|e|format!("{e:#}"))}),
            );
            crate::diagnostics::finish();
            let action = if let Ok(published) = &out
                && checkpoint(&q).is_ok()
            {
                delivery::confirm(&cfg, &j, &local, published)
            } else {
                Ok(false)
            };
            // A pending multi-file pack already has a durable per-member delivery proof.
            // Keeping its bytes until the last member would deadlock packs larger than staging.
            let confirmed_for_cleanup = action.is_ok()
                || action.as_ref().err().is_some_and(|e| {
                    let reason = e.to_string();
                    reason.starts_with("Lot pendent:")
                        || reason
                            .starts_with("Torrent no identificat inequívocament per ruta i mida")
                });
            let cleaning: Result<()> = (|| {
                if let Ok(published) = &out
                    && confirmed_for_cleanup
                    && j["load"] == true
                    && j["direct"] != true
                    && !cleanup.is_empty()
                {
                    let stage = checked(
                        &scope,
                        "tmp_staging",
                        cfg["paths"]["tmp_staging"]
                            .as_str()
                            .context("Falta staging")?,
                    )?;
                    let library = checked(
                        &scope,
                        "plex_destination",
                        cfg["paths"]["plex_destination"]
                            .as_str()
                            .context("Falta biblioteca")?,
                    )?;
                    // If the operator pointed the two roles at intersecting trees, refuse deletion.
                    ensure!(
                        !stage.starts_with(&library) && !library.starts_with(&stage),
                        "La biblioteca i el staging se solapen; temporals conservats"
                    );
                    if let Some(torrent) = cfg["paths"]["torrent_base"]
                        .as_str()
                        .filter(|v| !v.is_empty())
                    {
                        let source = Path::new(torrent).canonicalize()?;
                        ensure!(
                            !stage.starts_with(&source) && !source.starts_with(&stage),
                            "La font de descàrregues i el staging se solapen; temporals conservats"
                        );
                    }
                    let original = if j["import"] == true || j["convert"] == true {
                        Some(Path::new(j["path"].as_str().context("Falta origen")?))
                    } else {
                        None
                    };
                    let published_stamp = delivered_stamp
                        .as_deref()
                        .context("Falta comprovant del lliurament")?;
                    for entry in &cleanup {
                        entry.remove(&stage, original, published, published_stamp)?;
                    }
                    crate::staging_cleanup::forget(&local)?;
                }
                Ok(())
            })();
            let cleanup_error = cleaning.err().map(|e| e.to_string());
            if let Some(error) = &cleanup_error {
                crate::diagnostics::log(1, "staging.cleanup_failed", json!({"error":error}));
            }
            let mut s = q.lock().unwrap();
            if let Some(error) = &cleanup_error {
                s.status["last_error"] = json!(error);
            }
            if !matches!(action, Ok(false)) {
                crate::diagnostics::log(
                    if action.is_ok() { 2 } else { 1 },
                    "qbittorrent.confirm",
                    json!({"ok":action.is_ok()}),
                );
                let a = &mut s.status["qbittorrent"];
                a["enabled"] = json!(true);
                let reason=action.as_ref().err().map(|e|{
                    let msg=e.to_string();
                    if ["Lot pendent:","Categoria inexistent:","Torrent no identificat", "Original absent", "Falta la còpia", "El resultat local", "Canvi no confirmat"].iter().any(|prefix|msg.starts_with(prefix)){msg}else{"Recategorització sense confirmar: revisa la font i la connexió amb qBittorrent".to_owned()}
                });
                let count = if reason
                    .as_deref()
                    .is_some_and(|v| v.starts_with("Lot pendent:"))
                {
                    "pending"
                } else if action.is_ok() {
                    "successes"
                } else {
                    "failures"
                };
                a[count] = json!(a[count].as_u64().unwrap_or_default() + 1);
                a["actions"].as_array_mut().unwrap().push(json!({"success":action.is_ok(),"media_name":j["name"],"source_category":j["category"],"target_category":cfg["qbittorrent"]["processed_category"],"error":reason}));
            }
            let key = if out.is_ok() { "ok" } else { "fail" };
            s.status["results"][key] = json!(s.status["results"][key].as_u64().unwrap_or(0) + 1);
            let err = out.as_ref().err().map(|e| e.to_string());
            if err.is_some() {
                s.status["last_error"] = json!(err);
            }
            for f in s.status["files"].as_array_mut().unwrap() {
                if f["id"] == j["id"] {
                    f["status"] = json!(if out.is_ok() { "done" } else { "error" });
                    if out.is_ok() {
                        f["progress"] = json!(100);
                    }
                }
            }
            rows.lock().unwrap().push(json!({"row":j["row"],"file_id":j["id"],"name":j["name"],"category":j["category"],"media_type":if j["music"]==true{"audio"}else{"video"},"success":out.is_ok(),"path":j["path"],"error":err,"duration_seconds":before.elapsed().as_secs_f64(),"original_size":original_size,"output_size":bytes,"cleanup_error":cleanup_error,"output_path":out.ok()}));
        };
        // Unbounded channels carry descriptors, not media. A blocked send cannot stall extraction.
        std::thread::scope(|pool| {
            use std::sync::{Mutex, mpsc::channel};
            let (load_tx, load_rx) = channel::<Work>();
            let (video_tx, video_rx) = channel::<Work>();
            let (audio_tx, audio_rx) = channel::<Work>();
            let (cfg, q, scope, batch, finish) = (&cfg, &q, &scope, batch.as_str(), &finish);
            pool.spawn(move || {
                for mut work in load_rx {
                    if checkpoint(q).is_err() {
                        break;
                    }
                    let _log = work.begin(q, cfg, batch);
                    let local = work.src.clone();
                    let result = if work.job["direct"] == true {
                        work.check()
                    } else {
                        work.send(q, cfg, scope)
                    };
                    finish(work, local, result);
                }
            });
            let forward = move |work: Work, result: Result<()>| {
                if result.is_ok()
                    && (work.job["load"] == true
                        || (work.job["direct"] == true
                            && cfg["qbittorrent"]["enabled"] == true
                            && cfg["qbittorrent"]["modify_torrent_category"] == true))
                {
                    work.waiting(q, "load");
                    let _ = load_tx.send(work);
                } else {
                    let local = work.src.clone();
                    finish(work, local, result);
                }
            };
            for (rx, n) in [
                (video_rx, if serial { 1 } else { limits[0] }),
                (audio_rx, if serial { 0 } else { limits[1] }),
            ] {
                let rx = std::sync::Arc::new(Mutex::new(rx));
                for _ in 0..n {
                    let rx = rx.clone();
                    let forward = forward.clone();
                    pool.spawn(move || {
                        loop {
                            let received = rx.lock().unwrap().recv();
                            let Ok(mut work) = received else { break };
                            if checkpoint(q).is_err() {
                                break;
                            }
                            let _log = work.begin(q, cfg, batch);
                            let result = work.transform(q, cfg, scope);
                            forward(work, result);
                        }
                    });
                }
            }
            while checkpoint(q).is_ok() {
                let j = {
                    let mut s = q.lock().unwrap();
                    if s.status["pipeline"] != "running" {
                        continue;
                    }
                    if s.ordered.is_empty() {
                        break;
                    }
                    let id = s.ordered.remove(0);
                    s.catalog[&id].clone()
                };
                let mut work = Work::new(j);
                let _log = work.begin(q, cfg, batch);
                let j = &work.job;
                crate::diagnostics::log(
                    3,
                    "job.settings",
                    json!({"preset":j["preset"]["PresetName"],"quality":j["preset"]["VideoQualitySlider"],"tracks":j["selected_tracks"],"manual_change":j["override"],"mono":j["mono_vo"],"playlist":j["disc"]["playlist"]}),
                );
                let result = work
                    .reserve(q, &budget)
                    .and_then(|_| work.prepare(q, cfg, scope));
                if result.is_ok() && work.job["convert"] == true {
                    let tx = if !serial && work.job["music"] == true {
                        &audio_tx
                    } else {
                        &video_tx
                    };
                    work.waiting(q, "transform");
                    let _ = tx.send(work);
                } else {
                    forward(work, result);
                }
            }
        });
        let mut rows = rows.into_inner().unwrap();
        rows.sort_by_key(|r| r["row"].as_u64());
        for row in &mut rows {
            row.as_object_mut().unwrap().remove("row");
        }
        let mut s = q.lock().unwrap();
        s.status["pipeline"] = json!(if s.status["pipeline"] == "stopping" {
            "stopped"
        } else if s.status["results"]["fail"] != 0 {
            "error"
        } else {
            "completed"
        });
        if s.status["pipeline"] == "stopped" {
            for f in s.status["files"].as_array_mut().unwrap() {
                if matches!(
                    f["status"].as_str(),
                    Some("waiting" | "running" | "pending")
                ) {
                    f["status"] = json!("stopped");
                }
            }
        }
        s.status["finished_at"] = json!(now());
        crate::diagnostics::log(2, "batch.end", s.status["results"].clone());
        s.status["phase"] = V::Null;
        s.status["transfer"] = V::Null;
        s.status["current_eta"] = json!("");
        s.plan = V::Null;
        if config::base("STATE")
            .and_then(|d| reports::save(&d.join("reports"), &s.status, &rows))
            .is_err()
        {
            s.status["last_error"] = json!("No s’ha pogut desar l’informe");
        }
        if s.save().is_err() {
            s.status["last_error"] = json!("No s’ha pogut desar l’estat");
        }
    });
    Ok(status)
}
