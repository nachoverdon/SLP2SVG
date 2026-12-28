use slp2svg::action_states::ACTION_NAMES;
use slp2svg::model::{build_match_model, HurtboxState, ModelOptions};
use slp2svg::slp::{
    Frame, GameEnd, ItemUpdate, Metadata, PlayerFrame, PlayerSetting, PostFrame, PreFrame,
    Settings, StageEvent,
};
use slp2svg::util::{format_clock, format_percent};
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

fn frame(frame_number: i32, players: Vec<(i32, PostFrame)>) -> Frame {
    let mut map = BTreeMap::new();
    for (index, mut p) in players {
        p.frame = Some(frame_number);
        p.player_index = Some(index);
        map.insert(
            index,
            PlayerFrame {
                pre: None,
                post: Some(p),
            },
        );
    }
    Frame {
        frame: Some(frame_number),
        players: map,
        ..Default::default()
    }
}

fn frame_with_player_frame(frame_number: i32, players: Vec<(i32, PlayerFrame)>) -> Frame {
    let mut map = BTreeMap::new();
    for (index, mut slot) in players {
        if let Some(post) = slot.post.as_mut() {
            post.frame = Some(frame_number);
            post.player_index = Some(index);
        }
        if let Some(pre) = slot.pre.as_mut() {
            pre.frame = Some(frame_number);
            pre.player_index = Some(index);
        }
        map.insert(index, slot);
    }
    Frame {
        frame: Some(frame_number),
        players: map,
        ..Default::default()
    }
}

fn settings_two() -> Settings {
    Settings {
        stage_id: Some(31),
        is_teams: false,
        players: vec![
            PlayerSetting {
                player_index: Some(0),
                port: Some(1),
                character_id: Some(2),
                display_name: Some("Fox Main".to_string()),
                connect_code: Some("FOX#1".to_string()),
                start_stocks: Some(4),
                type_id: Some(0),
                ..Default::default()
            },
            PlayerSetting {
                player_index: Some(1),
                port: Some(2),
                character_id: Some(20),
                display_name: Some("Falco Main".to_string()),
                start_stocks: Some(4),
                type_id: Some(0),
                ..Default::default()
            },
        ],
    }
}

fn single_settings(stage_id: i32, character_id: i32) -> Settings {
    Settings {
        stage_id: Some(stage_id),
        is_teams: false,
        players: vec![PlayerSetting {
            player_index: Some(0),
            character_id: Some(character_id),
            ..Default::default()
        }],
    }
}

