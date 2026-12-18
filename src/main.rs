use slp2svg::model::ModelOptions;
use slp2svg::replay::read_replay;
use slp2svg::svg::{render_match_svg, RenderOptions};
use slp2svg::util::{
    escape_json, file_basename, file_stem, fixed, format_clock, format_with_commas, json_number,
    looks_like_svg, resolve_path, round_half_up,
};
use slp2svg::watch::watch_replays;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const HELP: &str = r#"slp2svg — convert Slippi (.slp) replays into animated, self-contained SVGs

Usage:
  slp2svg <replay.slp...> [options]
  slp2svg --watch <replay-dir> [options]

Options:
  -o, --out <path>             Output .svg file, or directory for multiple inputs / watch mode
  --width <px>                 SVG width attribute (default 900, capped at 900)
  --height <px>                SVG height attribute (default proportional to viewBox)
  --from <frame>               First frame to render (default: the first available frame)
  --to <frame>                 Last frame to render (default: the last available frame)
  --skip-countdown             Omit pre-game countdown frames (start at frame 0 instead)
  --include-countdown          Accepted for compatibility (countdown is included by default)
  --max-pose-keyframes <n>     Accepted for compatibility (exact poses are always kept)
  --max-position-keyframes <n> Accepted for compatibility (exact positions are always kept)
  --no-trails                  Accepted for compatibility (trails are never drawn)
  --watch <dir>                Watch a replay folder and render each new stable .slp
  --poll <ms>                  Watch scan interval in milliseconds (default 1000)
  --stability <ms>             Watch: file must stay unchanged this long (default 4000)
  --json                       Print a machine-readable summary to stdout
  -q, --quiet                  Suppress progress output
  -h, --help                   Show this help
  -v, --version                Show the version

Output paths:
  Single input without --out writes <replay>.svg next to the replay.
  With --out ending in .svg it is used as the file name; otherwise it is a directory.
  Watch mode defaults to ./renders
"#;

#[derive(Default)]
struct CliOptions {
    inputs: Vec<String>,
    out: Option<String>,
    width: Option<String>,
    height: Option<String>,
    from: Option<String>,
    to: Option<String>,
    max_pose_keyframes: Option<String>,
    max_position_keyframes: Option<String>,
    watch: Option<String>,
    poll: Option<String>,
    stability: Option<String>,
    include_countdown: bool,
    no_trails: bool,
    json: bool,
    quiet: bool,
    help: bool,
    version: bool,
}

fn option_key(flag: &str) -> Option<&'static str> {
    Some(match flag {
        "-o" | "--out" => "out",
        "--width" => "width",
        "--height" => "height",
        "--from" => "from",
        "--to" => "to",
        "--include-countdown" => "includeCountdown",
        "--skip-countdown" => "skipCountdown",
        "--max-pose-keyframes" => "maxPoseKeyframes",
        "--max-position-keyframes" => "maxPositionKeyframes",
        "--no-trails" => "noTrails",
        "--watch" => "watch",
        "--poll" => "poll",
        "--stability" => "stability",
        "--json" => "json",
        "-q" | "--quiet" => "quiet",
        "-h" | "--help" => "help",
        "-v" | "--version" => "version",
        _ => return None,
    })
}

fn is_flag_key(key: &str) -> bool {
    matches!(
        key,
        "includeCountdown" | "skipCountdown" | "noTrails" | "json" | "quiet" | "help" | "version"
    )
}

fn set_flag(options: &mut CliOptions, key: &str) {
    match key {
        "includeCountdown" => options.include_countdown = true,
        "skipCountdown" => options.include_countdown = false,
        "noTrails" => options.no_trails = true,
        "json" => options.json = true,
        "quiet" => options.quiet = true,
        "help" => options.help = true,
        "version" => options.version = true,
        _ => {}
    }
}

