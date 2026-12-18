//! Small formatting helpers shared by the model and SVG renderer.

fn scaled_units(value: f64, digits: usize) -> i128 {
    let factor = 10f64.powi(digits as i32);
    let scaled = value * factor;
    let rounded = if scaled >= 0.0 {
        (scaled + 0.5).floor()
    } else {
        -((-scaled + 0.5).floor())
    };
    rounded as i128
}

/// Fixed-precision formatting that preserves trailing zeroes, like
/// `Number.prototype.toFixed` (including ties away from zero).
pub fn fixed(value: f64, digits: usize) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let units = scaled_units(value, digits);
    let negative = units < 0 || (units == 0 && value.is_sign_negative());
    let abs = units.unsigned_abs();
    if digits == 0 {
        return format!("{}{}", if negative { "-" } else { "" }, abs);
    }
    let factor = 10u128.pow(digits as u32);
    let whole = abs / factor;
    let frac = abs % factor;
    format!(
        "{}{}.{:0width$}",
        if negative { "-" } else { "" },
        whole,
        frac,
        width = digits
    )
}

/// Format a number with up to `digits` decimal places, removing trailing
/// zeroes and normalising negative zero, matching the JavaScript renderer's
/// `fmt` helper.
pub fn fmt(value: f64, digits: usize) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let mut out = fixed(value, digits);
    if out.contains('.') {
        while out.ends_with('0') {
            out.pop();
        }
        if out.ends_with('.') {
            out.pop();
        }
    }
    if out == "-0" {
        out = "0".to_string();
    }
    out
}

pub fn fmt_time(value: f64) -> String {
    fmt(value.clamp(0.0, 1.0), 5)
}

pub fn escape_xml(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn escape_json(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Print an f64 the way JavaScript's JSON.stringify would for ordinary
/// durations and percentages.
pub fn json_number(value: f64) -> String {
    if !value.is_finite() {
        return "null".to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    if value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        return format!("{}", value as i64);
    }
    format!("{}", value)
}

pub fn round_half_up(value: f64) -> f64 {
    // JavaScript Math.round semantics: halves go toward +infinity.
    (value + 0.5).floor()
}

pub fn format_clock(seconds: f64) -> String {
    let total = round_half_up(seconds.max(0.0)) as i64;
    let minutes = total / 60;
    let secs = total % 60;
    format!("{minutes}:{secs:02}")
}

pub fn format_percent(percent: Option<f64>) -> String {
    let Some(value) = percent.filter(|v| v.is_finite()) else {
        return "—".to_string();
    };
    let rounded = round_half_up(value * 10.0) / 10.0;
    if rounded.fract() == 0.0 {
        format!("{}%", rounded as i64)
    } else {
        format!("{:.1}%", rounded)
    }
}

pub fn format_with_commas(value: usize) -> String {
    let raw = value.to_string();
    let mut out = String::with_capacity(raw.len() + raw.len() / 3);
    let len = raw.len();
    for (i, ch) in raw.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn percent_value(percent: Option<f64>) -> String {
    let Some(value) = percent.filter(|v| v.is_finite()) else {
        return "—".to_string();
    };
    let floored = value.floor();
    if floored == 0.0 {
        "0%".to_string()
    } else {
        format!("{}%", floored as i64)
    }
}

use std::fs;
use std::path::{Component, Path, PathBuf};

/// Resolve a path against the current working directory and lexically clean
/// `.` / `..` components, similar to Node's `path.resolve`.
pub fn resolve_path(input: &str) -> PathBuf {
    let path = Path::new(input);
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut normalized = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    normalized.push("..");
                }
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    if normalized.as_os_str().is_empty() {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    } else {
        normalized
    }
}

pub fn file_basename(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

pub fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

pub fn looks_like_svg(path: &Path) -> bool {
    path.to_string_lossy()
        .to_ascii_lowercase()
        .ends_with(".svg")
}

/// Find `.slp` files in a folder, optionally descending into subfolders.
/// Results are sorted for deterministic batch rendering.
pub fn find_slp_files(directory: &Path, recursive: bool) -> Result<Vec<PathBuf>, String> {
    let mut results = Vec::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;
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
            } else if recursive && file_type.is_dir() {
                pending.push(path);
            }
        }
    }
    results.sort();
    Ok(results)
}
