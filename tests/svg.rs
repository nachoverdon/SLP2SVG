use slp2svg::model::{build_match_model, CameraSample, MatchModel, ModelOptions};
use slp2svg::slippilab_assets::{load_character_pack, sample_pack_path};
use slp2svg::slp::{
    Frame, GameEnd, ItemUpdate, Metadata, PlayerFrame, PlayerSetting, PostFrame, PreFrame,
    Settings, StageEvent,
};
use slp2svg::svg::{render_match_svg, RenderOptions};
use std::collections::BTreeMap;

fn post() -> PostFrame {
    PostFrame {
        player_index: Some(0),
        action_state_id: Some(14),
        action_state_counter: Some(0.0),
        position_x: Some(0.0),
        position_y: Some(0.0),
        facing_direction: Some(1.0),
        percent: Some(0.0),
        stocks_remaining: Some(4),
        shield_size: Some(0.0),
        hurtbox_collision_state: Some(0),
        l_cancel_status: Some(0),
        ..Default::default()
    }
}

fn make_model(frame_count: i32, name: &str, stage_id: i32) -> MatchModel {
    let mut frames = BTreeMap::new();
    for frame_number in 0..frame_count {
        let state_id = if frame_number < 20 {
            14
        } else if frame_number < 50 {
            21
        } else if frame_number < 70 {
            60
        } else if frame_number < 80 {
            179
        } else {
            29
        };
        let state_counter = match state_id {
            14 => frame_number,
            21 => frame_number - 20,
            60 => frame_number - 50,
            179 => frame_number - 70,
            _ => frame_number - 80,
        };
        let mut p0 = post();
        p0.frame = Some(frame_number);
        p0.player_index = Some(0);
        p0.action_state_id = Some(state_id);
        p0.action_state_counter = Some(state_counter as f64);
        p0.position_x = Some(-40.0 + frame_number as f64 * 1.2);
        p0.position_y = Some(20.0 + (frame_number as f64 / 10.0).sin() * 12.0);
        p0.facing_direction = Some(if frame_number < 60 { 1.0 } else { -1.0 });
        p0.percent = Some((frame_number.min(99)) as f64);
        p0.stocks_remaining = Some(if frame_number < 60 { 4 } else { 3 });
        p0.shield_size = Some(if state_id == 179 { 52.0 } else { 0.0 });
        p0.hurtbox_collision_state = Some(if frame_number >= 20 && frame_number < 30 {
            1
        } else {
            0
        });
        p0.l_cancel_status = Some(if frame_number == 50 { 2 } else { 0 });
        let mut p1 = post();
        p1.frame = Some(frame_number);
        p1.player_index = Some(1);
        p1.action_state_id = Some(14);
        p1.action_state_counter = Some(frame_number as f64);
        p1.position_x = Some(40.0 - frame_number as f64);
        p1.position_y = Some(0.0);
        p1.facing_direction = Some(-1.0);
        p1.percent = Some(40.0);
        p1.stocks_remaining = Some(4);
        let mut players = BTreeMap::new();
        players.insert(
            0,
            PlayerFrame {
                pre: None,
                post: Some(p0),
            },
        );
        players.insert(
            1,
            PlayerFrame {
                pre: None,
                post: Some(p1),
            },
        );
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    let settings = Settings {
        stage_id: Some(stage_id),
        is_teams: false,
        players: vec![
            PlayerSetting {
                player_index: Some(0),
                port: Some(1),
                character_id: Some(2),
                display_name: Some(name.to_string()),
                connect_code: Some("FOX#123".to_string()),
                start_stocks: Some(4),
                type_id: Some(0),
                ..Default::default()
            },
            PlayerSetting {
                player_index: Some(1),
                port: Some(2),
                character_id: Some(20),
                display_name: Some("Falco".to_string()),
                start_stocks: Some(4),
                type_id: Some(0),
                ..Default::default()
            },
        ],
    };
    let metadata = Metadata {
        start_at: Some("2026-12-17T18:00:00.000Z".to_string()),
        ..Default::default()
    };
    let game_end = GameEnd {
        game_end_method: Some(2),
        ..Default::default()
    };
    build_match_model(
        Some(&settings),
        Some(&metadata),
        &frames,
        Some(&game_end),
        &ModelOptions::default(),
    )
    .unwrap()
}

fn make_single_player_model(
    frames: BTreeMap<i32, Frame>,
    stage_id: i32,
    character_id: i32,
    name: &str,
    start_stocks: i32,
) -> MatchModel {
    let settings = Settings {
        stage_id: Some(stage_id),
        is_teams: false,
        players: vec![PlayerSetting {
            player_index: Some(0),
            port: Some(1),
            character_id: Some(character_id),
            display_name: Some(name.to_string()),
            start_stocks: Some(start_stocks),
            type_id: Some(0),
            ..Default::default()
        }],
    };
    build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap()
}

fn single_post(frame_number: i32, state_id: i32, x: f64, y: f64, facing: i32) -> PostFrame {
    let mut p = post();
    p.frame = Some(frame_number);
    p.player_index = Some(0);
    p.action_state_id = Some(state_id);
    p.action_state_counter = Some(frame_number as f64);
    p.position_x = Some(x);
    p.position_y = Some(y);
    p.facing_direction = Some(facing as f64);
    p
}

fn single_frames(
    count: i32,
    state_id: i32,
    shield_size: f64,
    x: impl Fn(i32) -> f64,
    y: impl Fn(i32) -> f64,
    facing: impl Fn(i32) -> i32,
    pre: impl Fn(i32) -> Option<PreFrame>,
) -> BTreeMap<i32, Frame> {
    let mut frames = BTreeMap::new();
    for frame_number in 0..count {
        let post = single_post(
            frame_number,
            state_id,
            x(frame_number),
            y(frame_number),
            facing(frame_number),
        );
        let mut post = post;
        post.shield_size = Some(shield_size);
        let mut players = BTreeMap::new();
        players.insert(
            0,
            PlayerFrame {
                pre: pre(frame_number),
                post: Some(post),
            },
        );
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    frames
}

fn parse_attrs(tag: &str) -> BTreeMap<String, String> {
    let mut attrs = BTreeMap::new();
    let bytes = tag.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len()
            && (bytes[i] == b' '
                || bytes[i] == b'\n'
                || bytes[i] == b'\t'
                || bytes[i] == b'/'
                || bytes[i] == b'<'
                || bytes[i] == b'>')
        {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && bytes[i] != b' ' && bytes[i] != b'>' {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            if i == key_start {
                i += 1;
                continue;
            }
            continue;
        }
        let key = tag[key_start..i].to_string();
        i += 1;
        if i >= bytes.len() || bytes[i] != b'"' {
            continue;
        }
        i += 1;
        let value_start = i;
        while i < bytes.len() && bytes[i] != b'"' {
            i += 1;
        }
        attrs.insert(key, tag[value_start..i].to_string());
        i += 1;
    }
    attrs
}

fn assert_valid_smil(svg: &str) {
    let mut animations = 0usize;
    let mut cursor = 0usize;
    while let Some(rel) = svg[cursor..].find("<animate") {
        let start = cursor + rel;
        let Some(end_rel) = svg[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &svg[start..end];
        if tag.starts_with("<animate ") || tag.starts_with("<animateTransform ") {
            let attrs = parse_attrs(tag);
            let values = attrs
                .get("values")
                .unwrap_or_else(|| panic!("missing values in {tag}"));
            let key_times = attrs
                .get("keyTimes")
                .unwrap_or_else(|| panic!("missing keyTimes in {tag}"));
            let value_count = values.split(';').count();
            let times: Vec<f64> = key_times
                .split(';')
                .map(|piece| piece.parse::<f64>().unwrap())
                .collect();
            assert_eq!(
                value_count,
                times.len(),
                "values/keyTimes mismatch in {tag}"
            );
            assert_eq!(times[0], 0.0);
            assert_eq!(*times.last().unwrap(), 1.0);
            for i in 1..times.len() {
                assert!(
                    times[i] > times[i - 1],
                    "keyTimes not increasing at {i}: {key_times}"
                );
                assert!(times[i] <= 1.0);
            }
            let dur = attrs
                .get("dur")
                .unwrap_or_else(|| panic!("missing dur in {tag}"));
            assert!(dur.ends_with('s'));
            assert!(dur[..dur.len() - 1].parse::<f64>().is_ok());
            animations += 1;
        }
        cursor = end;
    }
    assert!(animations > 0);
}

#[test]
fn renders_transparent_theme_aware_self_contained_svg_without_replay_chrome() {
    let model = make_model(121, "Fox <&> \"Main\"", 31);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(svg.contains("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"900\" height=\"740\" viewBox=\"0 0 730 600\" role=\"img\""));
    assert!(svg.contains("style=\"height: auto;\""));
    assert!(svg.contains("dur=\"5.000s\""));
    assert!(svg.contains("keyTimes=\""));
    assert!(svg.contains(";0.4;1\""));
    assert!(svg.contains("background: transparent"));
    assert!(svg.contains("@media (prefers-color-scheme: dark)"));
    assert!(!svg.contains("<rect class=\"background\""));
    assert!(svg.contains("class=\"stage-shape\" points=\""));
    assert!(svg.contains("<title id=\"title\">Fox vs Falco on Battlefield</title>"));
    assert!(svg.contains("<desc id=\"desc\">"));
    for forbidden in [
        "SLIPPI REPLAY",
        "FULL MATCH",
        "60 FPS",
        "MATCH TIMELINE",
        "SLP2SVG",
        "VECTOR REPLAY",
        "SELF-CONTAINED",
        "LOOPING AT",
        "test-hash-0123456789",
        "movement trail",
        "trail",
    ] {
        assert!(!svg.contains(forbidden), "unexpected text: {forbidden}");
    }
    assert!(!svg.contains("<script"));
    assert!(!svg.contains(" href="));
    assert!(!svg.contains(" onclick="));
    assert!(!svg.contains(" onload="));
    assert!(!svg.contains("NaN"));
    assert!(!svg.contains("undefined"));
    assert!(!svg.contains("@keyframes"));
    assert!(!svg.contains("animation:"));
    assert!(svg.contains("class=\"replay-date\""));
    assert!(svg.contains(">2026-12-17 18:00 UTC</text>"));
    assert!(!svg.contains("blastzone"));
    assert!(svg.contains("class=\"timeline-track\""));
    assert!(svg.contains("class=\"timeline-fill\""));
    assert!(svg.contains("<animate attributeName=\"width\""));
    assert!(svg.contains("class=\"timeline-knob\""));
    assert!(svg.contains("<animate attributeName=\"cx\""));
    assert!(svg
        .contains("class=\"timeline-label\" x=\"708\" y=\"561\" text-anchor=\"end\">0:02</text>"));
}

#[test]
fn uses_exact_slippilab_character_paths_and_discrete_pose_transitions() {
    let model = make_model(121, "Fox <&> \"Main\"", 31);
    let svg = render_match_svg(&model, &RenderOptions::default());
    let fox = load_character_pack(1).unwrap();
    let wait = sample_pack_path(&fox, 14, 0.0);
    assert_eq!(wait.0.as_deref(), Some("Wait1"));
    assert!(wait.1.len() > 100);
    assert!(svg.contains(&format!("d=\"{}\"", wait.1)));
    assert!(!svg.contains("M490 610"));

    let poses_start = svg.find("class=\"poses\"").unwrap();
    let poses_end = svg[poses_start..].find("</g>").unwrap() + poses_start;
    let poses = &svg[poses_start..poses_end];
    let path_count = poses.matches("<path d=\"").count();
    assert!(path_count >= 5);
    let mut animate_pos = poses.find("<animate attributeName=\"opacity\"").unwrap();
    let animate = &poses[animate_pos..];
    animate_pos = animate.find("/>").unwrap();
    let opacity_tag = &animate[..animate_pos + 2];
    assert!(opacity_tag.contains("calcMode=\"discrete\""));
    assert!(svg.contains("class=\"poses\" fill=\"#B91C1C\" stroke=\"black\" stroke-width=\"2\">"));
    assert!(svg.contains(
        "<animate attributeName=\"stroke\" values=\"black;blue;black;red;black;black;black\""
    ));
    assert!(!svg.contains("stroke=\"#5CC8FF\""));
    assert_valid_smil(&svg);
}

#[test]
fn hud_live_percent_stocks_and_escaped_names() {
    let model = make_model(121, "Fox <&> \"Main\"", 31);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("Fox &lt;&amp;&gt; &quot;Main&quot; (Fox)"));
    assert!(!svg.contains("Fox <&"));

    let percent_count = svg.matches("<text class=\"hud-percent\"").count();
    assert!(
        percent_count > 10,
        "expected live percent segments, got {percent_count}"
    );
    for value in ["0%", "10%", "60%", "99%"] {
        assert!(svg.contains(&format!(">{value}<")) || svg.contains(&format!(">{value}<animate")));
    }
    let animated_percent_count = svg
        .split("<text class=\"hud-percent\"")
        .skip(1)
        .filter(|chunk| {
            chunk[..chunk.find("</text>").unwrap_or(chunk.len())]
                .contains("<animate attributeName=\"opacity\"")
        })
        .count();
    assert!(animated_percent_count > 5);

    let name_y: f64 = {
        let start = svg.find("<text class=\"hud-name\"").unwrap();
        let end = svg[start..].find('>').unwrap() + start;
        parse_attrs(&svg[start..end])["y"].parse().unwrap()
    };
    let percent_y: f64 = {
        let start = svg.find("<text class=\"hud-percent\"").unwrap();
        let end = svg[start..].find('>').unwrap() + start;
        parse_attrs(&svg[start..end])["y"].parse().unwrap()
    };
    let stock_y: f64 = {
        let start = svg.find("<circle class=\"stock\"").unwrap();
        let end = svg[start..].find('>').unwrap() + start;
        parse_attrs(&svg[start..end])["cy"].parse().unwrap()
    };
    assert!(name_y < percent_y);
    assert!(percent_y < stock_y);

    let stock_count = svg.matches("<circle class=\"stock\"").count();
    assert_eq!(stock_count, 8);
    assert!(svg.contains("<circle class=\"stock\" cx=\"72.5\" cy=\"69\" r=\"5.5\" fill=\"#B91C1C\" stroke=\"#000000\" stroke-width=\"1.5\" opacity=\"1\"><animate attributeName=\"opacity\" values=\"1;0"));
    assert!(svg.contains("<circle class=\"shield\" cx=\""));
    assert!(svg.contains("r=\"0\" fill=\"#B91C1C\" opacity=\"0\">"));
    assert!(svg.contains("calcMode=\"discrete\""));
    assert!(svg.contains("<animate attributeName=\"r\" values=\""));
    assert_valid_smil(&svg);
}

#[test]
fn death_fades_player_opacity_and_rebirth_brings_it_back() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..=65 {
        let state_id = if frame_number == 0 {
            14 // Wait
        } else if frame_number <= 61 {
            4 // DeadUpStar (star KO)
        } else if frame_number <= 62 {
            1 // DeadLeft
        } else if frame_number <= 64 {
            12 // Rebirth on the angel platform
        } else {
            13 // RebirthWait
        };
        let post = single_post(frame_number, state_id, 0.0, 0.0, 1);
        let mut players = BTreeMap::new();
        players.insert(
            0,
            PlayerFrame {
                pre: None,
                post: Some(post),
            },
        );
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    let model = make_single_player_model(frames, 31, 2, "Solo", 4);
    let svg = render_match_svg(&model, &RenderOptions::default());
    let player_start = svg.find("<g class=\"player\" data-player=\"0\">").unwrap();
    let player_section = &svg[player_start..];
    let animate_start = player_section
        .find("<animate attributeName=\"opacity\"")
        .expect("missing player opacity animation");
    let animate = &player_section[animate_start..];
    let animate_end = animate.find("/>").unwrap();
    let tag = &animate[..animate_end + 2];
    assert!(tag.contains("calcMode=\"discrete\""));
    let values_start = tag.find("values=\"").unwrap() + 8;
    let values_end = tag[values_start..].find('"').unwrap() + values_start;
    let values: Vec<&str> = tag[values_start..values_end].split(';').collect();
    assert_eq!(values[0], "1");
    assert!(values.iter().any(|value| *value == "0"));
    assert_eq!(*values.last().unwrap(), "1");
    let fade_index = values.iter().position(|value| *value == "0").unwrap();
    assert!(fade_index > 10);
    for value in &values[..fade_index] {
        let numeric: f64 = value.parse().unwrap();
        assert!((0.0..=1.0).contains(&numeric));
    }
    assert_valid_smil(&svg);
}

#[test]
fn repeated_pose_paths_are_shared_with_defs_and_use() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..3 {
        let mut players = BTreeMap::new();
        for index in 0..2 {
            let post = single_post(frame_number, 14, frame_number as f64, 0.0, 1);
            let mut post = post;
            post.player_index = Some(index);
            players.insert(
                index,
                PlayerFrame {
                    pre: None,
                    post: Some(post),
                },
            );
        }
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    let settings = Settings {
        stage_id: Some(31),
        is_teams: false,
        players: (0..2)
            .map(|index| PlayerSetting {
                player_index: Some(index),
                character_id: Some(2),
                display_name: Some(format!("Fox {}", index + 1)),
                ..Default::default()
            })
            .collect(),
    };
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("<defs>"));
    assert!(svg.contains("<path id=\"p0\" d=\""));
    let pose_sections: Vec<&str> = svg
        .split("<g class=\"poses\"")
        .skip(1)
        .map(|chunk| &chunk[..chunk.find("</g>").unwrap_or(chunk.len())])
        .collect();
    assert_eq!(pose_sections.len(), 2);
    for section in &pose_sections {
        assert!(section.contains("<use href=\"#p0\""));
        assert!(
            !section.contains("<path d=\""),
            "shared pose path should be referenced via use"
        );
    }
    assert_valid_smil(&svg);
}

fn set_static_camera(model: &mut MatchModel, cx: f64, cy: f64, scale: f64) {
    model.camera_samples = model.players[0]
        .samples
        .iter()
        .map(|sample| CameraSample {
            frame: sample.frame,
            cx,
            cy,
            scale,
        })
        .collect();
}

#[test]
fn camera_follows_players_and_offscreen_players_use_magnifier() {
    let mut offscreen_model = make_single_player_model(
        single_frames(3, 14, 0.0, |_| 500.0, |_| 0.0, |_| 1, |_| None),
        31,
        2,
        "Solo",
        4,
    );
    set_static_camera(&mut offscreen_model, 0.0, 0.0, 2.0);
    let svg = render_match_svg(&offscreen_model, &RenderOptions::default());
    assert!(svg.contains("<g class=\"camera-root\" transform=\"translate(365 300)\">"));
    assert!(svg.contains("<g class=\"camera-scale\" transform=\"scale(2 2)\">"));
    assert!(svg.contains("<g class=\"camera-pan\" transform=\"translate(0 0)\">"));
    assert!(svg.contains("<g class=\"world\">"));
    assert!(svg.contains("<g class=\"magnifiers\">"));
    assert!(svg.contains("<g class=\"magnifier\" data-player=\"0\" opacity=\"1\">"));
    assert!(svg.contains("<clipPath id=\"mc0\"><circle cx=\"0\" cy=\"0\" r=\"27\"/></clipPath>"));
    assert!(svg.contains("<use href=\"#pb0\"/>"));
    assert!(svg.contains("class=\"magnifier-bg\""));
    assert!(svg.contains("points=\"33,-5 45,0 33,5\" fill=\"#B91C1C\""));
    assert_valid_smil(&svg);

    let visible_model = make_model(10, "Fox <&> \"Main\"", 31);
    let visible_svg = render_match_svg(&visible_model, &RenderOptions::default());
    assert!(!visible_svg.contains("class=\"magnifier\""));

    let mut dead_model = make_single_player_model(
        single_frames(3, 4, 0.0, |_| 500.0, |_| 0.0, |_| 1, |_| None),
        31,
        2,
        "Solo",
        4,
    );
    set_static_camera(&mut dead_model, 0.0, 0.0, 2.0);
    let dead_svg = render_match_svg(&dead_model, &RenderOptions::default());
    assert!(!dead_svg.contains("class=\"magnifier\""));
}

#[test]
fn follow_camera_animates_when_players_move() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..100 {
        let post = single_post(frame_number, 14, frame_number as f64 * 2.0, 0.0, 1);
        let mut players = BTreeMap::new();
        players.insert(
            0,
            PlayerFrame {
                pre: None,
                post: Some(post),
            },
        );
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    let model = make_single_player_model(frames, 31, 2, "Solo", 4);
    assert!(model.camera_samples.len() >= 2);
    let first = model.camera_samples.first().unwrap();
    let last = model.camera_samples.last().unwrap();
    assert!(last.cx > first.cx + 50.0);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("<g class=\"camera-scale\" transform=\"scale("));
    assert!(svg.contains("<g class=\"camera-pan\" transform=\"translate("));
    let camera_section = &svg
        [svg.find("<g class=\"camera-root\"").unwrap()..svg.find("<g class=\"world\">").unwrap()];
    assert!(camera_section.contains("<animateTransform attributeName=\"transform\" type=\"scale\""));
    assert!(
        camera_section.contains("<animateTransform attributeName=\"transform\" type=\"translate\"")
    );
    assert_valid_smil(&svg);
}

