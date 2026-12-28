use slp2svg::model::ModelOptions;
use slp2svg::replay::read_replay;
use slp2svg::svg::{render_match_svg, RenderOptions};
use slp2svg::util::{
    escape_json, file_basename, file_stem, find_slp_files, fixed, format_clock, format_with_commas,
    json_number, looks_like_svg, resolve_path, round_half_up, sanitize_terminal, write_file_safe,
};
use slp2svg::watch::watch_replays;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const HELP: &str = r#"slp2svg — convert Slippi (.slp) replays into animated, self-contained SVGs

Usage:
  slp2svg <replay.slp...> [options]
  slp2svg --dir <folder> [--recursive] [options]
  slp2svg --watch <replay-dir> [options]

Options:
  --dir <folder>               Render every .slp file in a folder (aliases: --input-dir, --folder)
  -r, --recursive              Include subfolders when using --dir
  -o, --out <path>             Output .svg file, or directory for multiple inputs / watch mode
  --out-dir <dir>              Output directory (alias: --output-dir; cannot be combined with --out)
  --width <px>                 SVG width attribute (default 900)
  --height <px>                SVG height attribute (default proportional to viewBox)
  --from <frame>               First frame to render (default: the first available frame)
  --to <frame>                 Last frame to render (default: the last available frame)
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
  --dir without an output directory writes each SVG next to its replay.
  With --out/--out-dir in --dir mode, relative subfolders are preserved.
  Watch mode defaults to ./renders
"#;

#[derive(Default)]
struct CliOptions {
    inputs: Vec<String>,
    dir: Option<String>,
    recursive: bool,
    out: Option<String>,
    out_dir: Option<String>,
    width: Option<String>,
    height: Option<String>,
    from: Option<String>,
    to: Option<String>,
    watch: Option<String>,
    poll: Option<String>,
    stability: Option<String>,
    json: bool,
    quiet: bool,
    help: bool,
    version: bool,
}

