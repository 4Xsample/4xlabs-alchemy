//! Local NFO catalogue hints; catalogue data is never a command or permission.
use roxmltree::{Document, Node};
use serde_json::{Value as V, json};
use std::{fs, io::Read, path::Path};

fn text<'a>(node: Node<'a, '_>, tag: &str) -> Option<&'a str> {
    node.children()
        .find(|n| n.has_tag_name(tag))?
        .text()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn id(node: Node<'_, '_>, provider: &str, fallback: Option<&str>) -> Option<String> {
    let valid = |v: &str| {
        let digits = if provider == "imdb" {
            v.strip_prefix("tt").unwrap_or("")
        } else {
            v
        };
        !digits.is_empty() && digits.len() <= 16 && digits.bytes().all(|b| b.is_ascii_digit())
    };
    let field = format!("{provider}id");
    let xml = node
        .children()
        .find(|n| n.has_tag_name("uniqueid") && n.attribute("type") == Some(provider))
        .and_then(|n| n.text())
        .or_else(|| text(node, &field));
    xml.filter(|v| valid(v))
        .or_else(|| fallback.filter(|v| valid(v)))
        .map(str::to_owned)
}

fn url_id<'a>(tail: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    for line in tail.lines().map(str::trim) {
        for prefix in prefixes {
            if let Some(value) = line.strip_prefix(prefix) {
                return value.split(['/', '?', '#', '-']).next();
            }
        }
    }
    None
}

fn read_nfo(path: &Path) -> Option<String> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
        return None;
    }
    let mut buf = String::new();
    fs::File::open(path)
        .ok()?
        .take(2 * 1024 * 1024 + 1)
        .read_to_string(&mut buf)
        .ok()?;
    (buf.len() <= 2 * 1024 * 1024).then_some(buf)
}

fn parse<'a>(raw: &'a str, tag: &str) -> Option<(Document<'a>, &'a str)> {
    let raw = raw.trim_start_matches('\u{feff}').trim();
    let close = format!("</{tag}>");
    let (xml, tail) = if let Some(end) = raw.rfind(&close) {
        raw.split_at(end + close.len())
    } else {
        (raw, "")
    };
    let doc = Document::parse(xml).ok()?; // DTDs are disabled by default.
    doc.root_element().has_tag_name(tag).then_some((doc, tail))
}

fn safe_title(title: String) -> Option<String> {
    (!title.is_empty() && title.len() <= 400 && !title.chars().any(char::is_control))
        .then_some(title)
}

pub fn inspect(path: &Path) -> V {
    let sibling = path.with_extension("nfo");
    let Some(parent) = path.parent() else {
        return V::Null;
    };
    if let Some(raw) = read_nfo(&sibling) {
        if let Some((ep, _)) = parse(&raw, "episodedetails") {
            let ep = ep.root_element();
            let tv = read_nfo(&parent.join("tvshow.nfo")).or_else(|| {
                parent
                    .parent()
                    .and_then(|p| read_nfo(&p.join("tvshow.nfo")))
            });
            let tv = tv.as_deref().and_then(|raw| parse(raw, "tvshow"));
            let show_id = |p| {
                tv.as_ref().and_then(|(d, tail)| {
                    id(
                        d.root_element(),
                        p,
                        if p == "tvdb" {
                            url_id(tail, &["https://www.thetvdb.com/?tab=series&id="])
                        } else {
                            None
                        },
                    )
                })
            };
            let title = (|| {
                let tv = tv.as_ref()?.0.root_element();
                let (s, e) = (
                    text(ep, "season")?.parse::<u16>().ok()?,
                    text(ep, "episode")?.parse::<u16>().ok()?,
                );
                safe_title(format!(
                    "{} — S{s:02}E{e:02} — {}",
                    text(tv, "title")?,
                    text(ep, "title")?
                ))
            })();
            return json!({"source":"episode_nfo","proposed_title":title,"tmdb_series":show_id("tmdb"),"tvdb_series":show_id("tvdb"),"imdb_series":show_id("imdb"),"tvdb_episode":id(ep,"tvdb",None),"tmdb_episode":id(ep,"tmdb",None)});
        }
    }
    let movie = read_nfo(&sibling)
        .and_then(|raw| parse(&raw, "movie").map(|_| raw.clone()))
        .or_else(|| read_nfo(&parent.join("movie.nfo")));
    if let Some((doc, tail)) = movie.as_deref().and_then(|raw| parse(raw, "movie")) {
        let m = doc.root_element();
        let title = (|| {
            let year = text(m, "year")?
                .parse::<u16>()
                .ok()
                .filter(|y| (1888..=2200).contains(y))?;
            safe_title(format!("{} ({year})", text(m, "title")?))
        })();
        return json!({"source":"movie_nfo","proposed_title":title,
            "tmdb_movie":id(m,"tmdb",url_id(tail,&["https://www.themoviedb.org/movie/","https://themoviedb.org/movie/"])),
            "imdb_movie":id(m,"imdb",url_id(tail,&["https://www.imdb.com/title/","https://imdb.com/title/"]))});
    }
    V::Null
}

#[test]
fn parses_kodi_hybrid_and_episode_ids() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let movie = dir.path().join("Mostra.mkv");
    fs::write(
        dir.path().join("movie.nfo"),
        "<movie><title>Prova &amp; més</title><year>2025</year></movie>\nhttps://www.themoviedb.org/movie/123\nhttps://www.imdb.com/title/tt1234",
    )?;
    let row = inspect(&movie);
    assert_eq!(row["proposed_title"], "Prova & més (2025)");
    assert_eq!(row["tmdb_movie"], "123");
    assert_eq!(row["imdb_movie"], "tt1234");
    let season = dir.path().join("Season 01");
    fs::create_dir(&season)?;
    fs::write(
        dir.path().join("tvshow.nfo"),
        "<tvshow><title>Sèrie</title><uniqueid type=\"tvdb\">100</uniqueid></tvshow>\nhttps://www.thetvdb.com/?tab=series&amp;id=100",
    )?;
    fs::write(
        season.join("Mostra.nfo"),
        "<episodedetails><title>Comença</title><season>1</season><episode>3</episode><uniqueid type=\"tvdb\">200</uniqueid></episodedetails>",
    )?;
    let row = inspect(&season.join("Mostra.mkv"));
    assert_eq!(row["proposed_title"], "Sèrie — S01E03 — Comença");
    assert_eq!(row["tvdb_series"], "100");
    assert_eq!(row["tvdb_episode"], "200");
    Ok(())
}
