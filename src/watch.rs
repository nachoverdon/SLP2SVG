//! Polling replay folder watcher, without extra dependencies. A replay is
//! rendered once its size and mtime stay unchanged for `stability_ms`.

use crate::model::ModelOptions;
use crate::replay::read_replay;
use crate::svg::{render_match_svg, RenderOptions};
use crate::util::{
    file_basename, file_stem, find_slp_files, fixed, format_with_commas, resolve_path,
    sanitize_terminal, write_file_safe,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
        sanitize_terminal(&root.display().to_string()),
        sanitize_terminal(&resolved_out.display().to_string())
    ));
    log("Press Ctrl+C to stop.");

    let mut pending: HashMap<PathBuf, PendingEntry> = HashMap::new();
    loop {
        let files = match find_slp_files(&root, true) {
            Ok(files) => files,
            Err(err) => {
                eprintln!("Scan failed: {}", sanitize_terminal(&err));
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
                        sanitize_terminal(&file_basename(file))
                    );
                }
                let svg = render_match_svg(&match_model, render_options);
                let relative = file.strip_prefix(&root).unwrap_or(file.as_path());
                let parent = relative.parent().unwrap_or_else(|| Path::new(""));
                let output = resolved_out
                    .join(parent)
                    .join(format!("{}.svg", file_stem(file)));
                write_file_safe(&output, svg.as_bytes())?;
                let players = match_model
                    .players
                    .iter()
                    .map(|player| {
                        format!(
                            "{} ({})",
                            sanitize_terminal(&player.name),
                            sanitize_terminal(&player.character)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" vs ");
                let bytes = svg.as_bytes().len() as f64;
                log(&format!(
                    "Rendered {} -> {} | {} | {} | {} frames | {} MB",
                    sanitize_terminal(&file_basename(file)),
                    sanitize_terminal(&output.display().to_string()),
                    players,
                    sanitize_terminal(match_model.stage.name),
                    format_with_commas(match_model.frame_count as usize),
                    fixed(bytes / 1_000_000.0, 2)
                ));
                Ok(())
            })();
            if let Err(error) = result {
                eprintln!(
                    "Failed to render {}: {}",
                    sanitize_terminal(&file_basename(file)),
                    sanitize_terminal(&error)
                );
            }
        }
        sleep(poll_ms);
    }
}
