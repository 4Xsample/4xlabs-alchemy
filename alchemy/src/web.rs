use crate::{
    audio, config, jobs,
    queue::{Queue, Shared},
    reports,
};
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Query, State},
    http::{Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use serde_json::{Value as V, json};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};
#[derive(Clone)]
struct App {
    q: Shared,
    scope: PathBuf,
    guard: Arc<Mutex<()>>,
}
fn lan() -> bool {
    std::env::var_os("ALCHEMY_SUPERVISED_LAN").as_deref() == Some(std::ffi::OsStr::new("1"))
}
fn valid_host(host: &str, port: u16, shared: bool) -> bool {
    let Ok(addr) = host.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    addr.port_u16() == Some(port)
        && !addr.host().is_empty()
        && !host.contains('@')
        && (shared || addr.host() == "127.0.0.1")
}
#[test]
fn listener_hosts() {
    assert!(valid_host("127.0.0.1:1313", 1313, false));
    assert!(!valid_host("node.local:1313", 1313, false));
    assert!(valid_host("node.local:1313", 1313, true));
    assert!(valid_host("192.168.10.2:1313", 1313, true));
    assert!(!valid_host("node.local:1234", 1313, true));
    assert!(!valid_host("invalid@node.local:1313", 1313, true));
}
async fn origin(State(port): State<u16>, req: Request<Body>, next: Next) -> Response {
    let h = req.headers();
    let host = h.get("host").and_then(|v| v.to_str().ok()).unwrap_or("");
    if !valid_host(host, port, lan())
        || h.get("origin")
            .is_some_and(|o| o != format!("http://{host}").as_str())
        || h.get("sec-fetch-site")
            .is_some_and(|s| s != "same-origin" && s != "none")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if req.method() != axum::http::Method::GET && !h.contains_key("origin") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert("x-frame-options", "DENY".parse().unwrap());
    response
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    response
}
fn boot(action: &str) -> Result<V> {
    use std::{
        io::{Read, Write},
        os::unix::net::UnixStream,
        time::Duration,
    };
    let path = std::env::var_os("ALCHEMY_BOOT_SOCKET").context("Cal el servei del pilot")?;
    let mut socket = UnixStream::connect(path)?;
    socket.set_read_timeout(Some(Duration::from_secs(20)))?;
    socket.write_all(action.as_bytes())?;
    let mut response = Vec::new();
    socket.take(1024).read_to_end(&mut response)?;
    Ok(serde_json::from_slice(&response)?)
}
fn metadata_root(app: &App, path: &str) -> Result<PathBuf> {
    let base = jobs::checked(&app.scope, "plex_destination", path)?;
    if jobs::host_paths() {
        let cfg = config::load()?;
        let roots = match std::env::var_os("ALCHEMY_METADATA_ROOTS").filter(|v| !v.is_empty()) {
            Some(roots) => std::env::split_paths(&roots).collect::<Vec<_>>(),
            None => cfg["paths"]["plex_destination"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .into_iter()
                .collect(),
        };
        ensure!(
            roots
                .into_iter()
                .filter(|p| p.is_absolute())
                .filter_map(|p| p.canonicalize().ok())
                .any(|p| p.parent().is_some() && base.starts_with(p)),
            "Tria una arrel de metadades autoritzada o una subcarpeta"
        );
    }
    Ok(base)
}
fn metadata_api(app: &App, url: &str, query: &HashMap<String, String>) -> Result<Response> {
    use std::sync::OnceLock;
    // Bound FFmpeg, FFprobe and filesystem work even with multiple browser tabs.
    static LIMIT: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    let _permit = LIMIT
        .get_or_init(|| tokio::sync::Semaphore::new(4))
        .try_acquire()
        .context("Hi ha massa inspeccions actives; torna-ho a provar")?;
    let base = metadata_root(app, query.get("root").context("Falta l’arrel")?)?;
    if url == "/api/metadata/files" {
        let mut paths = Vec::new();
        for p in crate::metadata::inventory(&base) {
            let p = p?;
            ensure!(
                paths.len() < 30_000,
                "Més de 30.000 fitxers; tria una subcarpeta o usa la CLI"
            );
            paths.push(
                p.strip_prefix(&base)?
                    .to_str()
                    .context("Nom de fitxer no UTF-8")?
                    .to_owned(),
            );
        }
        return Ok(Json(json!({"files":paths})).into_response());
    }
    let path =
        crate::metadata_apply::resolve(&base, query.get("file").context("Falta un fitxer")?)?;
    match url {
        "/api/metadata/dialogue" => {
            let start = query.get("start").context("Falta la posició")?.parse()?;
            Ok(Json(audio::metadata_dialogue(&path, start)?).into_response())
        }
        "/api/metadata/inspect" => Ok(Json(crate::metadata::inspect(
            &path,
            query.get("assume").is_some_and(|s| s == "1"),
        )?)
        .into_response()),
        "/api/metadata/audition" => {
            let track = query.get("track").context("Falta la pista")?.parse()?;
            let start = query.get("start").context("Falta la posició")?.parse()?;
            Ok((
                [("content-type", "audio/wav")],
                audio::audition(&path, track, start)?,
            )
                .into_response())
        }
        _ => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

fn api(
    app: App,
    method: &str,
    url: &str,
    query: HashMap<String, String>,
    body: V,
) -> Result<Response> {
    if method == "GET" && url.starts_with("/api/metadata/") {
        return metadata_api(&app, url, &query);
    }
    if method == "POST" && url == "/api/metadata/apply" {
        ensure!(body["confirm"] == true, "Cal una confirmació explícita");
        let _l = app
            .guard
            .try_lock()
            .map_err(|_| anyhow::anyhow!("Hi ha una altra operació en curs"))?;
        ensure!(
            !app.q.lock().unwrap().active(),
            "Espera que acabi el lot d’Alchemy"
        );
        let base = metadata_root(&app, body["root"].as_str().context("Falta l’arrel")?)?;
        ensure!(
            base.parent().is_some(),
            "No es pot escriure amb l’arrel del sistema"
        );
        return Ok(Json(crate::metadata_apply::apply(
            &base,
            body["file"].as_str().context("Falta fitxer")?,
            body["stamp"].as_str().context("Falta empremta")?,
            body["decisions"].as_array().context("Falten decisions")?,
            body["title"].as_str(),
        )?)
        .into_response());
    }
    let q = &app.q;
    let dir = config::base("STATE")?.join("reports");
    let cfg = config::load()?;
    if matches!(url, "/api/audition" | "/api/dialogue") {
        ensure!(query.len() <= 3);
    }
    let result = match (method, url) {
        ("GET", "/api/folders") => {
            let key = query.get("kind").context("Falta tipus de ruta")?;
            let path = query.get("path").map(String::as_str).unwrap_or("");
            let roots = jobs::bases(&app.scope, key);
            if path.is_empty() {
                json!({"folders":roots,"files":[],"path":"","parent":""})
            } else {
                let dir = jobs::checked(&app.scope, key, path)?;
                let mut folders = vec![];
                let mut files = vec![];
                for e in dir.read_dir()? {
                    let e = e?;
                    let name = e.file_name().to_string_lossy().into_owned();
                    if !jobs::host_paths() && name.starts_with('.') {
                        continue;
                    }
                    let ty = e.file_type()?;
                    if ty.is_dir() || (jobs::host_paths() && ty.is_symlink() && e.path().is_dir()) {
                        folders.push(e.path());
                    } else if key == "report" && ty.is_file() {
                        files.push(name);
                    }
                }
                folders.sort();
                files.sort();
                let parent = if roots.contains(&dir) {
                    ""
                } else {
                    dir.parent().and_then(|p| p.to_str()).unwrap_or("")
                };
                json!({"folders":folders,"files":files,"path":dir,"parent":parent})
            }
        }
        ("GET", "/api/autostart") => boot("status").unwrap_or_else(|_| json!({"available":false})),
        ("PUT", "/api/autostart") => {
            let enabled = body["enabled"].as_bool().context("Falta enabled")?;
            let result = boot(if enabled { "enable" } else { "disable" })?;
            ensure!(
                result["available"] == true && result["enabled"] == enabled,
                "systemd no ha confirmat el canvi"
            );
            result
        }
        ("GET", "/api/status") => q.lock().unwrap().status.clone(),
        ("GET", "/api/config") => {
            let mut public = cfg;
            for id in ["radarr", "sonarr", "qbittorrent"] {
                public[id]["credential_configured"] =
                    json!(crate::adapters::configured(&public, id));
            }
            public["external_credentials"] = json!(crate::secrets::managed());
            public
        }
        ("PUT", "/api/config") => {
            let _l = app.guard.lock().unwrap();
            let mut state = q.lock().unwrap();
            ensure!(
                !state.active(),
                "Espera que acabi el lot o l’aturada abans de desar"
            );
            for id in ["radarr", "sonarr", "qbittorrent"] {
                for field in ["url", "host"] {
                    ensure!(
                        !body[id][field]
                            .as_str()
                            .unwrap_or("")
                            .contains(['@', '?', '#']),
                        "URL no admesa"
                    );
                }
            }
            let mut c = config::load()?;
            config::update(&mut c, &body)?;
            if let Some(paths) = body["paths"].as_object() {
                for (key, v) in paths {
                    if let Some(path) = v.as_str().filter(|x| !x.is_empty()) {
                        let dir = jobs::checked(&app.scope, key, path)?;
                        ensure!(
                            dir.parent().is_some(),
                            "Tria una carpeta, no l’arrel del sistema"
                        );
                        if jobs::host_paths() {
                            c["paths"][key] = json!(dir);
                        }
                    }
                }
            }
            config::limits(&c)?;
            crate::adapters::save(&c, &body)?;
            config::write(&config::file()?, &serde_json::to_vec_pretty(&c)?, true)?;
            state.plan = V::Null;
            state.catalog = json!({});
            json!({"status":"ok"})
        }
        ("POST", "/api/plan" | "/api/scan") => {
            let _l = app.guard.lock().unwrap();
            ensure!(!q.lock().unwrap().active());
            let (plan, catalog) =
                jobs::plan(&config::load()?, &body["pipeline_selection"], &app.scope)?;
            let mut s = q.lock().unwrap();
            if url.ends_with("scan") {
                let files=catalog.as_object().unwrap().values().map(|j|json!({"name":j["name"],"id":j["id"],"path":j["path"],"category":j["category"],"status":"pending"})).collect::<Vec<_>>();
                json!({"files":files,"count":files.len()})
            } else {
                s.plan = plan.clone();
                s.catalog = catalog;
                plan
            }
        }
        ("POST", "/api/pipeline/start") => {
            let _l = app.guard.lock().unwrap();
            jobs::start(q, config::load()?, app.scope, body)?
        }
        ("POST", "/api/pipeline/reorder") => {
            let mut s = q.lock().unwrap();
            let order: Vec<String> = serde_json::from_value(body["ordered_ids"].clone())?;
            let mut a = order.clone();
            let mut b = s.ordered.clone();
            a.sort();
            b.sort();
            ensure!(s.active() && a == b);
            s.ordered = order;
            s.status.clone()
        }
        ("POST", path) if path.starts_with("/api/pipeline/") => {
            let mut s = q.lock().unwrap();
            s.control(&path[14..])?;
            if let Some(id) = s.status["diagnostic_id"].as_str() {
                let _scope = crate::diagnostics::begin(&cfg, id, V::Null);
                crate::diagnostics::log(2, "queue.control", json!(&path[14..]));
            }
            s.status.clone()
        }
        ("GET", "/api/scan") => {
            let s = q.lock().unwrap();
            json!({"files":s.status["files"],"count":s.status["files_count"]})
        }
        ("GET", "/api/dialogue" | "/api/audition") => {
            let id = query.get("key").context("Falta identificador")?;
            let j = q.lock().unwrap().catalog[id].clone();
            let p = jobs::path(&j)?;
            let start = query
                .get("start")
                .map(|v| v.parse::<f64>())
                .transpose()?
                .unwrap_or(0.);
            if url.ends_with("audition") {
                let n = query.get("track").context("Pista")?.parse::<usize>()?;
                return Ok((
                    [("content-type", "audio/wav")],
                    if j["disc"].is_object() {
                        crate::disc::audition(&p, &j["disc"], n, start)?
                    } else {
                        audio::audition(&p, n, start)?
                    },
                )
                    .into_response());
            }
            audio::dialogue(&p, start)?
        }
        ("GET", "/api/report/history") => {
            json!({"reports":reports::history(&dir,query.get("limit").and_then(|v|v.parse().ok()).unwrap_or(20))?})
        }
        ("GET", path) if path.starts_with("/api/diagnostics/") => {
            let id = path.trim_start_matches("/api/diagnostics/");
            let Ok(report) = reports::get(&dir, id) else {
                return Ok(StatusCode::NOT_FOUND.into_response());
            };
            let Ok(bytes) =
                crate::diagnostics::download(report["diagnostic_id"].as_str().unwrap_or(""))
            else {
                return Ok(StatusCode::NOT_FOUND.into_response());
            };
            return Ok((
                [
                    ("content-type", "application/x-ndjson".to_string()),
                    (
                        "content-disposition",
                        format!("attachment; filename=alchemy-{id}.jsonl"),
                    ),
                ],
                bytes,
            )
                .into_response());
        }
        ("GET", path) if path.starts_with("/api/report/") => {
            let mut id = path.trim_start_matches("/api/report/").to_string();
            if id == "latest" {
                let h = reports::history(&dir, 1)?;
                let Some(it) = h.first() else {
                    return Ok(StatusCode::NOT_FOUND.into_response());
                };
                id = it["id"].as_str().unwrap().to_string();
            }
            match reports::get(&dir, &id) {
                Ok(mut v) => {
                    v["diagnostic_available"] = json!(crate::diagnostics::available(
                        v["diagnostic_id"].as_str().unwrap_or("")
                    ));
                    v
                }
                Err(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
            }
        }
        ("POST", "/api/qbittorrent/test" | "/api/arr/test") => {
            let id = if url.contains("qbittorrent") {
                "qbittorrent"
            } else {
                body["service"].as_str().context("Servei absent")?
            };
            crate::adapters::test(&cfg, id, &body).unwrap_or_else(
                |e| json!({"service":id,"success":false,"error":e.to_string(),"url":""}),
            )
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    Ok(Json(result).into_response())
}
fn metadata_write(loopback_peer: bool, host: &str, lan_write: bool) -> bool {
    let Ok(authority) = host.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    let name = authority.host();
    (loopback_peer && name == "127.0.0.1")
        || (lan_write
            && name
                .parse::<std::net::Ipv4Addr>()
                .is_ok_and(|ip| !ip.is_unspecified() && !ip.is_broadcast() && !ip.is_multicast()))
}

#[test]
fn metadata_write_scope() {
    assert!(metadata_write(true, "127.0.0.1:1313", false));
    assert!(!metadata_write(false, "127.0.0.1:1313", false));
    assert!(!metadata_write(false, "192.168.10.2:1313", false));
    assert!(metadata_write(false, "192.168.10.2:1313", true));
    assert!(!metadata_write(false, "device.example:1313", true));
    assert!(!metadata_write(false, "0.0.0.0:1313", true));
}

async fn route(
    State(app): State<App>,
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<std::net::SocketAddr>,
    headers: axum::http::HeaderMap,
    method: axum::http::Method,
    uri: axum::http::Uri,
    Query(query): Query<HashMap<String, String>>,
    bytes: Bytes,
) -> Response {
    let Ok(body) = serde_json::from_slice(if bytes.is_empty() { b"{}" } else { &bytes }) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let lan_write = lan()
        && std::env::var_os("ALCHEMY_METADATA_LAN_WRITE").as_deref()
            == Some(std::ffi::OsStr::new("1"));
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let can_write = metadata_write(peer.ip().is_loopback(), host, lan_write);
    if uri.path() == "/api/metadata/capabilities" && method == axum::http::Method::GET {
        return Json(json!({"apply":can_write,"lan_write":lan_write})).into_response();
    }
    if uri.path() == "/api/metadata/apply" && !can_write {
        return StatusCode::FORBIDDEN.into_response();
    }
    match tokio::task::spawn_blocking(move || api(app, method.as_str(), uri.path(), query, body))
        .await
    {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => (StatusCode::CONFLICT, Json(json!({"detail":e.to_string()}))).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
#[tokio::main]
pub async fn serve(scope: PathBuf, client: PathBuf, port: u16) -> Result<()> {
    let scope = scope.canonicalize()?;
    ensure!(
        scope.parent().is_some() && scope.join(".alchemy-test").is_file(),
        "Cal una carpeta descartable amb el marcador .alchemy-test"
    );
    let index = client.join("index.html");
    ensure!(index.is_file());
    let dir = config::base("STATE")?;
    config::mkdir(&dir)?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("service.lock"))?;
    fs2::FileExt::try_lock_exclusive(&lock)?;
    let state = App {
        scope,
        q: Arc::new(Mutex::new(Queue::open(dir.join("status.json"))?)),
        guard: Arc::new(Mutex::new(())),
    };
    let _cleanup = std::thread::spawn(|| {
        loop {
            if let Ok(cfg) = config::load() {
                crate::diagnostics::cleanup(&cfg);
            }
            std::thread::sleep(std::time::Duration::from_secs(86400));
        }
    });
    let bind = if lan() { "0.0.0.0" } else { "127.0.0.1" };
    let listener = tokio::net::TcpListener::bind((bind, port)).await?;
    let router = Router::new()
        .route("/api/{*path}", axum::routing::any(route))
        .fallback_service(
            tower_http::services::ServeDir::new(client)
                .fallback(tower_http::services::ServeFile::new(index)),
        )
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(middleware::from_fn_with_state(
            listener.local_addr()?.port(),
            origin,
        ))
        .with_state(state);
    println!("http://{}", listener.local_addr()?);
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}