fn set_value(options: &mut CliOptions, key: &str, value: String) {
    match key {
        "out" => options.out = Some(value),
        "width" => options.width = Some(value),
        "height" => options.height = Some(value),
        "from" => options.from = Some(value),
        "to" => options.to = Some(value),
        "maxPoseKeyframes" => options.max_pose_keyframes = Some(value),
        "maxPositionKeyframes" => options.max_position_keyframes = Some(value),
        "watch" => options.watch = Some(value),
        "poll" => options.poll = Some(value),
        "stability" => options.stability = Some(value),
        _ => {}
    }
}

fn parse_args(args: &[String]) -> Result<CliOptions, String> {
    let mut options = CliOptions {
        include_countdown: true,
        ..Default::default()
    };
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            options.inputs.extend(args[i + 1..].iter().cloned());
            break;
        }
        if !arg.starts_with('-') || arg == "-" {
            options.inputs.push(arg.clone());
            i += 1;
            continue;
        }
        let mut flag = arg.as_str();
        let mut inline_value: Option<&str> = None;
        if arg.starts_with("--") {
            if let Some(eq) = arg.find('=') {
                flag = &arg[..eq];
                inline_value = Some(&arg[eq + 1..]);
            }
        }
        let key = option_key(flag).ok_or_else(|| format!("Unknown option: {flag}"))?;
        if is_flag_key(key) {
            if inline_value.is_some() {
                return Err(format!("Option {flag} does not take a value."));
            }
            set_flag(&mut options, key);
            i += 1;
            continue;
        }
        let value = if let Some(value) = inline_value {
            value.to_string()
        } else {
            i += 1;
            if i >= args.len() {
                return Err(format!("Option {flag} requires a value."));
            }
            args[i].clone()
        };
        set_value(&mut options, key, value);
        i += 1;
    }
    Ok(options)
}

fn int_option(value: Option<&str>, name: &str, min: i64) -> Result<Option<i64>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let parsed = value.trim().parse::<f64>().ok();
    let Some(number) = parsed.filter(|v| v.is_finite() && v.fract() == 0.0) else {
        return Err(format!(
            "Option --{name} expects an integer{}, got \"{value}\".",
            if min > -1_000_000_000 {
                format!(" >= {min}")
            } else {
                String::new()
            }
        ));
    };
    if number < min as f64 {
        return Err(format!(
            "Option --{name} expects an integer{}, got \"{value}\".",
            if min > -1_000_000_000 {
                format!(" >= {min}")
            } else {
                String::new()
            }
        ));
    }
    Ok(Some(number as i64))
}

fn resolve_output_paths(inputs: &[String], out_option: Option<&str>) -> Vec<PathBuf> {
    let mut outputs = Vec::new();
    if inputs.len() == 1 {
        let input = resolve_path(&inputs[0]);
        let output = if let Some(out) = out_option {
            let candidate = resolve_path(out);
            let candidate_is_dir = fs::metadata(&candidate)
                .map(|m| m.is_dir())
                .unwrap_or(false);
            if looks_like_svg(&candidate) && !candidate_is_dir {
                candidate
            } else {
                candidate.join(format!("{}.svg", file_stem(&input)))
            }
        } else {
            input
                .parent()
                .map(|parent| parent.join(format!("{}.svg", file_stem(&input))))
                .unwrap_or_else(|| PathBuf::from(format!("{}.svg", file_stem(&input))))
        };
        outputs.push(output);
        return outputs;
    }
    let directory = resolve_path(out_option.unwrap_or("."));
    for input in inputs {
        let resolved = resolve_path(input);
        outputs.push(directory.join(format!("{}.svg", file_stem(&resolved))));
    }
    outputs
}

struct SummaryPlayer {
    name: String,
    character: String,
    start_stocks: i32,
    final_stocks: i32,
    final_percent: Option<f64>,
}

struct Summary {
    input: String,
    output: String,
    bytes: usize,
    elapsed_ms: i64,
    frame_count: i32,
    first_frame: i32,
    last_frame: i32,
    duration_seconds: f64,
    stage: String,
    players: Vec<SummaryPlayer>,
}

