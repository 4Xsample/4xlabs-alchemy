use crate::config;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value as V, json};
use std::{
    fs,
    io::{BufRead, BufReader},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
pub type Shared = Arc<Mutex<Queue>>;
pub struct Queue {
    pub status: V,
    pub plan: V,
    pub catalog: V,
    pub ordered: Vec<String>,
    file: PathBuf,
    pid: Option<i32>,
}
impl Queue {
    pub fn open(file: PathBuf) -> Result<Self> {
        let mut status = json!({"pipeline":"idle","phase":null,"files":[],"files_count":0,"current_file":"","current_progress":0,"current_eta":"","last_error":"","started_at":null,"finished_at":null,"selection":config::defaults()["pipeline_selection"],"results":{"ok":0,"fail":0}});
        if file.try_exists()? {
            status = serde_json::from_slice(&fs::read(&file)?)?;
            if matches!(
                status["pipeline"].as_str(),
                Some("running" | "paused" | "stopping")
            ) {
                status["pipeline"] = json!("stopped");
                status["last_error"] = json!("Interrupció: revisa el pla abans de reprendre.");
            }
        }
        Ok(Self {
            status,
            plan: V::Null,
            catalog: json!({}),
            ordered: vec![],
            file,
            pid: None,
        })
    }
    pub fn active(&self) -> bool {
        matches!(
            self.status["pipeline"].as_str(),
            Some("running" | "paused" | "stopping")
        )
    }
    pub fn save(&self) -> Result<()> {
        config::write(&self.file, &serde_json::to_vec(&self.status)?, true)
    }
    pub fn control(&mut self, action: &str) -> Result<()> {
        let (next, sig) = match (self.status["pipeline"].as_str(), action) {
            (Some("running"), "pause") => ("paused", libc::SIGSTOP),
            (Some("paused"), "resume") => ("running", libc::SIGCONT),
            (Some("running" | "paused"), "stop") => ("stopping", libc::SIGKILL),
            _ => bail!("Transició invàlida"),
        };
        if let Some(pid) = self.pid {
            ensure!(
                pid > 1 && unsafe { libc::kill(-pid, sig) } == 0,
                "No s’ha pogut controlar el procés"
            );
        }
        self.status["pipeline"] = json!(next);
        self.save()
    }
}
pub fn checkpoint(q: &Shared) -> Result<()> {
    loop {
        match q.lock().unwrap().status["pipeline"].as_str() {
            Some("running") => return Ok(()),
            Some("paused") => (),
            _ => bail!("Aturat"),
        };
        std::thread::sleep(Duration::from_millis(50));
    }
}
pub fn progress(state: &mut Queue, percent: f64) {
    state.status["current_progress"] = json!(percent);
    if let Some(row) = state.status["files"]
        .as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|f| f["status"] == "running"))
    {
        row["progress"] = json!(percent);
    }
}
pub fn execute(q: &Shared, cmd: &mut Command, seconds: f64) -> Result<()> {
    checkpoint(q)?;
    let mut child = {
        let mut state = q.lock().unwrap();
        ensure!(state.status["pipeline"] == "running");
        let child = cmd
            .process_group(0)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        state.pid = Some(child.id() as i32);
        child
    };
    let start = Instant::now();
    let out = child.stdout.take().context("Falta progrés")?;
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        if let Some(t) = line
            .strip_prefix("out_time_us=")
            .and_then(|v| v.parse::<f64>().ok())
        {
            let ratio = (t / 1e6 / seconds).clamp(0., 1.);
            let mut s = q.lock().unwrap();
            progress(&mut s, 100. * ratio);
            if ratio > 0. {
                let eta = (start.elapsed().as_secs_f64() * (1. - ratio) / ratio) as u64;
                s.status["current_eta"] = json!(format!("{}:{:02}", eta / 60, eta % 60));
            }
        }
    }
    let result = child.wait();
    q.lock().unwrap().pid = None;
    ensure!(result?.success(), "Conversió interrompuda o fallida");
    checkpoint(q)
}
#[test]
fn no_auto_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("queue.json");
    let mut s = Queue::open(p.clone())?;
    assert!(s.control("resume").is_err());
    s.status["pipeline"] = json!("running");
    s.control("pause")?;
    assert_eq!(Queue::open(p)?.status["pipeline"], "stopped");
    s.control("resume")?;
    s.control("stop")?;
    assert!(s.control("pause").is_err());
    Ok(())
}