#[test]
fn builds_model_over_gameplay_window() {
    let mut frames = BTreeMap::new();
    let mut p0 = post();
    p0.position_x = Some(-10.0);
    let mut p1 = post();
    p1.player_index = Some(1);
    p1.position_x = Some(20.0);
    p1.facing_direction = Some(-1.0);
    frames.insert(0, frame(0, vec![(0, p0), (1, p1)]));

    let mut p0 = post();
    p0.position_x = Some(0.0);
    p0.position_y = Some(4.0);
    p0.action_state_counter = Some(1.0);
    p0.percent = Some(20.0);
    let mut p1 = post();
    p1.player_index = Some(1);
    p1.position_x = Some(15.0);
    p1.facing_direction = Some(-1.0);
    frames.insert(1, frame(1, vec![(0, p0), (1, p1)]));

    let mut p0 = post();
    p0.position_x = Some(10.0);
    p0.action_state_id = Some(60);
    p0.action_state_counter = Some(0.0);
    p0.stocks_remaining = Some(3);
    p0.percent = Some(42.5);
    p0.facing_direction = Some(-1.0);
    let mut p1 = post();
    p1.player_index = Some(1);
    p1.position_x = Some(12.0);
    p1.facing_direction = Some(-1.0);
    frames.insert(2, frame(2, vec![(0, p0), (1, p1)]));

    let mut p0 = post();
    p0.position_x = Some(11.0);
    p0.action_state_id = Some(60);
    p0.action_state_counter = Some(1.0);
    p0.stocks_remaining = Some(3);
    p0.percent = Some(42.5);
    p0.facing_direction = Some(-1.0);
    let mut p1 = post();
    p1.player_index = Some(1);
    p1.position_x = Some(11.0);
    p1.facing_direction = Some(-1.0);
    frames.insert(3, frame(3, vec![(0, p0), (1, p1)]));

    let settings = settings_two();
    let metadata = Metadata {
        start_at: Some("2026-12-17T18:00:00Z".to_string()),
        ..Default::default()
    };
    let game_end = GameEnd {
        game_end_method: Some(3),
        ..Default::default()
    };
    let model = build_match_model(
        Some(&settings),
        Some(&metadata),
        &frames,
        Some(&game_end),
        &ModelOptions::default(),
    )
    .unwrap();

    assert_eq!(model.stage.name, "Battlefield");
    assert_eq!(model.first_frame, 0);
    assert_eq!(model.last_frame, 3);
    assert_eq!(model.frame_count, 4);
    assert!((model.duration_seconds - 3.0 / 60.0).abs() < 1e-12);
    assert_eq!(model.players.len(), 2);
    let fox = &model.players[0];
    assert_eq!(fox.name, "Fox Main");
    assert_eq!(fox.connect_code.as_deref(), Some("FOX#1"));
    assert_eq!(fox.character, "Fox");
    assert_eq!(fox.color, "#B91C1C");
    assert_eq!(model.players[1].character, "Falco");
    assert_eq!(model.players[1].color, "#1D4ED8");
    assert_eq!(
        fox.samples.iter().map(|s| s.frame).collect::<Vec<_>>(),
        vec![0, 1, 2, 3]
    );
    assert_eq!(
        fox.samples.iter().map(|s| s.x).collect::<Vec<_>>(),
        vec![-10.0, 0.0, 10.0, 11.0]
    );
    assert_eq!(
        fox.samples
            .iter()
            .map(|s| s.state_frame)
            .collect::<Vec<_>>(),
        vec![0.0, 1.0, 0.0, 1.0]
    );
    assert_eq!(
        fox.samples.iter().map(|s| s.prev_x).collect::<Vec<_>>(),
        vec![-10.0, -10.0, 0.0, 10.0]
    );
    assert_eq!(fox.samples[2].facing, -1);
    assert_eq!(fox.final_stocks, 3);
    assert_eq!(fox.final_percent, Some(42.5));
    assert_eq!(fox.stock_losses.len(), 1);
    assert_eq!(fox.stock_losses[0].frame, 2);
    assert_eq!(fox.stock_losses[0].x, 10.0);
    assert_eq!(fox.stock_losses[0].y, 0.0);
    assert_eq!(fox.stock_losses[0].lost, 1);
    assert_eq!(fox.stock_losses[0].percent, Some(42.5));
    assert_eq!(model.players[1].samples[0].facing, -1);
}

#[test]
fn tracks_action_start_inputs_hurtbox_and_l_cancel() {
    let mut frames = BTreeMap::new();

    let mut p0 = post();
    p0.action_state_id = Some(60);
    p0.action_state_counter = Some(0.0);
    p0.l_cancel_status = Some(2);
    p0.hurtbox_collision_state = Some(1);
    let pre0 = PreFrame {
        trigger: Some(0.25),
        joystick_x: Some(0.5),
        joystick_y: Some(-0.5),
        ..Default::default()
    };
    frames.insert(
        0,
        frame_with_player_frame(
            0,
            vec![(
                0,
                PlayerFrame {
                    pre: Some(pre0),
                    post: Some(p0),
                },
            )],
        ),
    );

    let mut p0 = post();
    p0.action_state_id = Some(60);
    p0.action_state_counter = Some(1.0);
    p0.l_cancel_status = Some(0);
    p0.hurtbox_collision_state = Some(2);
    let pre1 = PreFrame {
        trigger: Some(0.9),
        joystick_x: Some(-1.0),
        joystick_y: Some(0.25),
        ..Default::default()
    };
    frames.insert(
        1,
        frame_with_player_frame(
            1,
            vec![(
                0,
                PlayerFrame {
                    pre: Some(pre1),
                    post: Some(p0),
                },
            )],
        ),
    );

    let mut p0 = post();
    p0.action_state_id = Some(14);
    p0.action_state_counter = Some(0.0);
    let pre2 = PreFrame {
        trigger: Some(0.9),
        joystick_x: Some(-1.0),
        joystick_y: Some(0.25),
        ..Default::default()
    };
    frames.insert(
        2,
        frame_with_player_frame(
            2,
            vec![(
                0,
                PlayerFrame {
                    pre: Some(pre2),
                    post: Some(p0),
                },
            )],
        ),
    );

    let settings = single_settings(31, 2);
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    let samples = &model.players[0].samples;
    assert_eq!(samples[0].start_trigger, Some(0.25));
    assert_eq!(samples[0].start_joystick_x, 0.5);
    assert_eq!(samples[0].start_joystick_y, -0.5);
    assert!(samples[0].start_l_cancel_missed);
    assert_eq!(samples[1].start_trigger, Some(0.25));
    assert!(!samples[1].l_cancel_missed);
    assert_eq!(
        samples[0].hurtbox_collision_state,
        HurtboxState::Invulnerable
    );
    assert_eq!(samples[1].hurtbox_collision_state, HurtboxState::Intangible);
    assert_eq!(samples[2].hurtbox_collision_state, HurtboxState::Vulnerable);
    assert_eq!(samples[2].start_trigger, Some(0.9));
    assert!(!samples[2].start_l_cancel_missed);
}

