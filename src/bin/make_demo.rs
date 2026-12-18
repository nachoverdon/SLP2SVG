use slp2svg::model::{build_match_model, ModelOptions};
use slp2svg::slp::{Frame, GameEnd, Metadata, PlayerFrame, PlayerSetting, PostFrame, Settings};
use slp2svg::svg::{render_match_svg, RenderOptions};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const FRAMES: i32 = 60 * 10;
const STAGE_ID: i32 = 31;

fn state_id(name: &str) -> Option<i32> {
    Some(match name {
        "Wait" => 14,
        "Run" => 21,
        "JumpF" => 25,
        "Fall" => 29,
        "Landing" => 42,
        "AttackS4S" => 60,
        "AttackAirF" => 66,
        "Guard" => 179,
        "GuardOn" => 178,
        "DeadUpStar" => 4,
        "RebirthWait" => 13,
        _ => return None,
    })
}

struct Segment {
    start: i32,
    end: i32,
    state: &'static str,
    facing: i32,
    from: [f64; 2],
    to: [f64; 2],
    arc: f64,
    percent: [f64; 2],
    shield: bool,
}

impl Segment {
    fn new(
        start: i32,
        end: i32,
        state: &'static str,
        facing: i32,
        from: [f64; 2],
        to: [f64; 2],
        percent: [f64; 2],
    ) -> Self {
        Self {
            start,
            end,
            state,
            facing,
            from,
            to,
            arc: 0.0,
            percent,
            shield: false,
        }
    }
    fn arc(mut self, arc: f64) -> Self {
        self.arc = arc;
        self
    }
    fn shield(mut self) -> Self {
        self.shield = true;
        self
    }
}

fn fox_segments() -> Vec<Segment> {
    vec![
        Segment::new(0, 36, "Wait", 1, [-46.0, 0.0], [-46.0, 0.0], [0.0, 0.0]),
        Segment::new(36, 96, "Run", 1, [-46.0, 0.0], [18.0, 0.0], [0.0, 0.0]),
        Segment::new(96, 108, "JumpF", 1, [18.0, 0.0], [30.0, 22.0], [0.0, 0.0]).arc(8.0),
        Segment::new(108, 126, "Fall", 1, [30.0, 22.0], [46.0, 27.2], [0.0, 0.0]),
        Segment::new(
            126,
            134,
            "Landing",
            1,
            [46.0, 27.2],
            [46.0, 27.2],
            [0.0, 0.0],
        ),
        Segment::new(134, 166, "Wait", -1, [46.0, 27.2], [46.0, 27.2], [0.0, 0.0]),
        Segment::new(
            166,
            178,
            "JumpF",
            -1,
            [46.0, 27.2],
            [24.0, 38.0],
            [0.0, 0.0],
        )
        .arc(6.0),
        Segment::new(
            178,
            194,
            "AttackAirF",
            -1,
            [24.0, 38.0],
            [8.0, 30.0],
            [0.0, 0.0],
        ),
        Segment::new(194, 210, "Fall", -1, [8.0, 30.0], [-10.0, 0.0], [0.0, 0.0]),
        Segment::new(
            210,
            218,
            "Landing",
            1,
            [-10.0, 0.0],
            [-10.0, 0.0],
            [0.0, 0.0],
        ),
        Segment::new(
            218,
            260,
            "AttackS4S",
            1,
            [-10.0, 0.0],
            [10.0, 0.0],
            [0.0, 0.0],
        ),
        Segment::new(260, 300, "Wait", 1, [10.0, 0.0], [10.0, 0.0], [0.0, 12.0]),
        Segment::new(
            300,
            314,
            "DamageFlyN",
            1,
            [10.0, 0.0],
            [52.0, 18.0],
            [24.0, 34.0],
        )
        .arc(10.0),
        Segment::new(
            314,
            340,
            "Fall",
            -1,
            [52.0, 18.0],
            [62.0, 0.0],
            [34.0, 34.0],
        ),
        Segment::new(
            340,
            380,
            "Guard",
            -1,
            [62.0, 0.0],
            [62.0, 0.0],
            [34.0, 34.0],
        )
        .shield(),
        Segment::new(380, 420, "Run", -1, [62.0, 0.0], [-20.0, 0.0], [34.0, 34.0]),
        Segment::new(
            420,
            432,
            "DeadUpStar",
            -1,
            [-20.0, 4.0],
            [-34.0, 16.0],
            [0.0, 0.0],
        ),
        Segment::new(
            432,
            450,
            "RebirthWait",
            1,
            [-40.0, 32.0],
            [-40.0, 32.0],
            [0.0, 0.0],
        ),
        Segment::new(450, 474, "Fall", 1, [-40.0, 32.0], [-34.0, 0.0], [0.0, 0.0]),
        Segment::new(
            474,
            482,
            "Landing",
            1,
            [-34.0, 0.0],
            [-34.0, 0.0],
            [0.0, 0.0],
        ),
        Segment::new(
            482,
            520,
            "AttackS4S",
            1,
            [-34.0, 0.0],
            [-14.0, 0.0],
            [0.0, 0.0],
        ),
        Segment::new(520, 536, "Wait", 1, [-14.0, 0.0], [-14.0, 0.0], [0.0, 6.0]),
        Segment::new(536, 548, "JumpF", 1, [-14.0, 0.0], [0.0, 18.0], [6.0, 6.0]).arc(6.0),
        Segment::new(
            548,
            562,
            "AttackAirF",
            1,
            [0.0, 18.0],
            [14.0, 24.0],
            [6.0, 6.0],
        ),
        Segment::new(562, 580, "Fall", 1, [14.0, 24.0], [10.0, 0.0], [6.0, 6.0]),
        Segment::new(580, 588, "Landing", 1, [10.0, 0.0], [10.0, 0.0], [6.0, 6.0]),
        Segment::new(588, 600, "Wait", 1, [10.0, 0.0], [10.0, 0.0], [6.0, 6.0]),
    ]
}

