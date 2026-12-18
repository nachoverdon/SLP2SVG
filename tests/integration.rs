use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

const BIN: &str = env!("CARGO_BIN_EXE_slp2svg");

fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sample_replay() -> PathBuf {
    project_root().join("..").join("test.slp")
}

fn stadium_replay() -> PathBuf {
    project_root().join("test").join("CriminalOblongWorm.slp")
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .current_dir(project_root())
        .output()
        .expect("run slp2svg")
}

fn temp_dir(label: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("slp2svg-{label}-{}-{unique}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn bytes_from_summary(summary: &str) -> usize {
    let key = "\"bytes\": ";
    let start = summary.find(key).unwrap() + key.len();
    let rest = &summary[start..];
    let end = rest.find(',').unwrap();
    rest[..end].trim().parse().unwrap()
}

#[test]
fn cli_help_and_argument_validation() {
    let help = run_cli(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    let stdout = stdout_text(&help);
    assert!(stdout.contains("Usage:"));
    assert!(stdout.contains("--include-countdown"));
    assert!(stdout.contains("default 900, capped at 900"));

    let missing = run_cli(&[]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(stderr_text(&missing).contains("No replay file given"));

    let unknown = run_cli(&["--bogus"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(stderr_text(&unknown).contains("Unknown option"));

    let sample = sample_replay();
    if sample.exists() {
        let sample_str = sample.to_string_lossy().into_owned();
        let bad_width = run_cli(&[&sample_str, "--width", "0"]);
        assert_eq!(bad_width.status.code(), Some(2));
        assert!(stderr_text(&bad_width).contains("--width expects an integer >= 1"));
    }
}

#[test]
fn renders_real_replay_end_to_end_with_exact_assets_and_live_hud() {
    let sample = sample_replay();
    if !sample.exists() {
        return;
    }
    let dir = temp_dir("real");
    let output_path = dir.join("match.svg");
    let result = run_cli(&[
        &sample.to_string_lossy(),
        "-o",
        &output_path.to_string_lossy(),
        "--width",
        "1200",
        "--json",
    ]);
    assert_eq!(result.status.code(), Some(0), "{}", stderr_text(&result));
    let summary = stdout_text(&result);
    assert!(summary.contains(&format!("\"output\": \"{}\"", output_path.display())));
    assert!(summary.contains("\"stage\": \"Fountain of Dreams\""));
    assert!(summary.contains("\"frameCount\": 10999"));
    assert!(summary.contains("\"firstFrame\": -123"));
    assert!(summary.contains("\"lastFrame\": 10875"));
    assert!(summary.contains("\"durationSeconds\": 183.3,"));
    assert!(summary.contains("\"name\": \"Promanuel2009\""));
    assert!(summary.contains("\"character\": \"Dr. Mario\""));
    assert!(summary.contains("\"finalStocks\": 0"));
    assert!(summary.contains("\"finalPercent\": 57.1"));
    assert!(summary.contains("\"name\": \"bazoo\""));
    assert!(summary.contains("\"character\": \"Fox\""));
    assert!(summary.contains("\"finalStocks\": 2"));
    assert!(summary.contains("\"finalPercent\": 32.5"));
    let summary_bytes = bytes_from_summary(&summary);
    assert!(summary_bytes > 100_000 && summary_bytes < 12_000_000);

    let svg = fs::read_to_string(&output_path).unwrap();
    assert_eq!(svg.as_bytes().len(), summary_bytes);
    assert!(svg.contains("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"900\" height=\"740\" viewBox=\"0 0 730 600\""));
    assert!(svg.contains("style=\"max-width: 900px; height: auto;\""));
    assert!(svg.contains("background: transparent"));
    assert!(svg.contains("@media (prefers-color-scheme: dark)"));
    assert!(!svg.contains("<rect class=\"background\""));
    assert!(svg.contains("<animateTransform attributeName=\"transform\" type=\"translate\""));
    assert!(
        svg.contains("<g class=\"poses\" fill=\"#B91C1C\" stroke=\"black\" stroke-width=\"2\">")
    );
    assert!(svg.contains("class=\"hud-percent\""));
    assert!(svg.contains("class=\"stock\""));
    let moving_platforms = svg
        .split("<polyline class=\"platform\"")
        .skip(1)
        .filter(|chunk| {
            chunk[..chunk.find("</polyline>").unwrap_or(chunk.len())]
                .contains("<animate attributeName=\"points\"")
        })
        .count();
    assert!(moving_platforms >= 2);
    for player in ["Promanuel2009", "bazoo", "Dr. Mario", "Fox"] {
        assert!(svg.contains(player));
    }
    for forbidden in [
        "SLIPPI REPLAY",
        "FULL MATCH",
        "60 FPS",
        "MATCH TIMELINE",
        "frames",
        "SLP2SVG",
        "VECTOR REPLAY",
        "SELF-CONTAINED",
        "LOOPING AT",
        "BA5E6E8380",
    ] {
        assert!(
            !svg.contains(forbidden),
            "unexpected replay chrome: {forbidden}"
        );
    }
    assert!(!svg.contains("<script"));
    for part in svg.split("href=\"").skip(1) {
        assert!(part.starts_with('#'), "unexpected external href: {part}");
    }
    assert!(svg.contains("<use href=\"#"));
    assert!(!svg.contains("NaN"));
    assert!(!svg.contains("undefined"));
    assert!(!svg.contains("blastzone"));
    assert!(svg.contains("class=\"replay-date\""));
    assert!(svg.contains(">2026-12-16 18:56 UTC</text>"));
    assert!(svg.contains("class=\"timeline-knob\""));
    assert!(svg.contains("dur=\"186.300s\""));
    assert!(svg.contains("<animate attributeName=\"opacity\" values=\"1;0.983;"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn skip_countdown_starts_at_frame_zero() {
    let sample = sample_replay();
    if !sample.exists() {
        return;
    }
    let dir = temp_dir("skip-countdown");
    let output_path = dir.join("match.svg");
    let result = run_cli(&[
        &sample.to_string_lossy(),
        "-o",
        &output_path.to_string_lossy(),
        "--skip-countdown",
        "--json",
    ]);
    assert_eq!(result.status.code(), Some(0), "{}", stderr_text(&result));
    let summary = stdout_text(&result);
    assert!(summary.contains("\"firstFrame\": 0"));
    assert!(summary.contains("\"lastFrame\": 10875"));
    assert!(summary.contains("\"frameCount\": 10876"));
    assert!(summary.contains("\"durationSeconds\": 181.25,"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn frame_range_flags_restrict_animation_window() {
    let sample = sample_replay();
    if !sample.exists() {
        return;
    }
    let dir = temp_dir("clip");
    let output_path = dir.join("clip.svg");
    let result = run_cli(&[
        &sample.to_string_lossy(),
        "-o",
        &output_path.to_string_lossy(),
        "--from",
        "1000",
        "--to",
        "1120",
        "--json",
    ]);
    assert_eq!(result.status.code(), Some(0), "{}", stderr_text(&result));
    let summary = stdout_text(&result);
    assert!(summary.contains("\"firstFrame\": 1000"));
    assert!(summary.contains("\"lastFrame\": 1120"));
    assert!(summary.contains("\"frameCount\": 121"));
    assert!(summary.contains("\"durationSeconds\": 2,"));
    let svg = fs::read_to_string(&output_path).unwrap();
    assert!(svg.contains("dur=\"5.000s\""));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn single_frame_stadium_matches_slippilab_paths_and_frozen_stage() {
    let stadium = stadium_replay();
    if !stadium.exists() {
        return;
    }
    let dir = temp_dir("stadium");
    let output_path = dir.join("frame.svg");
    let result = run_cli(&[
        &stadium.to_string_lossy(),
        "-o",
        &output_path.to_string_lossy(),
        "--from",
        "1661",
        "--to",
        "1661",
        "--json",
    ]);
    assert_eq!(result.status.code(), Some(0), "{}", stderr_text(&result));
    let summary = stdout_text(&result);
    assert!(summary.contains("\"stage\": \"Pokémon Stadium (Frozen)\""));
    assert!(summary.contains("\"frameCount\": 1"));
    assert!(summary.contains("\"firstFrame\": 1661"));
    assert!(summary.contains("\"name\": \"REZZ123\""));
    assert!(summary.contains("\"name\": \"Zantryx\""));

    let svg = fs::read_to_string(&output_path).unwrap();
    assert!(svg.contains("dur=\"3.017s\""));
    assert!(!svg.contains("NaN"));
    assert!(!svg.contains("undefined"));
    assert!(svg.contains("M477 397l-3-6"));
    assert!(svg.contains("M564 345h2l1"));
    assert!(svg.contains("class=\"stage-shape\" points=\"87.75,0 87.75,-4"));
    assert!(svg.contains(">0%</text>") || svg.contains(">0%<animate"));
    assert!(svg.contains(">8%</text>") || svg.contains(">8%<animate"));
    assert!(svg.contains("class=\"timeline-track\""));
    assert!(svg.contains("class=\"replay-date\""));
    let active_stocks = svg
        .split("class=\"stock\"")
        .skip(1)
        .filter(|chunk| {
            let end = chunk.find('>').unwrap_or(chunk.len());
            chunk[..end].contains("opacity=\"1\"")
        })
        .count();
    assert_eq!(active_stocks, 4 + 3);
    fs::remove_dir_all(&dir).ok();
}

#[allow(dead_code)]
fn _path_display(path: &Path) -> String {
    path.display().to_string()
}