#[test]
fn countdown_frames_and_clamp_to_available_data() {
    let mut frames = BTreeMap::new();
    for (frame_number, x) in [(-2, -100.0), (-1, -90.0), (0, 0.0), (1, 5.0)] {
        let mut p = post();
        p.position_x = Some(x);
        frames.insert(frame_number, frame(frame_number, vec![(0, p)]));
    }
    let settings = settings_two();
    let with_countdown = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    assert_eq!(with_countdown.first_frame, -2);
    assert_eq!(with_countdown.last_frame, 1);
    assert_eq!(with_countdown.frame_count, 4);
    assert_eq!(with_countdown.players[0].samples.len(), 4);

    let clamped = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions {
            from_frame: Some(0),
            to_frame: Some(999),
        },
    )
    .unwrap();
    assert_eq!(clamped.first_frame, 0);
    assert_eq!(clamped.last_frame, 1);
    assert_eq!(
        clamped.players[0]
            .samples
            .iter()
            .map(|s| s.x)
            .collect::<Vec<_>>(),
        vec![0.0, 5.0]
    );
}

#[test]
fn derives_state_age_when_counters_missing_and_ignores_invalid_positions() {
    let mut frames = BTreeMap::new();
    let mut p = post();
    p.position_x = Some(1.0);
    p.position_y = Some(2.0);
    p.action_state_counter = None;
    frames.insert(-123, frame(-123, vec![(0, p)]));
    let mut p = post();
    p.position_x = Some(3.0);
    p.position_y = Some(4.0);
    p.action_state_counter = None;
    frames.insert(-121, frame(-121, vec![(0, p)]));
    let mut p = post();
    p.position_x = None;
    p.position_y = Some(0.0);
    p.action_state_counter = None;
    frames.insert(-120, frame(-120, vec![(0, p)]));
    let mut p = post();
    p.position_x = Some(5.0);
    p.position_y = Some(6.0);
    p.action_state_counter = None;
    p.action_state_id = Some(0);
    frames.insert(-119, frame(-119, vec![(0, p)]));

    let settings = single_settings(32, 20);
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    assert_eq!(model.stage.name, "Final Destination");
    assert_eq!(
        model.players[0]
            .samples
            .iter()
            .map(|s| s.state_frame)
            .collect::<Vec<_>>(),
        vec![0.0, 2.0, 0.0]
    );
    assert_eq!(
        model.players[0]
            .samples
            .iter()
            .map(|s| (s.x, s.y))
            .collect::<Vec<_>>(),
        vec![(1.0, 2.0), (3.0, 4.0), (5.0, 6.0)]
    );
    assert_eq!(model.players[0].name, "Player 1");
    assert_eq!(model.players[0].color, "#B91C1C");
}