fn option_key(flag: &str) -> Option<&'static str> {
    Some(match flag {
        "--dir" | "--input-dir" | "--folder" => "dir",
        "-r" | "--recursive" => "recursive",
        "-o" | "--out" => "out",
        "--out-dir" | "--output-dir" => "outDir",
        "--width" => "width",
        "--height" => "height",
        "--from" => "from",
        "--to" => "to",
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
    matches!(key, "recursive" | "json" | "quiet" | "help" | "version")
}

fn set_flag(options: &mut CliOptions, key: &str) {
    match key {
        "recursive" => options.recursive = true,
        "json" => options.json = true,
        "quiet" => options.quiet = true,
        "help" => options.help = true,
        "version" => options.version = true,
        _ => {}
    }
}

fn set_value(options: &mut CliOptions, key: &str, value: String) {
    match key {
        "dir" => options.dir = Some(value),
        "out" => options.out = Some(value),
        "outDir" => options.out_dir = Some(value),
        "width" => options.width = Some(value),
        "height" => options.height = Some(value),
        "from" => options.from = Some(value),
        "to" => options.to = Some(value),
        "watch" => options.watch = Some(value),
        "poll" => options.poll = Some(value),
        "stability" => options.stability = Some(value),
        _ => {}
    }
}

fn parse_args(args: &[String]) -> Result<CliOptions, String> {
    let mut options = CliOptions::default();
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

fn resolve_output_paths(
    inputs: &[String],
    out_option: Option<&str>,
    force_out_dir: bool,
) -> Vec<PathBuf> {
    let mut outputs = Vec::new();
    if inputs.len() == 1 {
        let input = resolve_path(&inputs[0]);
        let output = if let Some(out) = out_option {
            let candidate = resolve_path(out);
            let candidate_is_dir = fs::metadata(&candidate)
                .map(|m| m.is_dir())
                .unwrap_or(false);
            if !force_out_dir && looks_like_svg(&candidate) && !candidate_is_dir {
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

struct RenderJob {
    input: PathBuf,
    output: PathBuf,
}

fn run_render(
    jobs: &[RenderJob],
    options: &CliOptions,
    render_options: &RenderOptions,
    input_options: &ModelOptions,
) -> bool {
    let mut summaries: Vec<Summary> = Vec::new();
    let mut failed = false;

    for job in jobs {
        let input = &job.input;
        let output = &job.output;
        let started = Instant::now();
        let render_result = (|| -> Result<(), String> {
            let match_model = read_replay(input, input_options)?;
            if match_model.game_end.is_none() {
                eprintln!(
                    "Warning: {} has no Game End event; rendering anyway (the replay may be incomplete).",
                    sanitize_terminal(&file_basename(input))
                );
            }
            let svg = render_match_svg(&match_model, render_options);
            write_file_safe(output, svg.as_bytes())?;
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
                    .map(|player| {
                        format!(
                            "{} ({})",
                            sanitize_terminal(&player.name),
                            sanitize_terminal(&player.character)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" vs ");
                println!(
                    "Rendered {} -> {}",
                    sanitize_terminal(&file_basename(input)),
                    sanitize_terminal(&output.display().to_string())
                );
                println!(
                    "  {} · {} frames ({}) · {}",
                    sanitize_terminal(match_model.stage.name),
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
            eprintln!(
                "Failed to render {}: {}",
                sanitize_terminal(&file_basename(input)),
                sanitize_terminal(&error)
            );
        }
    }

    if options.json {
        println!("{}", summaries_json(&summaries));
    }
    failed
}

fn folder_jobs(
    directory: &Path,
    recursive: bool,
    out_option: Option<&str>,
) -> Result<Vec<RenderJob>, String> {
    let root = resolve_path(&directory.to_string_lossy());
    let files = find_slp_files(&root, recursive)
        .map_err(|err| format!("Failed to read folder {}: {err}", root.display()))?;
    if files.is_empty() {
        return Err(format!("No .slp files found in {}", root.display()));
    }
    let out_root = out_option.map(resolve_path);
    let mut jobs = Vec::with_capacity(files.len());
    for file in files {
        let output = if let Some(out_root) = &out_root {
            let relative = file.strip_prefix(&root).unwrap_or(file.as_path());
            let parent = relative.parent().unwrap_or_else(|| Path::new(""));
            let mut output = out_root.join(parent);
            output.push(format!("{}.svg", file_stem(&file)));
            output
        } else {
            file.parent()
                .map(|parent| parent.join(format!("{}.svg", file_stem(&file))))
                .unwrap_or_else(|| PathBuf::from(format!("{}.svg", file_stem(&file))))
        };
        jobs.push(RenderJob {
            input: file,
            output,
        });
    }
    Ok(jobs)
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

    if options.out.is_some() && options.out_dir.is_some() {
        eprintln!("Use either --out or --out-dir, not both.");
        return ExitCode::from(2);
    }
    if options.dir.is_some() && options.watch.is_some() {
        eprintln!("--dir cannot be combined with --watch.");
        return ExitCode::from(2);
    }
    if options.recursive && options.dir.is_none() {
        eprintln!("--recursive requires --dir.");
        return ExitCode::from(2);
    }
    if options.dir.is_some() && !options.inputs.is_empty() {
        eprintln!("Specify either --dir or replay files, not both.");
        return ExitCode::from(2);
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
    if let Some(width) = width {
        render_options.width = Some(width.clamp(1, i32::MAX as i64) as i32);
    }
    if let Some(height) = height {
        render_options.height = Some(height.clamp(1, i32::MAX as i64) as i32);
    }
    input_options.from_frame = from_frame;
    input_options.to_frame = to_frame;

    let out_option = options.out_dir.as_deref().or(options.out.as_deref());

    if let Some(watch_dir) = &options.watch {
        let out_dir = resolve_path(out_option.unwrap_or("./renders"));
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

    if let Some(directory) = &options.dir {
        let jobs = match folder_jobs(Path::new(directory), options.recursive, out_option) {
            Ok(jobs) => jobs,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::from(1);
            }
        };
        if run_render(&jobs, &options, &render_options, &input_options) {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        }
    } else {
        if options.inputs.is_empty() {
            eprintln!("No replay file given.\n");
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
        let force_out_dir = options.out_dir.is_some();
        let outputs = resolve_output_paths(&options.inputs, out_option, force_out_dir);
        let jobs: Vec<RenderJob> = options
            .inputs
            .iter()
            .zip(outputs)
            .map(|(input, output)| RenderJob {
                input: resolve_path(input),
                output,
            })
            .collect();
        if run_render(&jobs, &options, &render_options, &input_options) {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        }
    }
}
