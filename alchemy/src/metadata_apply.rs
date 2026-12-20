//! Explicit per-file metadata updates with optimistic concurrency and retained originals.
use crate::{
    metadata,
    metadata_candidate::{Edit, prepare_many},
    probe::{probe, tracks},
    storage::stamp,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf> {
    let rel = Path::new(rel);
    ensure!(
        !rel.as_os_str().is_empty()
            && rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(n) if !n.to_string_lossy().starts_with('.'))),
        "Ruta relativa no vàlida"
    );
    let path = root.join(rel);
    ensure!(
        path.canonicalize()? == path && path.is_file() && metadata::media(&path),
        "Fitxer fora de l’arrel o no disponible"
    );
    Ok(path)
}

fn signature(path: &Path) -> Result<Vec<u8>> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut b = vec![0; 1024 * 1024];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(h.finalize().to_vec())
}

pub fn apply(
    root: &Path,
    file: &str,
    expected: &str,
    decisions: &[V],
    title: Option<&str>,
) -> Result<V> {
    ensure!(
        decisions.len() <= 255 && (!decisions.is_empty() || title.is_some()),
        "Falten decisions explícites"
    );
    let path = resolve(root, file)?;
    ensure!(
        stamp(&path)? == expected,
        "El fitxer ha canviat des de l’auditoria; torna’l a inspeccionar"
    );
    let _budget_lock = crate::staging_budget::lock()?;
    let src = fs::File::open(&path)?;
    let locks = crate::config::base("STATE")?.join("metadata-locks");
    crate::config::mkdir(&locks)?;
    let key = format!("{:x}", Sha256::digest(path.as_os_str().as_encoded_bytes()));
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(locks.join(key))?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .context("Ja hi ha una actualització d’aquest fitxer en curs")?;
    ensure!(
        stamp(&path)? == expected,
        "El fitxer ha canviat abans de bloquejar-lo"
    );
    let stat = src.metadata()?;
    ensure!(
        stat.nlink() == 1,
        "El fitxer té més d’un enllaç dur; no es substituirà"
    );
    let p = probe(&path)?;
    let raw: Vec<_> = tracks(&p, "audio").collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut edits = Vec::new();
    for d in decisions {
        let idx = d["stream_index"].as_u64().context("Falta índex de pista")?;
        ensure!(seen.insert(idx), "Hi ha una decisió duplicada");
        let (pos, s) = raw
            .iter()
            .enumerate()
            .find(|(_, s)| s["index"].as_u64() == Some(idx))
            .context("Pista no disponible")?;
        let old = s["tags"]["language"].as_str().unwrap_or("und");
        ensure!(
            d["observed_code"] == old,
            "El codi de la pista ja no coincideix"
        );
        let row = metadata::track(s, pos + 1, true);
        let (code, label) = match d["decision"].as_str() {
            Some("code") => (
                metadata::canonical_code(old).context("Codi no normalitzable")?,
                row["coded_label"]
                    .as_str()
                    .context("El codi no té una etiqueta normalitzada")?,
            ),
            Some("castellano") => ("spa", "Castellano"),
            Some("latino") => ("spa", "Latino"),
            Some("proposal") => (
                metadata::canonical_code(old).context("Codi no normalitzable")?,
                row["proposed_label"]
                    .as_str()
                    .context("No hi ha cap proposta aplicable")?,
            ),
            _ => anyhow::bail!("Només es poden aplicar decisions confirmades"),
        };
        let label = if row["commentary"] == true && !label.ends_with(" (commentary)") {
            format!("{label} (commentary)")
        } else {
            label.to_owned()
        };
        let mut names = ["name", "handler_name", "title"]
            .into_iter()
            .filter_map(|k| s["tags"][k].as_str())
            .peekable();
        if old != code || names.peek().is_none() || !names.all(|n| n == label) {
            edits.push(Edit {
                number: pos + 1,
                code: code.into(),
                label,
            });
        }
    }
    let title = title.filter(|t| p["format"]["tags"]["title"] != *t);
    if edits.is_empty() && title.is_none() {
        return Ok(json!({"file":file,"status":"unchanged"}));
    }
    let cfg = crate::config::load()?;
    let budget = crate::staging_budget::Budget::from_config(&cfg)?;
    let required = stat
        .len()
        .checked_add(crate::staging_budget::bound(stat.len())?)
        .context("Reserva temporal fora de rang")?;
    let _lease = budget.acquire(required, None)?;
    let parent = path.parent().context("Falta carpeta")?;
    let work = tempfile::Builder::new()
        .prefix(".alchemy-metadata-")
        .tempdir_in(parent)?;
    crate::staging_budget::track(work.path())?;
    let backup = work
        .path()
        .join(path.file_name().context("Falta nom de fitxer")?);
    let candidate = work
        .path()
        .join("candidate")
        .with_extension(path.extension().context("Falta extensió")?);
    // Distinct from the backup even if the original happens to be named candidate.
    let candidate = if candidate == backup {
        work.path()
            .join("candidate-new")
            .with_extension(path.extension().unwrap())
    } else {
        candidate
    };
    crate::storage::transfer(None, &path, &backup)?;
    fs::File::open(&backup)?.sync_all()?;
    ensure!(
        signature(&path)? == signature(&backup)? && stamp(&path)? == expected,
        "La còpia de seguretat no coincideix amb l’original"
    );
    prepare_many(&backup, &candidate, &edits, title, false)?;
    fs::set_permissions(&candidate, stat.permissions())?;
    fs::File::open(&candidate)?.set_times(fs::FileTimes::new().set_modified(stat.modified()?))?;
    fs::File::open(&candidate)?.sync_all()?;
    let candidate_hash = signature(&candidate)?;
    ensure!(
        stamp(&path)? == expected,
        "El fitxer ha canviat abans de substituir-lo"
    );
    let recovery = work.keep();
    let mut receipt = fs::File::create(recovery.join("restore.json"))?;
    writeln!(
        receipt,
        "{}",
        json!({"target":path,"original":backup,"candidate":candidate})
    )?;
    receipt.sync_all()?;
    crate::storage::sync(&recovery)?;
    fs::rename(&candidate, &path).with_context(|| {
        format!(
            "No s’ha pogut substituir; còpia original a {}",
            backup.display()
        )
    })?;
    if signature(&path).ok().as_ref() != Some(&candidate_hash) {
        // Preserve the receipt and backup even if the filesystem no longer permits writes.
        let restore = recovery.join("rollback");
        let restored = fs::copy(&backup, &restore)
            .and_then(|_| fs::File::open(&restore)?.sync_all())
            .and_then(|_| fs::rename(restore, &path))
            .is_ok();
        anyhow::bail!(
            "La lectura posterior no coincideix; restauració automàtica: {restored}; original a {}",
            backup.display()
        );
    }
    crate::storage::sync(parent)?;
    let cleanup = (|| -> std::io::Result<()> {
        fs::remove_file(&backup)?;
        fs::remove_file(recovery.join("restore.json"))?;
        fs::remove_dir(&recovery)
    })();
    let (backup, error) = match cleanup {
        Ok(()) => (None, None),
        Err(e) => (backup.exists().then_some(backup), Some(e.to_string())),
    };
    Ok(
        json!({"file":file,"status":"verified","backup":backup,"cleanup_error":error,"stamp":stamp(&path)?}),
    )
}