#[test]
fn pre_game_countdown_is_included_by_default() {
    let mut frames = BTreeMap::new();
    for frame_number in [-3, -2, -1, 0, 1] {
        let mut p = post();
        p.position_x = Some(frame_number as f64);
        frames.insert(frame_number, frame(frame_number, vec![(0, p)]));
    }
    let settings = settings_two();
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    assert_eq!(model.first_frame, -3);
    assert_eq!(model.last_frame, 1);
    assert_eq!(model.frame_count, 5);
    assert_eq!(
        model.players[0]
            .samples
            .iter()
            .map(|s| s.frame)
            .collect::<Vec<_>>(),
        vec![-3, -2, -1, 0, 1]
    );
}

#[test]
fn camera_follows_visible_players_and_ignores_dead_players() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..100 {
        let mut p0 = post();
        p0.position_x = Some(frame_number as f64 * 2.0);
        let mut p1 = post();
        p1.position_x = Some(frame_number as f64 * 2.0);
        if frame_number >= 10 {
            p1.action_state_id = Some(4); // DeadUpStar
            p1.position_x = Some(1000.0);
        }
        frames.insert(frame_number, frame(frame_number, vec![(0, p0), (1, p1)]));
    }
    let settings = settings_two();
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    assert_eq!(model.camera_samples.len(), 100);
    let last = model.camera_samples.last().unwrap();
    assert!(last.cx > 80.0, "camera should follow the live player");
    assert!(
        last.cx < 250.0,
        "dead player position should not pull the camera"
    );
    assert!(last.scale.is_finite() && last.scale > 0.0);

    // A second live player keeps the camera between both fighters.
    let mut frames = BTreeMap::new();
    for frame_number in 0..20 {
        let mut p0 = post();
        p0.position_x = Some(0.0);
        let mut p1 = post();
        p1.position_x = Some(200.0);
        frames.insert(frame_number, frame(frame_number, vec![(0, p0), (1, p1)]));
    }
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    let last = model.camera_samples.last().unwrap();
    assert!(last.cx > 0.0 && last.cx < 200.0);
}

#[test]
fn detects_charging_smash_attack_frames() {
    let mut frames = BTreeMap::new();
    let counters = [1.0, 2.0, 2.0, 2.0, 3.0];
    for (frame_number, counter) in counters.into_iter().enumerate() {
        let mut p = post();
        p.action_state_id = Some(63); // AttackHi4
        p.action_state_counter = Some(counter);
        frames.insert(
            frame_number as i32,
            frame(frame_number as i32, vec![(0, p)]),
        );
    }
    for frame_number in 5..=6 {
        let mut p = post();
        p.action_state_id = Some(14); // Wait: repeated counter is not a smash charge
        p.action_state_counter = Some(0.0);
        frames.insert(frame_number, frame(frame_number, vec![(0, p)]));
    }
    // State 60 (AttackS4S) repeated counter also charges.
    for frame_number in 7..=8 {
        let mut p = post();
        p.action_state_id = Some(60);
        p.action_state_counter = Some(5.0);
        frames.insert(frame_number, frame(frame_number, vec![(0, p)]));
    }
    let settings = single_settings(31, 2);
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    let flags: Vec<bool> = model.players[0]
        .samples
        .iter()
        .map(|sample| sample.is_charging_smash)
        .collect();
    assert_eq!(
        flags,
        vec![false, true, true, true, false, false, false, true, true]
    );

    // Clipping to a single mid-charge frame still knows it is charging.
    let clipped = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions {
            from_frame: Some(3),
            to_frame: Some(3),
        },
    )
    .unwrap();
    assert_eq!(clipped.players[0].samples.len(), 1);
    assert!(clipped.players[0].samples[0].is_charging_smash);
}