#[test]
fn key_times_strictly_monotonic_for_all_animations() {
    let model = make_model(121, "Fox <&> \"Main\"", 31);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert_valid_smil(&svg);
}

#[test]
fn width_defaults_to_900_and_larger_widths_are_honored() {
    let model = make_model(601, "Fox <&> \"Main\"", 31);
    let default = render_match_svg(&model, &RenderOptions::default());
    assert!(default.contains("width=\"900\" height=\"740\" viewBox=\"0 0 730 600\""));
    let wide = render_match_svg(
        &model,
        &RenderOptions {
            width: Some(1200),
            ..Default::default()
        },
    );
    assert!(wide.contains("width=\"1200\" height=\"986\" viewBox=\"0 0 730 600\""));
    assert!(!wide.contains("max-width: 900px"));
    let custom = render_match_svg(
        &model,
        &RenderOptions {
            width: Some(800),
            height: Some(500),
            ..Default::default()
        },
    );
    assert!(custom.contains("width=\"800\" height=\"500\" viewBox=\"0 0 730 600\""));
}

#[test]
fn handles_single_frame_replay_without_invalid_smil() {
    let mut frames = BTreeMap::new();
    frames.insert(
        5,
        Frame {
            frame: Some(5),
            players: {
                let mut players = BTreeMap::new();
                players.insert(
                    0,
                    PlayerFrame {
                        pre: None,
                        post: Some(single_post(5, 14, 0.0, 0.0, 1)),
                    },
                );
                players
            },
            ..Default::default()
        },
    );
    let model = make_single_player_model(frames, 31, 2, "Solo", 4);
    assert_eq!(model.first_frame, 5);
    assert_eq!(model.last_frame, 5);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("dur=\"3.017s\""));
    assert!(!svg.contains("NaN"));
    assert!(!svg.contains("undefined"));
    assert_valid_smil(&svg);
    assert!(svg.contains("<circle class=\"stock\" cx=\""));
    assert!(svg.contains("r=\"5.5\" fill=\"#B91C1C\" stroke=\"#000000\" stroke-width=\"1.5\" opacity=\"1\"></circle>"));
    assert!(svg.contains("class=\"hud-percent\""));
    assert!(svg.contains(">0%</text>"));
}