fn falco_segments() -> Vec<Segment> {
    vec![
        Segment::new(0, 40, "Wait", -1, [48.0, 0.0], [48.0, 0.0], [0.0, 0.0]),
        Segment::new(40, 100, "Run", -1, [48.0, 0.0], [-8.0, 0.0], [0.0, 0.0]),
        Segment::new(
            100,
            118,
            "AttackS4S",
            -1,
            [-8.0, 0.0],
            [-14.0, 0.0],
            [0.0, 0.0],
        ),
        Segment::new(118, 150, "Wait", -1, [-14.0, 0.0], [-14.0, 0.0], [0.0, 8.0]),
        Segment::new(
            150,
            162,
            "JumpF",
            -1,
            [-14.0, 0.0],
            [-30.0, 16.0],
            [8.0, 8.0],
        )
        .arc(6.0),
        Segment::new(
            162,
            178,
            "Fall",
            -1,
            [-30.0, 16.0],
            [-46.0, 27.2],
            [8.0, 8.0],
        ),
        Segment::new(
            178,
            186,
            "Landing",
            -1,
            [-46.0, 27.2],
            [-46.0, 27.2],
            [8.0, 8.0],
        ),
        Segment::new(
            186,
            220,
            "Wait",
            -1,
            [-46.0, 27.2],
            [-46.0, 27.2],
            [8.0, 8.0],
        ),
        Segment::new(
            220,
            232,
            "JumpF",
            1,
            [-46.0, 27.2],
            [-34.0, 35.0],
            [8.0, 8.0],
        )
        .arc(5.0),
        Segment::new(
            232,
            246,
            "AttackAirF",
            1,
            [-34.0, 35.0],
            [-16.0, 26.0],
            [8.0, 8.0],
        ),
        Segment::new(246, 262, "Fall", 1, [-16.0, 26.0], [-4.0, 0.0], [8.0, 8.0]),
        Segment::new(262, 274, "Landing", 1, [-4.0, 0.0], [-4.0, 0.0], [8.0, 8.0]),
        Segment::new(274, 300, "Guard", 1, [-4.0, 0.0], [-4.0, 0.0], [8.0, 8.0]).shield(),
        Segment::new(
            300,
            316,
            "DamageFlyN",
            1,
            [-4.0, 0.0],
            [-52.0, 14.0],
            [20.0, 28.0],
        )
        .arc(8.0),
        Segment::new(
            316,
            350,
            "Fall",
            1,
            [-52.0, 14.0],
            [-66.0, 0.0],
            [28.0, 28.0],
        ),
        Segment::new(
            350,
            400,
            "Wait",
            1,
            [-66.0, 0.0],
            [-66.0, 0.0],
            [28.0, 28.0],
        ),
        Segment::new(400, 420, "Run", 1, [-66.0, 0.0], [-30.0, 0.0], [28.0, 28.0]),
        Segment::new(
            420,
            450,
            "AttackS4S",
            1,
            [-30.0, 0.0],
            [-18.0, 0.0],
            [28.0, 28.0],
        ),
        Segment::new(450, 498, "Run", 1, [-18.0, 0.0], [30.0, 0.0], [28.0, 28.0]),
        Segment::new(
            498,
            512,
            "AttackS4S",
            -1,
            [30.0, 0.0],
            [22.0, 0.0],
            [28.0, 28.0],
        ),
        Segment::new(
            512,
            524,
            "DeadUpStar",
            -1,
            [22.0, 4.0],
            [36.0, 14.0],
            [0.0, 0.0],
        ),
        Segment::new(
            524,
            540,
            "RebirthWait",
            -1,
            [44.0, 34.0],
            [44.0, 34.0],
            [0.0, 0.0],
        ),
        Segment::new(540, 562, "Fall", -1, [44.0, 34.0], [34.0, 0.0], [0.0, 0.0]),
        Segment::new(
            562,
            572,
            "Landing",
            -1,
            [34.0, 0.0],
            [34.0, 0.0],
            [0.0, 0.0],
        ),
        Segment::new(
            572,
            585,
            "AttackS4S",
            -1,
            [34.0, 0.0],
            [24.0, 0.0],
            [0.0, 0.0],
        ),
        Segment::new(
            585,
            600,
            "DeadUpStar",
            -1,
            [24.0, 4.0],
            [38.0, 14.0],
            [0.0, 0.0],
        ),
    ]
}