#[test]
fn death_fades_opacity_and_respawn_restores_it() {
    let mut frames = BTreeMap::new();
    let mut p = post();
    p.position_x = Some(0.0);
    frames.insert(0, frame(0, vec![(0, p)]));
    for frame_number in 1..=65 {
        let state_id = if frame_number <= 61 {
            4 // DeadUpStar (star KO)
        } else if frame_number <= 62 {
            1 // DeadLeft (still dead)
        } else if frame_number <= 64 {
            12 // Rebirth on the angel platform
        } else {
            13 // RebirthWait
        };
        let mut p = post();
        p.action_state_id = Some(state_id);
        p.action_state_counter = Some(0.0);
        p.position_x = Some(0.0);
        frames.insert(frame_number, frame(frame_number, vec![(0, p)]));
    }
    let settings = settings_two();
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    let fox = &model.players[0];
    assert_eq!(fox.samples[0].opacity, 1.0);
    let dead_opacities: Vec<f64> = fox
        .samples
        .iter()
        .filter(|s| s.frame >= 1 && s.frame <= 61)
        .map(|s| s.opacity)
        .collect();
    assert_eq!(dead_opacities[0], 1.0);
    assert!(dead_opacities.iter().all(|v| *v <= 1.0 && *v >= 0.0));
    for pair in dead_opacities.windows(2) {
        assert!(pair[1] <= pair[0]);
    }
    assert_eq!(*dead_opacities.last().unwrap(), 0.0);
    let still_dead = fox.samples.iter().find(|s| s.frame == 62).unwrap();
    assert_eq!(still_dead.opacity, 0.0);
    for frame_number in 63..=65 {
        let sample = fox
            .samples
            .iter()
            .find(|s| s.frame == frame_number)
            .unwrap();
        assert_eq!(sample.opacity, 1.0);
    }

    // A clipped window that starts mid-death keeps the fade progress from the
    // frames before the window.
    let clipped = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions {
            from_frame: Some(30),
            to_frame: Some(70),
        },
    )
    .unwrap();
    let mid_death = &clipped.players[0].samples[0];
    assert_eq!(mid_death.frame, 30);
    assert!(mid_death.opacity > 0.0 && mid_death.opacity < 1.0);
    let respawn = clipped.players[0]
        .samples
        .iter()
        .find(|s| s.frame == 63)
        .unwrap();
    assert_eq!(respawn.opacity, 1.0);
}

#[test]
fn four_players_empty_and_discovered_slots_keep_slot_colors() {
    let settings = Settings {
        stage_id: Some(8),
        is_teams: false,
        players: vec![
            PlayerSetting {
                player_index: Some(3),
                port: Some(4),
                character_id: Some(9),
                display_name: Some("Marth".to_string()),
                start_stocks: Some(2),
                ..Default::default()
            },
            PlayerSetting {
                player_index: Some(1),
                port: Some(2),
                character_id: None,
                display_name: Some(String::new()),
                ..Default::default()
            },
            PlayerSetting {
                player_index: Some(0),
                port: Some(1),
                character_id: Some(13),
                display_name: Some("Pika".to_string()),
                start_stocks: Some(2),
                ..Default::default()
            },
        ],
    };
    let mut frames = BTreeMap::new();
    for frame_number in 0..=1 {
        let mut p0 = post();
        p0.position_x = Some(-5.0 + frame_number as f64);
        p0.stocks_remaining = Some(2);
        let mut p2 = post();
        p2.position_x = Some(7.0 + frame_number as f64);
        let mut p3 = post();
        p3.position_x = Some(9.0 + frame_number as f64);
        p3.stocks_remaining = Some(2);
        frames.insert(
            frame_number,
            frame(frame_number, vec![(0, p0), (2, p2), (3, p3)]),
        );
    }
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    assert_eq!(model.stage.name, "Yoshi's Story");
    assert_eq!(
        model
            .players
            .iter()
            .map(|p| p.player_index)
            .collect::<Vec<_>>(),
        vec![0, 2, 3]
    );
    assert_eq!(
        model
            .players
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Pika", "Player 3", "Marth"]
    );
    assert_eq!(model.players[2].character, "Marth");
    assert_eq!(model.players[2].final_stocks, 2);
    assert_eq!(
        model.players.iter().map(|p| p.color).collect::<Vec<_>>(),
        vec!["#B91C1C", "#EAB308", "#15803D"]
    );
}

