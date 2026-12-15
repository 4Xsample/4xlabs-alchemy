use crate::config::{CATS, write};
use anyhow::{Result, ensure};
use serde_json::{Value as V, json};
use std::{fs, path::Path};
fn summarize(rows: &[&V]) -> V {
    let ok = rows.iter().filter(|v| v["success"] == true).count();
    let total = rows.len();
    let sum = |k: &str| {
        rows.iter()
            .filter(|r| r["success"] == true)
            .map(|r| r[k].as_u64().unwrap_or(0) as i64)
            .sum::<i64>()
    };
    let a = rows
        .iter()
        .filter_map(|r| r["original_size"].as_i64())
        .sum::<i64>();
    let b = sum("output_size");
    // Failed jobs and unknown source sizes are not savings.
    let comparable = rows.iter().filter(|r| {
        r["success"] == true && r["original_size"].is_u64() && r["output_size"].is_u64()
    });
    let (source, output) = comparable.fold((0i64, 0i64), |(a, b), r| {
        (
            a + r["original_size"].as_i64().unwrap_or(0),
            b + r["output_size"].as_i64().unwrap_or(0),
        )
    });
    let saved = (source - output).max(0);
    let duration = rows
        .iter()
        .filter_map(|r| r["duration_seconds"].as_f64())
        .sum::<f64>();
    json!({"total_results":total,"successes":ok,"failures":total-ok,"success_rate":100.*ok as f64/total.max(1)as f64,"total_original_size":a,"total_output_size":b,"original_size":source,"output_size":output,"size_delta":output-source,"duration_seconds":duration,"total_duration":duration,"space_saved":saved,"compression_ratio":100.*saved as f64/source.max(1)as f64})
}
pub fn save(dir: &Path, s: &V, rows: &[V]) -> Result<String> {
    let now = chrono::Utc::now();
    let id = now.format("%Y%m%d%H%M%S%f").to_string();
    let summary = summarize(&rows.iter().collect::<Vec<_>>());
    let mut cats = json!({});
    let mut media = json!({});
    for cat in CATS {
        cats[cat] = summarize(
            &rows
                .iter()
                .filter(|r| r["category"] == cat)
                .collect::<Vec<_>>(),
        );
    }
    for r in rows {
        let t = r["media_type"].as_str().unwrap_or("other");
        media[t] = json!(media[t].as_u64().unwrap_or(0) + 1);
    }
    let value = json!({"report_id":id,"diagnostic_id":s["diagnostic_id"],"timestamp":now.to_rfc3339(),"runtime":{"pipeline_state":s["pipeline"],"started_at":s["started_at"],"finished_at":s["finished_at"],"last_error":s["last_error"],"selection":s["selection"]},"summary":summary,"by_category":cats,"media_types":media,"results":rows,"transform_done":s["transform_done"],"transform_total":s["transform_total"],"extract_done":s["extract_done"],"extract_total":s["extract_total"],"load_done":s["load_done"],"load_total":s["load_total"],"qbittorrent":s["qbittorrent"]});
    let mut md = format!(
        "# Alchemy · {now}\n\n{} èxits, {} errors\n",
        summary["successes"], summary["failures"]
    );
    for r in rows {
        md.push_str(&format!("\n- {}: {}\n", r["name"], r["success"]));
    }
    write(&dir.join(format!("{id}.md")), md.as_bytes(), false)?;
    write(
        &dir.join(format!("{id}.json")),
        &serde_json::to_vec_pretty(&value)?,
        false,
    )?;
    Ok(id)
}
pub fn get(dir: &Path, id: &str) -> Result<V> {
    ensure!(!id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()));
    let f = dir.join(format!("{id}.json"));
    ensure!(!f.is_symlink());
    Ok(serde_json::from_slice(&fs::read(f)?)?)
}
pub fn history(dir: &Path, limit: usize) -> Result<Vec<V>> {
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    let mut ids = vec![];
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.extension().is_some_and(|e| e == "json") {
            ids.push(p.file_stem().unwrap().to_string_lossy().to_string())
        }
    }
    ids.sort();
    let mut out = vec![];
    for id in ids.into_iter().rev().take(limit.min(100)) {
        let r = get(dir, &id)?;
        let mut item = r["summary"].clone();
        item["id"] = json!(id);
        item["pipeline_state"] = r["runtime"]["pipeline_state"].clone();
        item["json_path"] = json!(format!("{id}.json"));
        for k in [
            "timestamp",
            "extract_done",
            "extract_total",
            "load_done",
            "load_total",
        ] {
            item[k] = r[k].clone();
        }
        out.push(item);
    }
    Ok(out)
}
#[test]
fn comparable_sizes() {
    let ok = json!({"success":true,"original_size":100,"output_size":60});
    let failed = json!({"success":false,"original_size":200});
    let disc = json!({"success":true,"output_size":300});
    let summary = summarize(&[&ok, &failed, &disc]);
    assert_eq!(summary["total_original_size"], 300);
    assert_eq!(summary["total_output_size"], 360);
    assert_eq!(summary["original_size"], 100);
    assert_eq!(summary["output_size"], 60);
    assert_eq!(summary["space_saved"], 40);
    assert_eq!(summary["compression_ratio"], 40.0);
    assert_eq!(
        summarize(&[&json!({"success":true,"original_size":3,"output_size":8})])["space_saved"],
        0
    );
}
#[test]
fn persisted() -> Result<()> {
    let d = tempfile::tempdir()?;
    let id = save(
        d.path(),
        &json!({"pipeline":"completed"}),
        &[json!({"success":true,"category":"radarr","original_size":8,"output_size":3})],
    )?;
    assert_eq!(history(d.path(), 20)?[0]["space_saved"], 5);
    assert!(get(d.path(), "../bad").is_err());
    assert!(d.path().join(format!("{id}.md")).is_file());
    Ok(())
}