pub fn apply_plan(path: &Path) -> Result<()> {
    ensure!(path.metadata()?.len() <= 8 * 1024 * 1024, "Pla massa gran");
    let v: V = serde_json::from_slice(&fs::read(path)?)?;
    ensure!(v["schema"] == 1, "Versió de pla desconeguda");
    let root = Path::new(v["root"].as_str().context("Falta arrel")?).canonicalize()?;
    let decisions = v["decisions"].as_array().context("Falten decisions")?;
    #[derive(Default)]
    struct Group {
        decisions: Vec<V>,
        title: Option<String>,
    }
    let mut groups = std::collections::BTreeMap::<(&str, &str), Group>::new();
    for d in decisions {
        if d["decision"] == "uncertain" {
            continue;
        }
        groups
            .entry((
                d["file"].as_str().context("Falta fitxer")?,
                d["stamp"].as_str().context("Falta empremta")?,
            ))
            .or_default()
            .decisions
            .push(d.clone());
    }
    if let Some(titles) = v.get("titles") {
        for t in titles.as_array().context("Llista de títols invàlida")? {
            let group = groups
                .entry((
                    t["file"].as_str().context("Falta fitxer")?,
                    t["stamp"].as_str().context("Falta empremta")?,
                ))
                .or_default();
            ensure!(group.title.is_none(), "Títol duplicat");
            group.title = Some(t["title"].as_str().context("Falta títol")?.to_owned());
        }
    }
    let mut keys = std::collections::BTreeSet::new();
    ensure!(
        groups.keys().all(|(file, _)| keys.insert(file)),
        "El pla conté revisions incompatibles per al mateix fitxer"
    );
    let mut errors = 0;
    for ((file, expected), group) in groups {
        match apply(
            &root,
            file,
            expected,
            &group.decisions,
            group.title.as_deref(),
        ) {
            Ok(v) => println!("{v}"),
            Err(e) => {
                errors += 1;
                println!("{}", json!({"file":file,"error":e.to_string()}));
            }
        }
    }
    ensure!(errors == 0, "{errors} fitxers no aplicats");
    Ok(())
}