#[test]
fn only_six_supported_stages_are_accepted() {
    for (stage_id, name) in [
        (2, "Fountain of Dreams"),
        (3, "Pokémon Stadium (Frozen)"),
        (8, "Yoshi's Story"),
        (28, "Dream Land"),
        (31, "Battlefield"),
        (32, "Final Destination"),
    ] {
        let settings = single_settings(stage_id, 2);
        let mut frames = BTreeMap::new();
        frames.insert(0, frame(0, vec![(0, post())]));
        let model = build_match_model(
            Some(&settings),
            None,
            &frames,
            None,
            &ModelOptions::default(),
        )
        .unwrap();
        assert_eq!(model.stage.name, name);
    }
    let settings = single_settings(99, 2);
    let mut frames = BTreeMap::new();
    frames.insert(0, frame(0, vec![(0, post())]));
    let error = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .err()
    .unwrap();
    assert!(error.to_lowercase().contains("unsupported stage"));
    assert!(error.to_lowercase().contains("supported stages"));
}

#[test]
fn fountain_of_dreams_platform_timeline_carries_pre_window_heights() {
    let mut frames = BTreeMap::new();
    for frame_number in 0..=5 {
        let stage_events = match frame_number {
            0 => vec![StageEvent {
                frame: Some(0),
                platform: Some(1),
                height: Some(25.0),
            }],
            1 => vec![StageEvent {
                frame: Some(1),
                platform: Some(0),
                height: Some(30.0),
            }],
            2 => vec![StageEvent {
                frame: Some(2),
                platform: Some(1),
                height: Some(10.0),
            }],
            4 => vec![
                StageEvent {
                    frame: Some(4),
                    platform: Some(1),
                    height: Some(12.0),
                },
                StageEvent {
                    frame: Some(4),
                    platform: Some(0),
                    height: Some(32.0),
                },
            ],
            _ => Vec::new(),
        };
        let mut f = frame(frame_number, vec![(0, post())]);
        f.stage_events = stage_events;
        frames.insert(frame_number, f);
    }
    let settings = single_settings(2, 2);
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions {
            from_frame: Some(2),
            to_frame: Some(4),
        },
    )
    .unwrap();
    let fod = model.fod_platforms.as_ref().unwrap();
    assert_eq!(fod.initial_left, 20.0);
    assert_eq!(fod.initial_right, 27.44186047);
    assert_eq!(fod.changes.len(), 2);
    assert_eq!(fod.changes[0].frame, 2);
    assert_eq!(fod.changes[0].left, 10.0);
    assert_eq!(fod.changes[0].right, 30.0);
    assert_eq!(fod.changes[1].frame, 4);
    assert_eq!(fod.changes[1].left, 12.0);
    assert_eq!(fod.changes[1].right, 32.0);
}

#[test]
fn ice_climbers_followers_use_nana_shade_and_previous_positions() {
    let mut frames = BTreeMap::new();
    let mut main = post();
    main.position_x = Some(-5.0);
    let mut follower = post();
    follower.position_x = Some(5.0);
    let mut f = frame(-1, vec![(0, main)]);
    f.followers.insert(
        0,
        PlayerFrame {
            pre: None,
            post: Some(follower),
        },
    );
    frames.insert(-1, f);

    let mut main = post();
    main.position_x = Some(0.0);
    main.action_state_id = Some(ACTION_NAMES.iter().position(|n| *n == "Run").unwrap() as i32);
    let mut follower = post();
    follower.position_x = Some(8.0);
    let mut f = frame(0, vec![(0, main)]);
    f.followers.insert(
        0,
        PlayerFrame {
            pre: None,
            post: Some(follower),
        },
    );
    frames.insert(0, f);

    let settings = Settings {
        stage_id: Some(31),
        is_teams: false,
        players: vec![PlayerSetting {
            player_index: Some(0),
            character_id: Some(14),
            display_name: Some("ICs".to_string()),
            ..Default::default()
        }],
    };
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions {
            from_frame: Some(0),
            ..Default::default()
        },
    )
    .unwrap();
    let player = &model.players[0];
    assert_eq!(player.character, "Ice Climbers");
    assert_eq!(player.color, "#B91C1C");
    let follower = player.follower.as_ref().unwrap();
    assert_eq!(follower.internal_id, Some(11));
    assert_eq!(follower.color, "#DC2626");
    assert_eq!(follower.samples[0].frame, 0);
    assert_eq!(follower.samples[0].prev_x, 5.0);
}