#[test]
fn supports_four_players_compact_hud_and_randall() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..6 {
        let mut players = BTreeMap::new();
        for index in 0..4 {
            let mut p = post();
            p.frame = Some(frame_number);
            p.player_index = Some(index);
            p.action_state_id = Some(14);
            p.action_state_counter = Some(frame_number as f64);
            p.position_x = Some(-30.0 + index as f64 * 20.0 + frame_number as f64);
            p.position_y = Some(0.0);
            p.facing_direction = Some(1.0);
            p.percent = Some(index as f64 * 10.0);
            p.stocks_remaining = Some(4 - index);
            p.shield_size = Some(0.0);
            players.insert(
                index,
                PlayerFrame {
                    pre: None,
                    post: Some(p),
                },
            );
        }
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    let settings = Settings {
        stage_id: Some(8),
        is_teams: false,
        players: (0..4)
            .map(|index| PlayerSetting {
                player_index: Some(index),
                port: Some(index + 1),
                character_id: Some(index * 2),
                display_name: Some(format!("P{}", index + 1)),
                start_stocks: Some(4),
                ..Default::default()
            })
            .collect(),
    };
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert_eq!(model.players.len(), 4);
    for name in ["P1 (Captain Falcon)", "P2 (Fox)", "P3 (Kirby)", "P4 (Link)"] {
        assert!(
            svg.contains(&format!(">{name}<")),
            "missing HUD label {name}"
        );
    }
    for color in ["#B91C1C", "#1D4ED8", "#EAB308", "#15803D"] {
        assert!(svg.contains(color));
    }
    assert!(svg.contains("<polyline class=\"randall\" points=\""));
    assert!(svg.contains("<animate attributeName=\"points\""));
    let hud_blocks = svg
        .matches("<g class=\"hud-player\" data-player=\"")
        .count();
    assert_eq!(hud_blocks, 4);
    assert_valid_smil(&svg);
}