fn summary_json(summary: &Summary, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let pad2 = " ".repeat(indent + 2);
    let pad4 = " ".repeat(indent + 4);
    let pad6 = " ".repeat(indent + 6);
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!(
        "{pad2}\"input\": {},\n",
        escape_json(&summary.input)
    ));
    out.push_str(&format!(
        "{pad2}\"output\": {},\n",
        escape_json(&summary.output)
    ));
    out.push_str(&format!("{pad2}\"bytes\": {},\n", summary.bytes));
    out.push_str(&format!("{pad2}\"elapsedMs\": {},\n", summary.elapsed_ms));
    out.push_str(&format!("{pad2}\"frameCount\": {},\n", summary.frame_count));
    out.push_str(&format!("{pad2}\"firstFrame\": {},\n", summary.first_frame));
    out.push_str(&format!("{pad2}\"lastFrame\": {},\n", summary.last_frame));
    out.push_str(&format!(
        "{pad2}\"durationSeconds\": {},\n",
        json_number(summary.duration_seconds)
    ));
    out.push_str(&format!(
        "{pad2}\"stage\": {},\n",
        escape_json(&summary.stage)
    ));
    out.push_str(&format!("{pad2}\"players\": [\n"));
    for (index, player) in summary.players.iter().enumerate() {
        out.push_str(&format!("{pad4}{{\n"));
        out.push_str(&format!("{pad6}\"name\": {},\n", escape_json(&player.name)));
        out.push_str(&format!(
            "{pad6}\"character\": {},\n",
            escape_json(&player.character)
        ));
        out.push_str(&format!(
            "{pad6}\"startStocks\": {},\n",
            player.start_stocks
        ));
        out.push_str(&format!(
            "{pad6}\"finalStocks\": {},\n",
            player.final_stocks
        ));
        let final_percent = match player.final_percent {
            Some(value) => json_number(round_half_up(value * 10.0) / 10.0),
            None => "null".to_string(),
        };
        out.push_str(&format!("{pad6}\"finalPercent\": {final_percent}\n"));
        out.push_str(&format!(
            "{pad4}}}{}\n",
            if index + 1 < summary.players.len() {
                ","
            } else {
                ""
            }
        ));
    }
    out.push_str(&format!("{pad2}]\n"));
    out.push_str(&format!("{pad}}}"));
    out
}

fn summaries_json(summaries: &[Summary]) -> String {
    if summaries.len() == 1 {
        return summary_json(&summaries[0], 0);
    }
    let mut out = String::from("[\n");
    for (index, summary) in summaries.iter().enumerate() {
        out.push_str(&summary_json(summary, 2));
        out.push_str(if index + 1 < summaries.len() {
            ",\n"
        } else {
            "\n"
        });
    }
    out.push(']');
    out
}

