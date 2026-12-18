//! Read and parse a .slp file into the renderer's match model.

use crate::model::{build_match_model, MatchModel, ModelOptions};
use crate::slp::parse_slp;
use std::fs;
use std::path::Path;

pub fn read_replay(path: &Path, options: &ModelOptions) -> Result<MatchModel, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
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
