//! Polling replay folder watcher, without extra dependencies. A replay is
//! rendered once its size and mtime stay unchanged for `stability_ms`.

use crate::model::ModelOptions;
use crate::replay::read_replay;
use crate::svg::{render_match_svg, RenderOptions};
use crate::util::{file_basename, file_stem, fixed, format_with_commas, resolve_path};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn find_replays(directory: &Path) -> Result<Vec<PathBuf>, String> {
    let mut results = Vec::new();
    let entries = fs::read_dir(directory).map_err(|err| err.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|err| err.to_string())?;
        if file_type.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("slp"))
                .unwrap_or(false)
        {
            results.push(path);
        } else if file_type.is_dir() {
            results.extend(find_replays(&path)?);
        }
    }
    results.sort();
    Ok(results)
}

fn sleep(ms: u64) {
    if ms > 0 {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

struct PendingEntry {
    fingerprint: String,
    since: Instant,
    rendered: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn watch_replays<F: FnMut(&str)>(
    dir: &str,
    out_dir: &Path,
    poll_ms: u64,
    stability_ms: u64,
    render_options: &RenderOptions,
    input_options: &ModelOptions,
    log: &mut F,
) -> Result<(), String> {
    let root = resolve_path(dir);
    let info = fs::metadata(&root).map_err(|err| err.to_string())?;
    if !info.is_dir() {
        return Err(format!("Watch path is not a directory: {}", root.display()));
    }
    let resolved_out = resolve_path(&out_dir.to_string_lossy());
    fs::create_dir_all(&resolved_out).map_err(|err| err.to_string())?;

    log(&format!(
        "Watching {} for .slp files (output: {})",
        root.display(),
        resolved_out.display()
    ));
    log("Press Ctrl+C to stop.");

    let mut pending: HashMap<PathBuf, PendingEntry> = HashMap::new();
    loop {
        let files = match find_replays(&root) {
            Ok(files) => files,
            Err(err) => {
                eprintln!("Scan failed: {err}");
                Vec::new()
            }
        };
        let present: HashSet<PathBuf> = files.iter().cloned().collect();
        pending.retain(|path, _| present.contains(path));

        for file in &files {
            let metadata = match fs::metadata(file) {
                Ok(metadata) => metadata,
                Err(_) => continue,
            };
            let mtime_ms = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis())
                .unwrap_or_else(|| {
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|duration| duration.as_millis())
                        .unwrap_or(0)
                });
            let fingerprint = format!("{}:{}", metadata.len(), mtime_ms);
            let needs_reset = match pending.get(file) {
                Some(entry) => entry.fingerprint != fingerprint,
                None => true,
            };
            if needs_reset {
                let rendered = pending
                    .get(file)
                    .filter(|entry| entry.fingerprint == fingerprint)
                    .and_then(|entry| entry.rendered.clone());
                pending.insert(
                    file.clone(),
                    PendingEntry {
                        fingerprint,
                        since: Instant::now(),
                        rendered,
                    },
                );
                continue;
            }
            let entry = pending.get_mut(file).unwrap();
            if entry.rendered.as_deref() == Some(entry.fingerprint.as_str()) {
                continue;
            }
            if entry.since.elapsed().as_millis() < stability_ms as u128 {
                continue;
            }
            entry.rendered = Some(entry.fingerprint.clone());

            let result = (|| -> Result<(), String> {
                let match_model = read_replay(file, input_options)?;
                if match_model.game_end.is_none() {
                    eprintln!(
                        "Warning: {} has no Game End event; rendering anyway (the replay may be incomplete).",
                        file_basename(file)
                    );
                }
                let svg = render_match_svg(&match_model, render_options);
                let output = resolved_out.join(format!("{}.svg", file_stem(file)));
                fs::write(&output, svg.as_bytes()).map_err(|err| err.to_string())?;
                let players = match_model
                    .players
                    .iter()
                    .map(|player| format!("{} ({})", player.name, player.character))
                    .collect::<Vec<_>>()
                    .join(" vs ");
                let bytes = svg.as_bytes().len() as f64;
                log(&format!(
                    "Rendered {} -> {} | {} | {} | {} frames | {} MB",
                    file_basename(file),
                    output.display(),
                    players,
                    match_model.stage.name,
                    format_with_commas(match_model.frame_count as usize),
                    fixed(bytes / 1_000_000.0, 2)
                ));
                Ok(())
            })();
            if let Err(error) = result {
                eprintln!("Failed to render {}: {}", file_basename(file), error);
            }
        }
        sleep(poll_ms);
    }
}
