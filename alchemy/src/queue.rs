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
    pids: Vec<i32>,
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
            pids: vec![],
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
        for &pid in &self.pids {
            ensure!(
                pid > 1
                    && (unsafe { libc::kill(-pid, sig) } == 0
                        || std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)),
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
// Each stage selects its row on the receiving worker before reporting progress.
thread_local! {static ROW:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
pub fn select(index: usize) {
    ROW.set(index);
}
pub fn progress(state: &mut Queue, percent: f64) {
    let status = &mut state.status;
    status["current_progress"] = json!(percent);
    if status["files"].get(ROW.get()).is_none() {
        return;
    }
    let index = ROW.get();
    status["current_file"] = status["files"][index]["name"].clone();
    for (field, key) in [
        ("phase", "phase"),
        ("eta", "current_eta"),
        ("transfer", "transfer"),
        ("progress", "current_progress"),
    ] {
        status["files"][index][field] = status[key].clone();
    }
}
pub fn restore(state: &mut Queue) {
    let s = &mut state.status;
    if let Some(row) = s["files"].get(ROW.get()).cloned() {
        s["phase"] = row["phase"].clone();
        s["current_eta"] = row["eta"].clone();
        s["transfer"] = row["transfer"].clone();
    }
}
pub fn execute(q: &Shared, cmd: &mut Command, seconds: f64) -> Result<()> {
    crate::diagnostics::command(cmd);
    let mut child = loop {
        checkpoint(q)?;
        let mut state = q.lock().unwrap();
        if state.status["pipeline"] != "running" {
            continue;
        }
        let child = cmd
            .process_group(0)
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        state.pids.push(child.id() as i32);
        break child;
    };
    let start = Instant::now();
    let pipe = child.stderr.take().context("Falta stderr")?;
    let errors = std::thread::spawn(move || crate::diagnostics::tail(pipe));
    let out = child.stdout.take().context("Falta progrés")?;
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        if let Some(t) = line
            .strip_prefix("out_time_us=")
            .and_then(|v| v.parse::<f64>().ok())
        {
            let ratio = (t / 1e6 / seconds).clamp(0., 1.);
            let mut s = q.lock().unwrap();
            restore(&mut s);
            if ratio > 0. {
                let eta = (start.elapsed().as_secs_f64() * (1. - ratio) / ratio) as u64;
                s.status["current_eta"] = json!(format!("{}:{:02}", eta / 60, eta % 60));
            }
            progress(&mut s, 100. * ratio);
        }
    }
    let result = child.wait();
    q.lock()
        .unwrap()
        .pids
        .retain(|pid| *pid != child.id() as i32);
    let result = result?;
    crate::diagnostics::output(
        result.success(),
        &result.to_string(),
        &errors.join().unwrap_or_default(),
    );
    ensure!(result.success(), "Conversió interrompuda o fallida");
    checkpoint(q)
}
#[test]
fn stop_multiple_groups() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut queue = Queue::open(dir.path().join("queue"))?;
    queue.status["pipeline"] = json!("running");
    let q = Arc::new(Mutex::new(queue));
    std::thread::scope(|s| -> Result<()> {
        let children: Vec<_> = (0..3)
            .map(|_| s.spawn(|| execute(&q, Command::new("sleep").arg("10"), 10.)))
            .collect();
        let start = Instant::now();
        while q.lock().unwrap().pids.len() < 3 && start.elapsed().as_secs() < 3 {
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut queue = q.lock().unwrap();
        let count = queue.pids.len();
        queue.control("pause")?;
        queue.control("stop")?;
        drop(queue);
        for child in children {
            assert!(child.join().unwrap().is_err());
        }
        assert_eq!(count, 3);
        assert!(q.lock().unwrap().pids.is_empty());
        Ok(())
    })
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
