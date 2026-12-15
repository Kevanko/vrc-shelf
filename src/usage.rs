//! Optional deep scan. Follow scene GUIDs through nested prefab YAML.
use super::*;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
fn inspect(p: &Path, hash: bool) -> std::io::Result<(Vec<String>, String)> {
    let mut reader = BufReader::new(fs::File::open(p)?);
    let mut line = Vec::new();
    let mut refs = BTreeSet::new();
    let mut digest = Sha256::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if hash {
            digest.update(&line)
        }
        for tail in String::from_utf8_lossy(&line).split("guid: ").skip(1) {
            if let Some(g) = tail
                .get(0..32)
                .filter(|s| s.bytes().all(|c| c.is_ascii_hexdigit()))
            {
                refs.insert(g.to_owned());
            }
        }
    }
    Ok((
        refs.into_iter().collect(),
        if hash {
            format!("{:x}", digest.finalize())
        } else {
            String::new()
        },
    ))
}
pub fn analyze(app: &App, i: usize) -> Result<Value, String> {
    let data = app.data.read().unwrap();
    let project = data.info["projects"][i].clone();
    let mut files = vec![];
    for (k, v) in project["ids"].as_object().ok_or("Обновите индекс")? {
        let n = k.parse().map_err(|_| "Некорректный индекс")?;
        if let (Some(g), Some(p)) = (v.as_str(), data.item(n)[0].as_str()) {
            files.push((n, g.to_owned(), PathBuf::from(p)))
        }
    }
    let scenes: Vec<PathBuf> = project["scenes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(PathBuf::from))
        .collect();
    drop(data);
    let mut queue = vec![];
    let mut edges = BTreeMap::new();
    let mut hashes = BTreeMap::new();
    let mut errors = 0;
    for scene in scenes {
        if let Ok((r, _)) = inspect(&scene, false) {
            queue.extend(r)
        } else {
            errors += 1
        }
    }
    for (_, g, p) in &files {
        if let Ok((r, h)) = inspect(p, true) {
            edges.insert(g.clone(), r);
            hashes.insert(g.clone(), h);
        } else {
            errors += 1
        }
    }
    let referenced: BTreeSet<_> = edges.values().flatten().cloned().collect();
    let mut used = BTreeSet::new();
    while let Some(g) = queue.pop() {
        if used.insert(g.clone()) {
            if let Some(r) = edges.remove(&g) {
                queue.extend(r)
            }
        }
    }
    let reached: Vec<_> = files
        .iter()
        .filter(|(_, g, _)| used.contains(g))
        .map(|x| x.0)
        .collect();
    let unused: Vec<_> = files
        .iter()
        .filter(|(_, g, p)| {
            !used.contains(g)
                && !referenced.contains(g)
                && hashes.contains_key(g)
                && !p
                    .components()
                    .any(|c| c.as_os_str() == "Resources" || c.as_os_str() == "StreamingAssets")
        })
        .map(|x| x.0)
        .collect();
    Ok(json!({"used":reached,"unused":unused,"hashes":hashes,"errors":errors}))
}