#[test]
fn fountain_of_dreams_platforms_move_with_stage_events() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..=4 {
        let mut f = Frame {
            frame: Some(frame_number),
            players: {
                let mut players = BTreeMap::new();
                players.insert(
                    0,
                    PlayerFrame {
                        pre: None,
                        post: Some(single_post(frame_number, 14, 0.0, 0.0, 1)),
                    },
                );
                players
            },
            ..Default::default()
        };
        if frame_number == 1 {
            f.stage_events.push(StageEvent {
                frame: Some(1),
                platform: Some(1),
                height: Some(28.0),
            });
        }
        if frame_number == 3 {
            f.stage_events.push(StageEvent {
                frame: Some(3),
                platform: Some(0),
                height: Some(31.0),
            });
        }
        frames.insert(frame_number, f);
    }
    let model = make_single_player_model(frames, 2, 2, "Solo", 4);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("class=\"stage-shape\" points=\"-63.33,0.62 -53.5,0.62 -51,0 51,0"));
    let moving: Vec<&str> = svg
        .split("<polyline class=\"platform\"")
        .skip(1)
        .filter(|chunk| {
            chunk[..chunk.find("</polyline>").unwrap_or(chunk.len())]
                .contains("<animate attributeName=\"points\"")
        })
        .collect();
    assert_eq!(moving.len(), 2);
    assert!(moving[0].contains("values=\"-49.5,16.13 -21,16.13;-49.5,22.58 -21,22.58"));
    assert!(moving[1].contains("values=\"21,22.13 49.5,22.13;21,24.99 49.5,24.99"));
    assert_valid_smil(&svg);
}

