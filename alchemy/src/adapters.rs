//! Network access is optional and is pinned independently of browser configuration.
use crate::{config, providers, secrets};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    Url,
    blocking::{Client, RequestBuilder, Response},
    redirect::Policy,
};
use serde_json::{Value as V, json};
use std::{io::Read, time::Duration};
fn request(r: RequestBuilder) -> Result<Response> {
    let start = std::time::Instant::now();
    let res = r.send().map_err(|_| {
        crate::diagnostics::log(1, "integration.network_error", V::Null);
        anyhow::anyhow!("Error de xarxa")
    })?;
    crate::diagnostics::log(
        if res.status().is_success() { 4 } else { 1 },
        "integration.response",
        json!({"status":res.status().as_u16(),"seconds":start.elapsed().as_secs_f64()}),
    );
    match res.status().as_u16() {
        200..=299 => Ok(res),
        401 | 403 => bail!("Accés denegat"),
        _ => bail!("Resposta HTTP no vàlida"),
    }
}
fn data(r: RequestBuilder) -> Result<V> {
    let mut buf = Vec::new();
    request(r)?.take(4_194_305).read_to_end(&mut buf)?;
    ensure!(buf.len() <= 4_194_304);
    serde_json::from_slice(&buf).map_err(|_| anyhow::anyhow!("JSON no vàlid"))
}
// qBittorrent 5.3 scopes the session cookie to the internal WebUI port.
// A reverse proxy may expose a different port; never send it to another origin.
fn session_cookie(pair: &str) -> bool {
    let Some((name, value)) = pair.split_once('=') else {
        return false;
    };
    let scoped = name.strip_prefix("QBT_SID_").is_some_and(|port| {
        port.bytes().all(|c| c.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|n| n > 0)
    });
    (name == "SID" || scoped)
        && !value.is_empty()
        && value
            .bytes()
            .all(|c| c.is_ascii_graphic() && !matches!(c, b';' | b','))
}