#[test]
fn tracks_projectile_items_and_clips_to_window() {
    let item = |frame_number: i32,
                type_id: i32,
                x: f64,
                y: f64,
                facing: f64,
                instance: i64,
                spawn: i64| ItemUpdate {
        frame: Some(frame_number),
        type_id: Some(type_id),
        state: Some(0),
        facing_direction: Some(facing),
        position_x: Some(x),
        position_y: Some(y),
        velocity_x: Some(2.0),
        velocity_y: Some(0.0),
        owner: Some(1),
        instance_id: Some(instance),
        spawn_id: Some(spawn),
        ..Default::default()
    };
    let mut frames = BTreeMap::new();
    let mut f = frame(0, vec![(0, post())]);
    f.items.push(item(0, 54, 10.0, 5.0, 1.0, 7, 2));
    frames.insert(0, f);
    let mut f = frame(1, vec![(0, post())]);
    f.items.push(item(1, 54, 20.0, 5.0, 1.0, 7, 2));
    frames.insert(1, f);
    frames.insert(2, frame(2, vec![(0, post())]));
    frames.insert(3, frame(3, vec![(0, post())]));
    let mut f = frame(4, vec![(0, post())]);
    f.items.push(item(4, 49, -5.0, 2.0, -1.0, 8, 3));
    frames.insert(4, f);

    let settings = single_settings(31, 2);
    let model = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .unwrap();
    assert_eq!(model.items.len(), 2);
    let laser = model.items.iter().find(|item| item.type_id == 54).unwrap();
    let pill = model.items.iter().find(|item| item.type_id == 49).unwrap();
    assert_eq!(laser.instance_id, Some(7));
    assert_eq!(
        laser
            .samples
            .iter()
            .map(|s| (s.frame, s.x))
            .collect::<Vec<_>>(),
        vec![(0, 10.0), (1, 20.0)]
    );
    assert_eq!(pill.samples.len(), 1);
    assert_eq!(pill.samples[0].x, -5.0);

    let clipped = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions {
            from_frame: Some(1),
            to_frame: Some(2),
        },
    )
    .unwrap();
    assert_eq!(clipped.items.len(), 1);
    assert_eq!(clipped.items[0].type_id, 54);
    assert_eq!(clipped.items[0].samples[0].frame, 1);
    assert_eq!(clipped.items[0].samples[0].x, 20.0);
}

#[test]
fn useful_errors_and_formatting() {
    let empty = BTreeMap::new();
    let error = build_match_model(None, None, &empty, None, &ModelOptions::default())
        .err()
        .unwrap();
    assert!(error.to_lowercase().contains("settings"));

    let settings = settings_two();
    let error = build_match_model(
        Some(&settings),
        None,
        &empty,
        None,
        &ModelOptions::default(),
    )
    .err()
    .unwrap();
    assert!(error.to_lowercase().contains("frame data"));

    let mut frames = BTreeMap::new();
    frames.insert(0, frame(0, vec![(0, post())]));
    let error = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions {
            from_frame: Some(10),
            to_frame: Some(20),
        },
    )
    .err()
    .unwrap();
    assert!(error.to_lowercase().contains("outside the replay"));

    assert_eq!(format_clock(0.0), "0:00");
    assert_eq!(format_clock(61.4), "1:01");
    assert_eq!(format_clock(181.25), "3:01");
    assert_eq!(format_percent(Some(0.0)), "0%");
    assert_eq!(format_percent(Some(57.11000061035156)), "57.1%");
    assert_eq!(format_percent(Some(32.470001220703125)), "32.5%");
    assert_eq!(format_percent(None), "—");
}

#[test]
fn rejects_excessive_frame_span_without_overflow() {
    let settings = single_settings(8, 2); // Yoshi's Story
    let mut frames = BTreeMap::new();
    frames.insert(-1_000_000_000, frame(-1_000_000_000, vec![(0, post())]));
    frames.insert(1_500_000_000, frame(1_500_000_000, vec![(0, post())]));
    let error = build_match_model(
        Some(&settings),
        None,
        &frames,
        None,
        &ModelOptions::default(),
    )
    .err()
    .unwrap();
    assert!(error.to_lowercase().contains("frame span"));
}