#[test]
fn renders_projectile_item_shapes_with_spawn_accurate_visibility() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..5 {
        let mut f = Frame {
            frame: Some(frame_number),
            players: {
                let mut players = BTreeMap::new();
                players.insert(
                    0,
                    PlayerFrame {
                        pre: None,
                        post: Some(single_post(frame_number, 14, 0.0, 0.0, 1)),
                    },
                );
                players
            },
            ..Default::default()
        };
        if frame_number == 1 || frame_number == 2 {
            f.items.push(ItemUpdate {
                frame: Some(frame_number),
                type_id: Some(54),
                state: Some(0),
                facing_direction: Some(1.0),
                position_x: Some(10.0 + frame_number as f64 * 10.0),
                position_y: Some(5.0),
                velocity_x: Some(2.0),
                velocity_y: Some(0.0),
                owner: Some(1),
                instance_id: Some(7),
                spawn_id: Some(2),
                ..Default::default()
            });
        }
        if frame_number == 2 || frame_number == 3 {
            f.items.push(ItemUpdate {
                frame: Some(frame_number),
                type_id: Some(49),
                state: Some(0),
                facing_direction: Some(-1.0),
                position_x: Some(-5.0 + frame_number as f64),
                position_y: Some(2.0),
                velocity_x: Some(-1.0),
                velocity_y: Some(0.0),
                owner: Some(0),
                instance_id: Some(8),
                spawn_id: Some(3),
                ..Default::default()
            });
        }
        frames.insert(frame_number, f);
    }
    let model = make_single_player_model(frames, 31, 2, "Solo", 4);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("<g class=\"item\" data-type=\"54\" opacity=\"0\">"));
    assert!(svg.contains("<g class=\"item-laser\"><line x1=\"-0.78\" y1=\"0\" x2=\"-6.51\""));
    assert!(svg.contains("<g class=\"item-pill\">"));
    assert!(svg.contains("values=\"0;1;0;0;0\"") || svg.contains("values=\"0;1;0;0\""));
    assert_valid_smil(&svg);
}

