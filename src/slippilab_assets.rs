//! Reader for the compact MLAB SlippiLab character packs shipped in
//! assets/slippilab/*.lab.gz (converted from the SlippiLab MIT character packs).

use flate2::read::GzDecoder;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

pub const MISSING: u16 = 0xffff;
const MAX_LAB_PACK_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Animation {
    pub name: String,
    pub frames: Vec<Arc<str>>,
}

#[derive(Debug, Clone)]
pub struct LabPack {
    pub version: u32,
    pub scale: f64,
    pub shield_offset: [f64; 2],
    pub shield_size: f64,
    pub action_map: Vec<u16>,
    pub animations: Vec<Animation>,
}

static PACK_CACHE: LazyLock<Mutex<HashMap<usize, Arc<LabPack>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn default_asset_dir() -> PathBuf {
    if let Ok(value) = std::env::var("SLP2SVG_ASSET_DIR") {
        if !value.is_empty() {
            return PathBuf::from(value);
        }
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/slippilab");
    if manifest.exists() {
        return manifest;
    }
    if let Ok(cwd) = std::env::current_dir() {
        let local = cwd.join("assets/slippilab");
        if local.exists() {
            return local;
        }
    }
    manifest
}

fn ensure_remaining(
    buffer: &[u8],
    offset: usize,
    length: usize,
    file_path: &str,
) -> Result<(), String> {
    if offset.saturating_add(length) > buffer.len() {
        Err(format!(
            "Invalid/truncated SlippiLab asset pack: {file_path}"
        ))
    } else {
        Ok(())
    }
}

fn read_u8(buffer: &[u8], offset: usize, file_path: &str) -> Result<u8, String> {
    ensure_remaining(buffer, offset, 1, file_path)?;
    Ok(buffer[offset])
}

fn read_u16(buffer: &[u8], offset: usize, file_path: &str) -> Result<u16, String> {
    ensure_remaining(buffer, offset, 2, file_path)?;
    Ok(u16::from_le_bytes([buffer[offset], buffer[offset + 1]]))
}

fn read_u32(buffer: &[u8], offset: usize, file_path: &str) -> Result<u32, String> {
    ensure_remaining(buffer, offset, 4, file_path)?;
    Ok(u32::from_le_bytes([
        buffer[offset],
        buffer[offset + 1],
        buffer[offset + 2],
        buffer[offset + 3],
    ]))
}

fn read_f32(buffer: &[u8], offset: usize, file_path: &str) -> Result<f32, String> {
    ensure_remaining(buffer, offset, 4, file_path)?;
    Ok(f32::from_le_bytes([
        buffer[offset],
        buffer[offset + 1],
        buffer[offset + 2],
        buffer[offset + 3],
    ]))
}

/// Parse one MLAB v1 character pack.
pub fn parse_lab_pack(buffer: &[u8], file_path: &str) -> Result<LabPack, String> {
    ensure_remaining(buffer, 0, 4, file_path)?;
    if &buffer[0..4] != b"MLAB" {
        return Err(format!("Not a SlippiLab MLAB asset pack: {file_path}"));
    }
    let mut offset = 4;
    ensure_remaining(buffer, offset, 4 + 16 + 2, file_path)?;
    let version = read_u32(buffer, offset, file_path)?;
    offset += 4;
    if version != 1 {
        return Err(format!(
            "Unsupported SlippiLab asset version {version}: {file_path}"
        ));
    }
    let scale = read_f32(buffer, offset, file_path)? as f64;
    offset += 4;
    let shield_offset_x = read_f32(buffer, offset, file_path)? as f64;
    offset += 4;
    let shield_offset_y = read_f32(buffer, offset, file_path)? as f64;
    offset += 4;
    let shield_size = read_f32(buffer, offset, file_path)? as f64;
    offset += 4;

    let action_count = read_u16(buffer, offset, file_path)?;
    offset += 2;
    ensure_remaining(buffer, offset, action_count as usize * 2, file_path)?;
    let mut action_map = Vec::with_capacity(action_count as usize);
    for _ in 0..action_count {
        action_map.push(read_u16(buffer, offset, file_path)?);
        offset += 2;
    }

    ensure_remaining(buffer, offset, 2, file_path)?;
    let animation_count = read_u16(buffer, offset, file_path)?;
    offset += 2;
    let mut animations = Vec::with_capacity(animation_count as usize);
    let mut frame_index_lists: Vec<Vec<u16>> = Vec::with_capacity(animation_count as usize);
    for _ in 0..animation_count {
        let name_length = read_u8(buffer, offset, file_path)?;
        offset += 1;
        ensure_remaining(buffer, offset, name_length as usize + 2, file_path)?;
        let name =
            String::from_utf8_lossy(&buffer[offset..offset + name_length as usize]).into_owned();
        offset += name_length as usize;
        let frame_count = read_u16(buffer, offset, file_path)?;
        offset += 2;
        ensure_remaining(buffer, offset, frame_count as usize * 2, file_path)?;
        let mut frame_indexes = Vec::with_capacity(frame_count as usize);
        for _ in 0..frame_count {
            frame_indexes.push(read_u16(buffer, offset, file_path)?);
            offset += 2;
        }
        animations.push(Animation {
            name,
            frames: Vec::new(),
        });
        frame_index_lists.push(frame_indexes);
    }

    ensure_remaining(buffer, offset, 4, file_path)?;
    let path_count = read_u32(buffer, offset, file_path)?;
    offset += 4;
    let min_paths_bytes = (path_count as usize)
        .checked_mul(2)
        .ok_or_else(|| format!("Invalid/truncated SlippiLab asset pack: {file_path}"))?;
    ensure_remaining(buffer, offset, min_paths_bytes, file_path)?;
    let mut paths: Vec<Arc<str>> = Vec::with_capacity(path_count as usize);
    let mut interned_paths: HashMap<String, Arc<str>> = HashMap::new();
    for _ in 0..path_count {
        ensure_remaining(buffer, offset, 2, file_path)?;
        let byte_length = read_u16(buffer, offset, file_path)?;
        offset += 2;
        ensure_remaining(buffer, offset, byte_length as usize, file_path)?;
        let path = String::from_utf8_lossy(&buffer[offset..offset + byte_length as usize]);
        let minified = crate::path_opt::minify_path_data(&path);
        let arc = interned_paths
            .entry(minified)
            .or_insert_with_key(|key| Arc::from(key.as_str()))
            .clone();
        paths.push(arc);
        offset += byte_length as usize;
    }

    for (animation, frame_indexes) in animations.iter_mut().zip(frame_index_lists.into_iter()) {
        animation.frames = frame_indexes
            .into_iter()
            .map(|index| {
                if index == MISSING {
                    Arc::from("")
                } else {
                    paths
                        .get(index as usize)
                        .cloned()
                        .unwrap_or_else(|| Arc::from(""))
                }
            })
            .collect();
    }

    Ok(LabPack {
        version,
        scale,
        shield_offset: [shield_offset_x, shield_offset_y],
        shield_size,
        action_map,
        animations,
    })
}

/// Locate and load a character pack by SlippiLab internal character id.
pub fn load_character_pack(internal_id: usize) -> Result<Arc<LabPack>, String> {
    load_character_pack_from(internal_id, &default_asset_dir())
}

pub fn load_character_pack_from(
    internal_id: usize,
    asset_dir: &Path,
) -> Result<Arc<LabPack>, String> {
    let dir = asset_dir;
    let gz_path = dir.join(format!("{internal_id}.lab.gz"));
    let raw_path = dir.join(format!("{internal_id}.lab"));
    let file_path = if gz_path.exists() {
        gz_path
    } else if raw_path.exists() {
        raw_path
    } else {
        return Err(format!(
            "Missing SlippiLab character pack for internal id {internal_id} in {}. The bundled assets/slippilab/*.lab.gz packs are required at runtime.",
            dir.display()
        ));
    };

    if let Ok(cache) = PACK_CACHE.lock() {
        if let Some(pack) = cache.get(&internal_id) {
            return Ok(pack.clone());
        }
    }

    let file_bytes = fs::read(&file_path)
        .map_err(|err| format!("Failed to read {}: {err}", file_path.display()))?;
    let bytes = if file_path.extension().and_then(|ext| ext.to_str()) == Some("gz") {
        let decoder = GzDecoder::new(&file_bytes[..]);
        let mut out = Vec::new();
        decoder
            .take(MAX_LAB_PACK_BYTES + 1)
            .read_to_end(&mut out)
            .map_err(|err| format!("Failed to decompress {}: {err}", file_path.display()))?;
        if (out.len() as u64) > MAX_LAB_PACK_BYTES {
            return Err(format!(
                "Decompressed SlippiLab asset pack exceeds {} bytes: {}",
                MAX_LAB_PACK_BYTES,
                file_path.display()
            ));
        }
        out
    } else {
        if (file_bytes.len() as u64) > MAX_LAB_PACK_BYTES {
            return Err(format!(
                "SlippiLab asset pack exceeds {} bytes: {}",
                MAX_LAB_PACK_BYTES,
                file_path.display()
            ));
        }
        file_bytes
    };
    let pack = Arc::new(parse_lab_pack(&bytes, &file_path.to_string_lossy())?);
    if let Ok(mut cache) = PACK_CACHE.lock() {
        cache.insert(internal_id, pack.clone());
    }
    Ok(pack)
}

/// Resolve the animation + frame path for an action state at its state age.
pub fn sample_pack_path(
    pack: &LabPack,
    state_id: i32,
    state_frame: f64,
) -> (Option<String>, String) {
    let action_index = if state_id >= 0 {
        pack.action_map.get(state_id as usize).copied()
    } else {
        None
    };
    let animation = match action_index {
        Some(index) if index != MISSING => pack.animations.get(index as usize),
        _ => None,
    };
    let Some(animation) = animation else {
        return (None, String::new());
    };
    if animation.frames.is_empty() {
        return (Some(animation.name.clone()), String::new());
    }
    let age = if state_frame.is_finite() {
        state_frame.max(0.0)
    } else {
        0.0
    };
    let frame_index = (age.floor() as usize) % animation.frames.len();
    let candidate = if !animation.frames[frame_index].is_empty() {
        animation.frames[frame_index].clone()
    } else {
        animation
            .frames
            .iter()
            .find(|frame| !frame.is_empty())
            .cloned()
            .unwrap_or_else(|| Arc::from(""))
    };
    (Some(animation.name.clone()), candidate.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_forged_path_count_before_allocating() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"MLAB");
        buf.extend_from_slice(&1u32.to_le_bytes()); // version
        buf.extend_from_slice(&1.0f32.to_le_bytes()); // scale
        buf.extend_from_slice(&0.0f32.to_le_bytes()); // shield_offset_x
        buf.extend_from_slice(&0.0f32.to_le_bytes()); // shield_offset_y
        buf.extend_from_slice(&10.0f32.to_le_bytes()); // shield_size
        buf.extend_from_slice(&0u16.to_le_bytes()); // action_count
        buf.extend_from_slice(&0u16.to_le_bytes()); // animation_count
        buf.extend_from_slice(&u32::MAX.to_le_bytes()); // forged path_count
        assert!(parse_lab_pack(&buf, "forged.lab").is_err());
    }
}