fn run_render(
    options: &CliOptions,
    render_options: &RenderOptions,
    input_options: &ModelOptions,
) -> bool {
    let outputs = resolve_output_paths(&options.inputs, options.out.as_deref());
    let mut summaries: Vec<Summary> = Vec::new();
    let mut failed = false;

    for (index, raw_input) in options.inputs.iter().enumerate() {
        let input = resolve_path(raw_input);
        let output = outputs[index].clone();
        let started = Instant::now();
        let render_result = (|| -> Result<(), String> {
            let match_model = read_replay(&input, input_options)?;
            if match_model.game_end.is_none() {
                eprintln!(
                    "Warning: {} has no Game End event; rendering anyway (the replay may be incomplete).",
                    file_basename(&input)
                );
            }
            let svg = render_match_svg(&match_model, render_options);
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent).map_err(|err| format!("{err}"))?;
            }
            fs::write(&output, &svg).map_err(|err| format!("{err}"))?;
            let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
            let elapsed_ms = round_half_up(elapsed_ms) as i64;
            let bytes = svg.as_bytes().len();
            let summary = Summary {
                input: input.to_string_lossy().into_owned(),
                output: output.to_string_lossy().into_owned(),
                bytes,
                elapsed_ms,
                frame_count: match_model.frame_count,
                first_frame: match_model.first_frame,
                last_frame: match_model.last_frame,
                duration_seconds: match_model.duration_seconds,
                stage: match_model.stage.name.to_string(),
                players: match_model
                    .players
                    .iter()
                    .map(|player| SummaryPlayer {
                        name: player.name.clone(),
                        character: player.character.clone(),
                        start_stocks: player.start_stocks,
                        final_stocks: player.final_stocks,
                        final_percent: player.final_percent,
                    })
                    .collect(),
            };
            if !options.quiet && !options.json {
                let matchup = match_model
                    .players
                    .iter()
                    .map(|player| format!("{} ({})", player.name, player.character))
                    .collect::<Vec<_>>()
                    .join(" vs ");
                println!("Rendered {} -> {}", file_basename(&input), output.display());
                println!(
                    "  {} · {} frames ({}) · {}",
                    match_model.stage.name,
                    format_with_commas(match_model.frame_count as usize),
                    format_clock(match_model.duration_seconds),
                    matchup
                );
                println!(
                    "  {} MB SVG in {}s",
                    fixed(bytes as f64 / 1_000_000.0, 2),
                    fixed(elapsed_ms as f64 / 1000.0, 2)
                );
            }
            summaries.push(summary);
            Ok(())
        })();
        if let Err(error) = render_result {
            failed = true;
            eprintln!("Failed to render {}: {}", file_basename(&input), error);
        }
    }

    if options.json {
        println!("{}", summaries_json(&summaries));
    }
    failed
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_args(&args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\n");
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };

    if options.help {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if options.version {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let mut render_options = RenderOptions::default();
    let mut input_options = ModelOptions::default();
    let width = match int_option(options.width.as_deref(), "width", 1) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let height = match int_option(options.height.as_deref(), "height", 1) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let from_frame = match int_option(options.from.as_deref(), "from", -1_000_000_000) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let to_frame = match int_option(options.to.as_deref(), "to", -1_000_000_000) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let max_pose = match int_option(
        options.max_pose_keyframes.as_deref(),
        "max-pose-keyframes",
        2,
    ) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let max_position = match int_option(
        options.max_position_keyframes.as_deref(),
        "max-position-keyframes",
        2,
    ) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    if let Some(width) = width {
        render_options.width = Some(width.clamp(1, i32::MAX as i64) as i32);
    }
    if let Some(height) = height {
        render_options.height = Some(height.clamp(1, i32::MAX as i64) as i32);
    }
    if let Some(max_pose) = max_pose {
        render_options.max_pose_keyframes = Some(max_pose as i32);
    }
    if let Some(max_position) = max_position {
        render_options.max_position_keyframes = Some(max_position as i32);
    }
    if options.no_trails {
        render_options.trails = Some(false);
    }
    input_options.from_frame = from_frame;
    input_options.to_frame = to_frame;
    input_options.include_countdown = options.include_countdown;

    if let Some(watch_dir) = &options.watch {
        let out_dir = resolve_path(options.out.as_deref().unwrap_or("./renders"));
        let poll_ms = match int_option(options.poll.as_deref(), "poll", 50) {
            Ok(value) => value.unwrap_or(1000) as u64,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(2);
            }
        };
        let stability_ms = match int_option(options.stability.as_deref(), "stability", 0) {
            Ok(value) => value.unwrap_or(4000) as u64,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(2);
            }
        };
        let quiet = options.quiet;
        let mut log = |line: &str| {
            if !quiet {
                println!("{line}");
            }
        };
        if let Err(error) = watch_replays(
            watch_dir,
            &out_dir,
            poll_ms,
            stability_ms,
            &render_options,
            &input_options,
            &mut log,
        ) {
            eprintln!("{error}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    if options.inputs.is_empty() {
        eprintln!("No replay file given.\n");
        eprintln!("{HELP}");
        return ExitCode::from(2);
    }

    if run_render(&options, &render_options, &input_options) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