#[test]
fn charging_smash_uses_yellow_outer_stroke() {
    let mut frames = BTreeMap::new();
    let counters = [1.0, 2.0, 2.0, 3.0];
    for (frame_number, counter) in counters.into_iter().enumerate() {
        let mut post = single_post(frame_number as i32, 63, 0.0, 0.0, 1);
        post.action_state_counter = Some(counter);
        let mut players = BTreeMap::new();
        players.insert(
            0,
            PlayerFrame {
                pre: None,
                post: Some(post),
            },
        );
        frames.insert(
            frame_number as i32,
            Frame {
                frame: Some(frame_number as i32),
                players,
                ..Default::default()
            },
        );
    }
    let model = make_single_player_model(frames, 31, 2, "Solo", 4);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("<animate attributeName=\"stroke\" values=\"black;yellow;black"));
    assert_valid_smil(&svg);
}

#[test]
fn shield_and_shine_follow_slippilab_formulas() {
    let guard_frames = {
        let mut frames = BTreeMap::new();
        for frame_number in 0..3 {
            let mut p = single_post(frame_number, 181, 0.0, 0.0, 1);
            p.shield_size = Some(30.0);
            let pre = PreFrame {
                trigger: Some(if frame_number == 0 { 0.5 } else { 1.0 }),
                joystick_x: Some(0.0),
                joystick_y: Some(0.0),
                ..Default::default()
            };
            let mut players = BTreeMap::new();
            players.insert(
                0,
                PlayerFrame {
                    pre: Some(pre),
                    post: Some(p),
                },
            );
            frames.insert(
                frame_number,
                Frame {
                    frame: Some(frame_number),
                    players,
                    ..Default::default()
                },
            );
        }
        frames
    };
    let guard_model = make_single_player_model(guard_frames, 31, 2, "Solo", 4);
    let guard_svg = render_match_svg(&guard_model, &RenderOptions::default());
    assert!(guard_svg.contains("<circle class=\"shield\" cx=\"2.72\" cy=\"9.00\" r=\"7.1\" fill=\"#B91C1C\" opacity=\"0.6\">"));
    assert_valid_smil(&guard_svg);

    let shine_frames = single_frames(3, 360, 0.0, |_| 20.0, |_| 10.0, |_| 1, |_| None);
    let shine_model = make_single_player_model(shine_frames, 31, 2, "Solo", 4);
    let shine_svg = render_match_svg(&shine_model, &RenderOptions::default());
    assert!(
        shine_svg.contains("<g class=\"shine\" transform=\"translate(20 16.75)\" opacity=\"1\">")
    );
    assert!(shine_svg.contains("<path d=\"M0 6 L5.2 3 L5.2 -3 L0 -6 L-5.2 -3 L-5.2 3 Z M0 3.6 L3.12 1.8 L3.12 -1.8 L0 -3.6 L-3.12 -1.8 L-3.12 1.8 Z\" fill=\"#8abce9\" fill-rule=\"evenodd\"/>"));
    assert_valid_smil(&shine_svg);
}

