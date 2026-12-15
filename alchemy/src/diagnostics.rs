//! Private JSONL flight recorder. Never serialize a request, a whole config or environment.
use crate::config;
use anyhow::{Result, ensure};
use serde_json::{Value as V, json};
use std::{
    cell::RefCell,
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{Duration, Instant},
};
const LEVELS: [&str; 5] = ["ERROR", "WARN", "INFO", "DEBUG", "TRACE"];
const CAP: u64 = 4 * 1024 * 1024;
const PARTS: usize = 4;
static LOCK: Mutex<()> = Mutex::new(());
struct Context {
    dir: PathBuf,
    id: String,
    file: V,
    level: usize,
    phase: Option<(&'static str, Instant)>,
}
thread_local! {static LOG:RefCell<Option<Context>>=const{RefCell::new(None)};}
pub struct Scope;
impl Drop for Scope {
    fn drop(&mut self) {
        finish();
        LOG.set(None);
    }
}
pub fn validate(c: &V) -> Result<()> {
    ensure!(
        LEVELS.contains(&c["level"].as_str().unwrap_or("")),
        "Nivell de diagnòstic desconegut"
    );
    ensure!(
        (1..=90).contains(&c["days"].as_u64().unwrap_or(0)),
        "Conservació: entre 1 i 90 dies"
    );
    Ok(())
}
fn dir() -> Result<PathBuf> {
    Ok(config::base("STATE")?.join("diagnostics"))
}
fn valid(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|x| x.is_ascii_digit())
}
fn part(d: &Path, id: &str, n: usize) -> PathBuf {
    d.join(format!("{id}.{n}.jsonl"))
}
fn purge(d: &Path, days: u64) -> Result<()> {
    for e in fs::read_dir(d)? {
        let e = e?;
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some((id, _)) = name.split_once('.') else {
            continue;
        };
        if valid(id)
            && (0..PARTS).any(|n| part(d, id, n) == e.path())
            && e.file_type()?.is_file()
            && e.metadata()?.modified()?.elapsed().unwrap_or_default()
                > Duration::from_secs(days * 86400)
        {
            fs::remove_file(e.path())?;
        }
    }
    Ok(())
}
pub fn cleanup(cfg: &V) {
    if let Ok(d) = dir()
        && d.is_dir()
    {
        let _lock = LOCK.lock().unwrap();
        if purge(&d, cfg["diagnostics"]["days"].as_u64().unwrap_or(14)).is_err() {
            eprintln!("Alchemy: no s’ha pogut completar la rotació dels diagnòstics");
        }
    }
}
pub fn begin(cfg: &V, id: &str, file: V) -> Scope {
    if valid(id)
        && let Ok(d) = dir()
        && config::mkdir(&d).is_ok()
    {
        LOG.set(Some(Context {
            dir: d,
            id: id.into(),
            file,
            level: LEVELS
                .iter()
                .position(|l| cfg["diagnostics"]["level"] == *l)
                .unwrap_or(3),
            phase: None,
        }));
    } else {
        eprintln!("Alchemy: diagnòstic no disponible");
    }
    Scope
}
pub fn file(id: V) {
    LOG.with_borrow_mut(|l| {
        if let Some(c) = l {
            c.file = id;
        }
    });
}
pub fn trace() -> bool {
    LOG.with_borrow(|l| l.as_ref().is_some_and(|c| c.level == 4))
}
fn append(c: &Context, bytes: &[u8]) -> Result<()> {
    let _lock = LOCK.lock().unwrap();
    let path = |n| part(&c.dir, &c.id, n);
    if fs::metadata(path(0)).is_ok_and(|m| m.len() + bytes.len() as u64 > CAP) {
        for n in (1..PARTS).rev() {
            if path(n - 1).exists() {
                fs::rename(path(n - 1), path(n))?;
            }
        }
    }
    let mut f = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path(0))?;
    f.write_all(bytes)?;
    Ok(())
}
pub fn log(level: usize, event: &str, data: V) {
    LOG.with_borrow(|slot| {
        let Some(c)=slot else{return};
        if level>c.level{return;}
        let mut line=json!({"utc":chrono::Utc::now().to_rfc3339(),"batch":c.id,"file":c.file,"phase":c.phase.map(|p|p.0),"level":LEVELS[level],"event":event,"data":data});
        let mut bytes=line.to_string().into_bytes();
        if bytes.len()>128*1024{
            line["data"]=json!({"truncated":true,"bytes":bytes.len()});
            bytes=line.to_string().into_bytes();
        }
        bytes.push(b'\n');
        if append(c,&bytes).is_err(){eprintln!("Alchemy: error en escriure el diagnòstic");}
    });
}
pub fn finish() {
    let phase = LOG.with_borrow_mut(|l| l.as_mut().and_then(|c| c.phase.take()));
    if let Some((name, t)) = phase {
        log(
            2,
            "phase.end",
            json!({"name":name,"seconds":t.elapsed().as_secs_f64()}),
        );
    }
}
pub fn phase(name: &'static str) {
    finish();
    LOG.with_borrow_mut(|l| {
        if let Some(c) = l {
            c.phase = Some((name, Instant::now()));
        }
    });
    log(2, "phase.start", V::Null);
}
pub fn available(id: &str) -> bool {
    valid(id) && dir().is_ok_and(|d| part(&d, id, 0).is_file())
}
pub fn download(id: &str) -> Result<Vec<u8>> {
    ensure!(valid(id));
    let d = dir()?;
    let _lock = LOCK.lock().unwrap();
    let mut buf = vec![];
    for n in (0..PARTS).rev() {
        let p = part(&d, id, n);
        if p.is_file() && !p.is_symlink() {
            OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(p)?
                .take(CAP)
                .read_to_end(&mut buf)?;
        }
    }
    ensure!(!buf.is_empty());
    Ok(buf)
}
pub fn metadata(label: &str, v: &V) {
    let mut tracks = vec![];
    for src in v["streams"].as_array().into_iter().flatten() {
        let mut row = json!({});
        for field in [
            "index",
            "codec_type",
            "codec_name",
            "profile",
            "width",
            "height",
            "pix_fmt",
            "avg_frame_rate",
            "color_space",
            "color_transfer",
            "color_primaries",
            "color_range",
            "channels",
            "channel_layout",
            "sample_rate",
            "start_time",
            "duration",
            "bit_rate",
            "nb_frames",
        ] {
            if !src[field].is_null() {
                row[field] = src[field].clone();
            }
        }
        for k in ["language", "DURATION", "BPS"] {
            if !src["tags"][k].is_null() {
                row[k] = src["tags"][k].clone();
            }
        }
        tracks.push(row);
    }
    let f = &v["format"];
    log(
        3,
        label,
        json!({"bytes":f["size"],"bitrate":f["bit_rate"],"duration":f["duration"],"streams":tracks}),
    );
}
pub fn command(c: &Command) {
    if trace() {
        log(
            4,
            "command",
            json!({"program":c.get_program().to_string_lossy(),"argv":c.get_args().map(|a|a.to_string_lossy()).collect::<Vec<_>>()}),
        );
    }
}
// Drain continuously: a noisy encoder must never block the progress pipe.
pub fn tail(mut pipe: impl Read) -> Vec<u8> {
    let mut buf = [0; 8192];
    let mut bytes = Vec::new();
    while let Ok(n) = pipe.read(&mut buf) {
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        if bytes.len() > 32768 {
            bytes.drain(..bytes.len() - 32768);
        }
    }
    bytes
}
pub fn output(ok: bool, status: &str, bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<_> = text
        .lines()
        .map(|line| {
            let lower = line.to_ascii_lowercase();
            if [
                "authorization",
                "cookie",
                "token",
                "password",
                "api-key",
                "apikey",
                "api_key",
                "secret",
                "bearer ",
                "://",
            ]
            .iter()
            .any(|key| lower.contains(key))
            {
                "[redactat]"
            } else {
                line
            }
        })
        .collect();
    log(
        if ok { 4 } else { 0 },
        "process.exit",
        json!({"status":status,"stderr_tail":lines}),
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation_and_retention() -> Result<()> {
        let t = tempfile::tempdir()?;
        let d = t.path();
        let c = Context {
            dir: d.into(),
            id: "123".into(),
            file: json!(1),
            level: 3,
            phase: None,
        };
        for n in 0..6 {
            let path = part(d, "123", 0);
            fs::File::create(path)?.set_len(CAP)?;
            append(&c, &[n])?;
        }
        assert_eq!(fs::read_dir(d)?.count(), 4);
        assert_eq!(fs::read(part(d, "123", 0))?, [5]);
        let old = fs::File::open(part(d, "123", 1))?;
        old.set_modified(std::time::UNIX_EPOCH)?;
        fs::write(d.join("other"), "keep")?;
        purge(d, 1)?;
        assert!(!part(d, "123", 1).exists() && d.join("other").exists());
        assert!(!valid("../tmp"));
        Ok(())
    }
    #[test]
    fn actual_encoder_error() -> Result<()> {
        use crate::queue::{Queue, execute};
        let t = tempfile::tempdir()?;
        let mut queue = Queue::open(t.path().join("queue"))?;
        queue.status["pipeline"] = json!("running");
        let q = std::sync::Arc::new(Mutex::new(queue));
        LOG.set(Some(Context {
            dir: t.path().into(),
            id: "456".into(),
            file: json!("test"),
            level: 3,
            phase: None,
        }));
        let _scope = Scope;
        let mut cmd = crate::probe::tool("ffmpeg");
        cmd.args([
            "-v",
            "error",
            "-i",
            "absent-synthetic-input.mkv",
            "-f",
            "null",
            "-",
        ]);
        assert!(execute(&q, &mut cmd, 1.).is_err());
        output(
            false,
            "test",
            b"Authorization: Bearer private-sentinel\nCookie: SID=private-sentinel",
        );
        let log = fs::read_to_string(part(t.path(), "456", 0))?;
        assert!(
            log.contains("absent-synthetic-input")
                && log.contains("process.exit")
                && !log.contains("private-sentinel")
                && !log.contains("argv")
        );
        Ok(())
    }
    #[test]
    fn bounded() {
        assert_eq!(tail(&vec![1u8; 80000][..]).len(), 32768);
    }
}