fn stock_count(frame: i32, drops: &[i32]) -> i32 {
    let mut stocks = 4;
    for drop in drops {
        if frame >= *drop {
            stocks -= 1;
        }
    }
    stocks
}

struct SamplePoint {
    state: &'static str,
    state_frame: i32,
    x: f64,
    y: f64,
    facing: i32,
    percent: f64,
    shield: f64,
}

fn sample_at(segments: &[Segment], frame: i32) -> SamplePoint {
    let mut segment = segments.last().unwrap();
    for candidate in segments {
        if frame >= candidate.start && frame < candidate.end {
            segment = candidate;
            break;
        }
    }
    let local = frame - segment.start;
    let duration = (segment.end - segment.start - 1).max(1);
    let u = (frame - segment.start) as f64 / duration as f64;
    let arc = segment.arc * 4.0 * u * (1.0 - u);
    SamplePoint {
        state: segment.state,
        state_frame: local,
        x: segment.from[0] + (segment.to[0] - segment.from[0]) * u,
        y: segment.from[1] + (segment.to[1] - segment.from[1]) * u + arc,
        facing: segment.facing,
        percent: ((segment.percent[0] + (segment.percent[1] - segment.percent[0]) * u) * 10.0)
            .round()
            / 10.0,
        shield: if segment.shield { 60.0 } else { 0.0 },
    }
}

fn build_frames(segments: &[Segment]) -> Vec<SamplePoint> {
    (0..FRAMES)
        .map(|frame| sample_at(segments, frame))
        .collect()
}

fn main() {
    let fox = build_frames(&fox_segments());
    let falco = build_frames(&falco_segments());
    let mut frames: BTreeMap<i32, Frame> = BTreeMap::new();
    for frame in 0..FRAMES {
        let mut players = BTreeMap::new();
        for (player_index, points, drops) in [
            (0i32, &fox, &[420i32][..]),
            (1i32, &falco, &[512i32, 585i32][..]),
        ] {
            let sample = &points[frame as usize];
            players.insert(
                player_index,
                PlayerFrame {
                    pre: None,
                    post: Some(PostFrame {
                        frame: Some(frame),
                        player_index: Some(player_index),
                        action_state_id: state_id(sample.state),
                        action_state_counter: Some(sample.state_frame as f64),
                        position_x: Some(sample.x),
                        position_y: Some(sample.y),
                        facing_direction: Some(sample.facing as f64),
                        percent: Some(sample.percent),
                        stocks_remaining: Some(stock_count(frame, drops)),
                        shield_size: Some(sample.shield),
                        ..Default::default()
                    }),
                },
            );
        }
        frames.insert(
            frame,
            Frame {
                frame: Some(frame),
                players,
                ..Default::default()
            },
        );
    }

    let settings = Settings {
        stage_id: Some(STAGE_ID),
        is_teams: false,
        players: vec![
            PlayerSetting {
                player_index: Some(0),
                port: Some(1),
                character_id: Some(2),
                display_name: Some("Fox".to_string()),
                connect_code: Some("DEMO#001".to_string()),
                start_stocks: Some(4),
                type_id: Some(0),
                ..Default::default()
            },
            PlayerSetting {
                player_index: Some(1),
                port: Some(2),
                character_id: Some(20),
                display_name: Some("Falco".to_string()),
                connect_code: Some("DEMO#002".to_string()),
                start_stocks: Some(4),
                type_id: Some(0),
                ..Default::default()
            },
        ],
    };
    let metadata = Metadata {
        start_at: Some("2026-01-01T00:00:00Z".to_string()),
        played_on: Some("dolphin".to_string()),
        last_frame: Some(FRAMES - 1),
    };
    let game_end = GameEnd {
        game_end_method: Some(2),
        ..Default::default()
    };
    let model = build_match_model(
        Some(&settings),
        Some(&metadata),
        &frames,
        Some(&game_end),
        &ModelOptions::default(),
    )
    .unwrap_or_else(|err| panic!("{err}"));
    let svg = render_match_svg(&model, &RenderOptions::default());
    let output = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("demo.svg");
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&output, svg.as_bytes()).unwrap();
    println!(
        "Wrote {} ({:.2} MB, {} frames, {}s).",
        output.display(),
        svg.as_bytes().len() as f64 / 1_000_000.0,
        model.frame_count,
        model.duration_seconds
    );
}
