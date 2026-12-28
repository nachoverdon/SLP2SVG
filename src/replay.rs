//! Read and parse a .slp file into the renderer's match model.

use crate::model::{build_match_model, MatchModel, ModelOptions};
use crate::slp::parse_slp;
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const MAX_SLP_BYTES: u64 = 256 * 1024 * 1024;

pub fn read_replay(path: &Path, options: &ModelOptions) -> Result<MatchModel, String> {
    let file =
        File::open(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    if let Ok(meta) = file.metadata() {
        if meta.len() > MAX_SLP_BYTES {
            return Err(format!(
                "Replay file {} exceeds maximum supported size ({} bytes).",
                path.display(),
                MAX_SLP_BYTES
            ));
        }
    }
    let mut bytes = Vec::new();
    file.take(MAX_SLP_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    if (bytes.len() as u64) > MAX_SLP_BYTES {
        return Err(format!(
            "Replay file {} exceeds maximum supported size ({} bytes).",
            path.display(),
            MAX_SLP_BYTES
        ));
    }
    let parsed = parse_slp(&bytes);
    let mut model = build_match_model(
        parsed.settings.as_ref(),
        parsed.metadata.as_ref(),
        &parsed.frames,
        parsed.game_end.as_ref(),
        options,
    )?;
    model.source = Some(path.to_string_lossy().into_owned());
    Ok(model)
}