#[test]
fn session_formats() {
    for value in ["SID=old", "QBT_SID_18080=new"] {
        assert!(session_cookie(value));
    }
    for value in [
        "SID=",
        "other=x",
        "QBT_SID_=x",
        "QBT_SID_65536=x",
        "QBT_SID_0=x",
        "SID=x; other=y",
    ] {
        assert!(!session_cookie(value));
    }
}
fn draft(id: &str, url: &str, body: &V) -> Result<Option<V>> {
    let api = body["api_key"].as_str().unwrap_or("").trim();
    let pass = body["password"].as_str().unwrap_or("");
    if api.is_empty() && pass.is_empty() {
        return Ok(None);
    }
    ensure!(!secrets::managed(), "Credencials gestionades externament");
    ensure!(
        pass.is_empty() || (id == "qbittorrent" && api.is_empty()),
        "Tria clau API o contrasenya, no totes dues"
    );
    let key = if api.is_empty() { pass } else { api };
    ensure!(!key.contains(['\n', '\r', '\0']), "Credencial no vàlida");
    let header = if id == "qbittorrent" && !api.is_empty() {
        body["api_key_header"].as_str().unwrap_or("Authorization")
    } else {
        ""
    };
    ensure!(
        header.is_empty()
            || header.eq_ignore_ascii_case("Authorization")
            || header.eq_ignore_ascii_case("X-API-Key"),
        "Capçalera admesa: Authorization o X-API-Key"
    );
    let record = json!({"url":url,"key":key,"header":header});
    ensure!(
        serde_json::to_vec(&record)?.len() <= 8192,
        "Credencial massa llarga"
    );
    Instance::from_record(url, &record)?;
    Ok(Some(record))
}
pub fn save(cfg: &V, body: &V) -> Result<()> {
    let mut pending = vec![];
    for id in ["radarr", "sonarr", "qbittorrent"] {
        let url = cfg[id]["url"].as_str().unwrap_or("");
        if let Some(record) = draft(id, url, &body[id])? {
            pending.push((id, serde_json::to_vec(&record)?));
        } else if let Some(old) = secrets::web(id)?
            && old["url"] != url
            && cfg[id]["enabled"] == true
        {
            bail!("{id}: torna a introduir la credencial per canviar la URL");
        }
    }
    for (id, data) in pending {
        secrets::save_web(id, &data)?;
    }
    Ok(())
}
pub fn configured(cfg: &V, id: &str) -> bool {
    Instance::pinned(cfg, id).is_ok()
}
struct Instance {
    token: bool,
    http: Client,
    origin: String,
    key: String,
}
impl Instance {
    fn new(url: &str, key: String) -> Result<Self> {
        let u = Url::parse(url).map_err(|_| anyhow::anyhow!("URL no vàlida"))?;
        ensure!(
            matches!(u.scheme(), "http" | "https")
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.fragment().is_none()
                && u.query().is_none()
        );
        Ok(Self {
            token: false,
            origin: url.trim_end_matches('/').to_owned(),
            key,
            http: Client::builder()
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(8))
                .redirect(Policy::none())
                .no_proxy()
                .build()?,
        })
    }
    fn from_record(url: &str, r: &V) -> Result<Self> {
        ensure!(url == r["url"], "URL diferent: introdueix una clau nova");
        let mut i = Self::new(
            url,
            r["key"].as_str().context("Falta la credencial")?.to_owned(),
        )?;
        let h = r["header"].as_str().unwrap_or("");
        if !h.is_empty() {
            let mut headers = reqwest::header::HeaderMap::new();
            let (name, value) = if h.eq_ignore_ascii_case("Authorization") {
                ("authorization", format!("Bearer {}", i.key))
            } else {
                ("x-api-key", i.key.clone())
            };
            let mut v =
                reqwest::header::HeaderValue::from_str(&value).context("Clau API no vàlida")?;
            v.set_sensitive(true);
            headers.insert(name, v);
            i.http = Client::builder()
                .default_headers(headers)
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(8))
                .redirect(Policy::none())
                .no_proxy()
                .build()?;
            i.token = true;
        }
        Ok(i)
    }
    fn pinned(cfg: &V, id: &str) -> Result<Self> {
        if let Some(record) = secrets::web(id)? {
            return Self::from_record(cfg[id]["url"].as_str().unwrap_or(""), &record);
        }

        let path = config::base("CONFIG")?.join("endpoints.json");
        let allowed: V = serde_json::from_slice(
            &std::fs::read(path).context("Falta la clau API o la contrasenya")?,
        )?;
        let url = cfg[id]["url"].as_str().context("Falta URL")?;
        ensure!(
            !url.is_empty() && allowed[id] == url,
            "URL no autoritzada localment"
        );
        Self::new(
            url,
            secrets::get(id).map_err(|_| anyhow::anyhow!("Credencial absent"))?,
        )
    }
    fn arr(&self, path: &str) -> RequestBuilder {
        self.http
            .get(format!("{}/api/v3/{path}", self.origin))
            .header("X-Api-Key", &self.key)
    }
    fn login(&self, user: &str) -> Result<String> {
        if self.token {
            return Ok(String::new());
        }
        let mut r = request(
            self.http
                .post(format!("{}/api/v2/auth/login", self.origin))
                .header("Referer", &self.origin)
                .form(&[("username", user), ("password", self.key.as_str())]),
        )?;
        let cookie = r
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|s| s.to_str().ok()?.split(';').next())
            .find(|s| session_cookie(s))
            .context("Sessió no concedida")?
            .to_owned();
        let mut reply = String::new();
        r.by_ref().take(128).read_to_string(&mut reply)?;
        ensure!(
            reply.is_empty() || reply.trim() == "Ok.",
            "Autenticació fallida"
        );
        Ok(cookie)
    }
    fn torrents(&self, sid: &str, cat: &str) -> Result<V> {
        data(
            self.http
                .get(format!("{}/api/v2/torrents/info", self.origin))
                .header("Cookie", sid)
                .query(&[("category", cat)]),
        )
    }
    fn parse(&self, spec: &V, title: &str) -> Result<(Option<String>, Option<String>)> {
        let item = spec["item"].as_str().context("Tipus de contingut")?;
        let include = if item == "movie" {
            "includeMovie"
        } else {
            "includeSeries"
        };
        for page in 1..=50 {
            let q = data(self.arr("queue").query(&[
                (include, "true"),
                (
                    if item == "series" {
                        "includeEpisode"
                    } else {
                        "includeMovie"
                    },
                    "true",
                ),
                ("page", &page.to_string()),
                ("pageSize", "100"),
            ]))?;
            let rows = q["records"].as_array().context("Cua no vàlida")?;
            for row in rows {
                if row["title"] == title {
                    let item_title = editorial_title(item, &row[item], &row["episode"]);
                    let code = language(&row[item]);
                    if item_title.is_some() || code.is_some() {
                        return Ok((code, item_title));
                    }
                }
            }
            if rows.len() < 100 || q["totalRecords"].as_u64().unwrap_or(0) <= page * 100 {
                break;
            }
        }
        let p = data(self.arr("parse").query(&[("title", title)]))?;
        // Preserve the established VO fallback but do not assign an editorial title from a fuzzy parse.
        Ok((language(&p[item]), None))
    }
}
fn editorial_title(item: &str, v: &V, e: &V) -> Option<String> {
    let title = v["title"].as_str()?.trim();
    let value = if item == "movie" {
        format!(
            "{title} ({})",
            v["year"].as_u64().filter(|y| (1888..=2200).contains(y))?
        )
    } else {
        let ep = e["title"].as_str()?.trim();
        if ep.is_empty() || title.is_empty() {
            return None;
        }
        format!(
            "{title} — S{:02}E{:02} — {ep}",
            e["seasonNumber"].as_u64()?,
            e["episodeNumber"].as_u64()?
        )
    };
    (!title.is_empty() && value.len() <= 400 && !value.chars().any(char::is_control))
        .then_some(value)
}
fn language(v: &V) -> Option<String> {
    let name = v["originalLanguage"]["name"].as_str()?.to_ascii_lowercase();
    let lang = match name.as_str() {
        "catalan" => "cat",
        "spanish" => "spa",
        "english" => "eng",
        "japanese" => "jpn",
        "korean" => "kor",
        "german" => "deu",
        "french" => "fra",
        "italian" => "ita",
        "chinese" => "zho",
        "portuguese" => "por",
        "russian" => "rus",
        "hindi" => "hin",
        _ => return None,
    };
    Some(lang.to_owned())
}
pub fn original(
    cfg: &V,
    cat: &str,
    title: &str,
    services: &mut V,
) -> (Option<String>, Option<String>) {
    let Ok(doc) = providers::manifest() else {
        return (None, None);
    };
    let Some((id, spec)) = providers::binding(&doc, cat) else {
        return (None, None);
    };
    if cfg[id]["enabled"] != true {
        return (None, None);
    }
    services[id]["enabled"] = json!(true);
    crate::diagnostics::log(4, "integration.original", json!({"service":id}));
    match Instance::pinned(cfg, id).and_then(|i| i.parse(spec, title)) {
        Ok(code) => {
            services[id]["online"] = json!(true);
            code
        }
        Err(_) => {
            services[id]["error"] = json!("Metadades externes no disponibles");
            (None, None)
        }
    }
}
pub fn test(cfg: &V, id: &str, body: &V) -> Result<V> {
    ensure!(matches!(id, "radarr" | "sonarr" | "qbittorrent"));
    let mut cfg = cfg.clone();
    config::update(&mut cfg[id], body)?;
    let url = cfg[id]["url"].as_str().unwrap_or("");
    ensure!(!url.is_empty(), "Falta la URL");
    let i = if let Some(r) = draft(id, url, body)? {
        Instance::from_record(url, &r)?
    } else {
        Instance::pinned(&cfg, id)?
    };
    if id == "qbittorrent" {
        let sid = i.login(cfg[id]["username"].as_str().unwrap_or(""))?;
        let cats = data(
            i.http
                .get(format!("{}/api/v2/torrents/categories", i.origin))
                .header("Cookie", sid),
        )?;
        let keys: Vec<_> = cats
            .as_object()
            .context("Categories no disponibles")?
            .keys()
            .collect();
        return Ok(
            json!({"success":true,"url":i.origin,"categories":keys,"categories_count":keys.len()}),
        );
    }
    let s = data(i.arr("system/status"))?;
    ensure!(s["version"].is_string(), "Resposta ARR sense versió");
    Ok(
        json!({"success":true,"service":id,"url":i.origin,"app_name":s["appName"],"version":s["version"]}),
    )
}
// Do not match by display name or recategorize entire packs after only one file.
fn media_member(path: &std::path::Path) -> bool {
    // Unknown files block the pack; artwork, text and subtitles do not.
    !matches!(
        path.extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_str(),
        "jpg"
            | "jpeg"
            | "png"
            | "webp"
            | "nfo"
            | "txt"
            | "srt"
            | "ass"
            | "sub"
            | "idx"
            | "vtt"
            | "sfv"
            | "md5"
            | "url"
    )
}
pub fn confirm(cfg: &V, j: &V, published: &std::path::Path) -> Result<bool> {
    use crate::storage::{root, stamp, target};
    use sha2::{Digest, Sha256};
    use std::path::Path;
    let doc = providers::manifest()?;
    let Some((id, _)) = providers::binding(&doc, "delivery") else {
        return Ok(false);
    };
    let q = &cfg[id];
    if q["enabled"] != true
        || q["modify_torrent_category"] != true
        || (j["direct"] != true && (j["load"] != true || j["import"] != true))
        || j["convert"] != true
        || j.get("disc").is_some()
    {
        return Ok(false);
    }
    let i = Instance::pinned(cfg, id)?;
    let sid = i.login(q["username"].as_str().context("Usuari")?)?;
    let cat = q["categories"][j["category"].as_str().context("Categoria")?]
        .as_str()
        .context("Categoria")?;
    let dest = q["processed_category"].as_str().context("Destí")?;
    ensure!(!cat.is_empty() && !dest.is_empty() && cat != dest);
    let categories = data(
        i.http
            .get(format!("{}/api/v2/torrents/categories", i.origin))
            .header("Cookie", &sid),
    )?;
    ensure!(
        categories.get(dest).is_some(),
        "Categoria inexistent: comprova majúscules i minúscules"
    );
    let c = j["category"].as_str().unwrap();
    let base = root(cfg, "torrent_base", c)?;
    let library = root(cfg, "plex_destination", c)?;
    let src = crate::jobs::path(j)?;
    let rel = src.strip_prefix(&base)?;
    let size = src.metadata()?.len();
    let list = i.torrents(&sid, cat)?;
    let mut found = Vec::new();
    for row in list.as_array().context("Torrents")? {
        if row["category"] != cat || row["progress"].as_f64() != Some(1.) {
            continue;
        }
        let content = Path::new(row["content_path"].as_str().unwrap_or_default());
        let Some(save) = row["save_path"].as_str() else {
            continue;
        };
        let Ok(prefix) = content.strip_prefix(save) else {
            continue;
        };
        if !rel.starts_with(prefix) {
            continue;
        }
        let hash = row["hash"].as_str().context("Hash")?;
        ensure!(matches!(hash.len(), 40 | 64) && hash.bytes().all(|b| b.is_ascii_hexdigit()));
        let files = data(
            i.http
                .get(format!("{}/api/v2/torrents/files", i.origin))
                .header("Cookie", &sid)
                .query(&[("hash", hash)]),
        )?;
        let members = files.as_array().context("Fitxers")?;
        if members
            .iter()
            .filter(|m| {
                m["name"].as_str() == rel.to_str()
                    && m["size"] == size
                    && m["progress"].as_f64() == Some(1.)
            })
            .count()
            == 1
        {
            found.push((hash, files));
        }
    }
    ensure!(
        found.len() == 1,
        "Torrent no identificat inequívocament per ruta i mida"
    );
    let (hash, files) = found.pop().unwrap();
    let proofs = config::base("STATE")?.join("verified-members").join(hash);
    let mut outputs = std::collections::HashSet::new();
    let mut total = 0;
    let mut delivered = Vec::new();
    for m in files.as_array().unwrap() {
        let name = Path::new(m["name"].as_str().context("Nom")?);
        if !media_member(name) {
            continue;
        }
        total += 1;
        let input = target(&base, name)?;
        let key = Sha256::digest(serde_json::to_vec(&json!([
            i.origin, base, library, name, m["size"]
        ]))?);
        let proof = proofs.join(format!("{key:x}.json"));
        if input == src {
            let local = if j["direct"] == true {
                None
            } else {
                Some(target(
                    &root(cfg, "tmp_staging", c)?.join(".processed"),
                    published.strip_prefix(&library)?,
                )?)
            };
            let record = json!([
                stamp(&src)?,
                published.strip_prefix(&library)?,
                stamp(published)?,
                local,
                local.as_deref().map(stamp).transpose()?
            ]);
            config::write(&proof, &serde_json::to_vec(&record)?, true)?;
        }
        if !proof.try_exists()?
            || !input.is_file()
            || m["progress"].as_f64() != Some(1.)
            || m["size"] != input.metadata()?.len()
        {
            continue;
        }
        let record: V = serde_json::from_slice(&std::fs::read(proof)?)?;
        let out = target(&library, Path::new(record[1].as_str().context("Destí")?))?;
        if record[0] == stamp(&input)? && out.is_file() && record[2] == stamp(&out)? {
            if let Some(local) = record[3].as_str().map(Path::new)
                && stamp(local).ok().is_some_and(|v| record[4] == v)
            {
                delivered.push((local.to_owned(), out.clone()));
            }
            outputs.insert(out);
        }
    }
    ensure!(
        total > 0 && outputs.len() == total,
        "Lot pendent: {}/{} fitxers verificats",
        outputs.len(),
        total
    );
    crate::jobs::path(j)?;
    request(
        i.http
            .post(format!("{}/api/v2/torrents/setCategory", i.origin))
            .header("Cookie", &sid)
            .header("Referer", &i.origin)
            .form(&[("hashes", hash), ("category", dest)]),
    )?;
    let check = i.torrents(&sid, dest)?;
    ensure!(
        check.as_array().is_some_and(|rows| rows
            .iter()
            .any(|r| r["hash"] == hash && r["category"] == dest)),
        "Canvi no confirmat"
    );
    for (local, out) in delivered {
        crate::delivery::completed(cfg, &local, &out)?;
    }
    Ok(true)
}
#[test]
fn no_guess() {
    assert_eq!(
        language(&json!({"originalLanguage":{"name":"Korean"}})).as_deref(),
        Some("kor")
    );
    assert_eq!(language(&V::Null), None);
    assert!(Instance::new("file:///data", String::new()).is_err());
}