#[test]
fn shield_positions_use_discrete_keyframes_for_every_visible_frame() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..6 {
        let guarding = frame_number == 2 || frame_number == 5;
        let mut p = single_post(
            frame_number,
            if guarding { 179 } else { 14 },
            frame_number as f64 * 30.0,
            0.0,
            1,
        );
        p.shield_size = Some(if guarding { 52.0 } else { 0.0 });
        let mut players = BTreeMap::new();
        players.insert(
            0,
            PlayerFrame {
                pre: None,
                post: Some(p),
            },
        );
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    let model = make_single_player_model(frames, 31, 2, "Solo", 4);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("<circle class=\"shield\""));
    assert!(svg.contains("<animate attributeName=\"cx\""));
    assert!(svg.contains("calcMode=\"discrete\""));
    assert!(svg.contains("<animate attributeName=\"cy\""));
    assert!(svg.contains("<animate attributeName=\"r\""));
    assert!(svg.contains("<animate attributeName=\"opacity\" values=\"0;0.6;0;0.6;0.6"));
    assert_valid_smil(&svg);
}

#[test]
fn spacie_up_b_and_damage_fly_roll_rotations() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..3 {
        let p = single_post(
            frame_number,
            355,
            0.0,
            0.0,
            if frame_number == 0 { -1 } else { 1 },
        );
        let pre = PreFrame {
            trigger: Some(0.0),
            joystick_x: Some(1.0),
            joystick_y: Some(0.0),
            ..Default::default()
        };
        let mut players = BTreeMap::new();
        players.insert(
            0,
            PlayerFrame {
                pre: Some(pre),
                post: Some(p),
            },
        );
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    let model = make_single_player_model(frames, 31, 2, "Solo", 4);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains("transform=\"rotate(-180)\""));
    assert!(svg.contains(
        "<animateTransform attributeName=\"transform\" type=\"scale\" values=\"-1 1;1 1;1 1"
    ));
    assert_valid_smil(&svg);

    let mut frames = BTreeMap::new();
    for (frame_number, x, y) in [(0, 0.0, 0.0), (1, 0.0, 10.0), (2, 10.0, 10.0)] {
        let p = single_post(frame_number, 91, x, y, 1);
        let mut players = BTreeMap::new();
        players.insert(
            0,
            PlayerFrame {
                pre: None,
                post: Some(p),
            },
        );
        frames.insert(
            frame_number,
            Frame {
                frame: Some(frame_number),
                players,
                ..Default::default()
            },
        );
    }
    let model = make_single_player_model(frames, 31, 2, "Solo", 4);
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(svg.contains(
        "<animateTransform attributeName=\"transform\" type=\"rotate\" values=\"-90;0;-90"
    ));
    assert_valid_smil(&svg);
}

#[test]
fn handles_multibyte_start_at_and_xml_control_chars_safely() {
    let mut model = make_model(3, "P\x01\x0b\x1b1", 31);
    // Multi-byte UTF-8 characters straddling byte offsets 4, 7, 10, 13, 16.
    model.start_at = Some("éé-é-éTé:é:éZ\x02".to_string());
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(!svg.contains('\x01'));
    assert!(!svg.contains('\x02'));
    assert!(!svg.contains('\x0b'));
    assert!(!svg.contains('\x1b'));
    assert!(svg.contains("class=\"replay-date\""));
}

#[test]
fn render_randall_skips_extreme_frame_spans() {
    let mut model = make_model(3, "Solo", 8);
    model.first_frame = -1_000_000_000;
    model.last_frame = 1_500_000_000;
    let svg = render_match_svg(&model, &RenderOptions::default());
    assert!(!svg.contains("class=\"randall\""));
}
