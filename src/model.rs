//! Normalise Slippi settings + frame data into the model consumed by the SVG renderer.

use crate::characters::{character_name, color_scheme_for};
use crate::slp::{
    Frame, GameEnd, Metadata, PlayerSetting, PostFrame, PreFrame, Settings, StageEvent,
};
use crate::stages::{
    get_stage, Stage, StageDynamic, FOD_INITIAL_LEFT_HEIGHT, FOD_INITIAL_RIGHT_HEIGHT,
};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Default)]
pub struct ModelOptions {
    pub from_frame: Option<i64>,
    pub to_frame: Option<i64>,
}

/// Maximum supported frame span (100 minutes at 60 fps) to guard against
/// crafted replays with extreme frame gaps.
pub const MAX_FRAME_SPAN: i64 = 360_000;

/// Number of 60 fps frames over which a dead fighter fades to transparent.
const DEATH_FADE_FRAMES: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HurtboxState {
    Vulnerable,
    Invulnerable,
    Intangible,
}

#[derive(Debug, Clone)]
pub struct ActionStart {
    pub facing: i32,
    pub trigger: Option<f64>,
    pub joystick_x: f64,
    pub joystick_y: f64,
    pub l_cancel_missed: bool,
}

#[derive(Debug, Clone)]
pub struct Sample {
    pub frame: i32,
    pub x: f64,
    pub y: f64,
    pub prev_x: f64,
    pub prev_y: f64,
    /// Player-group opacity: fades during death states, stays 0 while dead,
    /// and restores to 1 on Rebirth/RebirthWait.
    pub opacity: f64,
    /// True while holding a charged smash attack (AttackS4*/AttackHi4/AttackLw4
    /// with a paused action-state counter).
    pub is_charging_smash: bool,
    pub facing: i32,
    pub state_id: i32,
    pub state_frame: f64,
    pub stocks: Option<i32>,
    pub percent: Option<f64>,
    pub shield: f64,
    pub trigger: Option<f64>,
    pub joystick_x: f64,
    pub joystick_y: f64,
    pub hurtbox_collision_state: HurtboxState,
    pub l_cancel_missed: bool,
    pub start_facing: i32,
    pub start_trigger: Option<f64>,
    pub start_joystick_x: f64,
    pub start_joystick_y: f64,
    pub start_l_cancel_missed: bool,
}

#[derive(Debug, Clone)]
pub struct StockLoss {
    pub frame: i32,
    pub x: f64,
    pub y: f64,
    pub lost: i32,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct FollowerModel {
    pub player_index: i32,
    pub character_id: i32,
    pub internal_id: Option<usize>,
    pub samples: Vec<Sample>,
    pub final_stocks: i32,
    pub final_percent: Option<f64>,
    pub color_key: &'static str,
    pub color: &'static str,
}

#[derive(Debug, Clone)]
pub struct PlayerModel {
    pub player_index: i32,
    pub order: usize,
    pub port: i32,
    pub character_id: i32,
    pub character: String,
    pub name: String,
    pub connect_code: Option<String>,
    pub team_id: Option<i32>,
    pub team_shade: i32,
    pub is_teams: bool,
    pub start_stocks: i32,
    pub final_stocks: i32,
    pub final_percent: Option<f64>,
    pub color_key: &'static str,
    pub color: &'static str,
    pub samples: Vec<Sample>,
    pub stock_losses: Vec<StockLoss>,
    pub follower: Option<FollowerModel>,
}

#[derive(Debug, Clone)]
pub struct FodChange {
    pub frame: i32,
    pub left: f64,
    pub right: f64,
}

#[derive(Debug, Clone)]
pub struct FodPlatforms {
    pub initial_left: f64,
    pub initial_right: f64,
    pub changes: Vec<FodChange>,
}

#[derive(Debug, Clone)]
pub struct ItemSample {
    pub frame: i32,
    pub x: f64,
    pub y: f64,
    pub state: Option<i32>,
    pub facing: i32,
    pub velocity_x: Option<f64>,
    pub velocity_y: Option<f64>,
    pub owner: Option<i32>,
    pub missile_type: Option<i32>,
    pub charge_power: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct ItemTrack {
    pub instance_id: Option<i64>,
    pub spawn_id: Option<i64>,
    pub type_id: i32,
    pub samples: Vec<ItemSample>,
    pub first_frame: i32,
    pub last_frame: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct CameraSample {
    pub frame: i32,
    pub cx: f64,
    pub cy: f64,
    pub scale: f64,
}

pub struct MatchModel {
    pub source: Option<String>,
    pub hash: Option<String>,
    pub stage: &'static Stage,
    pub stage_id: i32,
    pub is_teams: bool,
    pub start_at: Option<String>,
    pub played_on: Option<String>,
    pub first_frame: i32,
    pub last_frame: i32,
    pub frame_count: i32,
    pub duration_seconds: f64,
    pub game_end: Option<GameEnd>,
    pub fod_platforms: Option<FodPlatforms>,
    pub camera_samples: Vec<CameraSample>,
    pub items: Vec<ItemTrack>,
    pub players: Vec<PlayerModel>,
}

fn frame_entries(frames: &BTreeMap<i32, Frame>) -> Vec<(i32, &Frame)> {
    let mut entries: Vec<(i32, &Frame)> = frames
        .iter()
        .map(|(key, frame)| (frame.frame.unwrap_or(*key), frame))
        .collect();
    entries.sort_by_key(|(frame, _)| *frame);
    entries
}

struct ConfiguredPlayer {
    player_index: i32,
    source: PlayerSetting,
}

fn configured_players(
    settings: &Settings,
    frame_entries: &[(i32, &Frame)],
) -> Vec<ConfiguredPlayer> {
    let mut result: Vec<ConfiguredPlayer> = settings
        .players
        .iter()
        .filter_map(|player| {
            let player_index = player.player_index?;
            Some(ConfiguredPlayer {
                player_index,
                source: player.clone(),
            })
        })
        .collect();

    let known: HashSet<i32> = result.iter().map(|entry| entry.player_index).collect();
    let mut discovered = HashSet::new();
    for (_, frame) in frame_entries {
        for slot in frame.players.values() {
            if let Some(post) = slot.post.as_ref() {
                if let Some(index) = post.player_index {
                    if !known.contains(&index) && !discovered.contains(&index) {
                        discovered.insert(index);
                        result.push(ConfiguredPlayer {
                            player_index: index,
                            source: PlayerSetting {
                                player_index: Some(index),
                                ..Default::default()
                            },
                        });
                    }
                }
            }
        }
    }

    result.retain(|entry| entry.source.character_id.map_or(true, |id| id >= 0));
    result.sort_by_key(|entry| entry.player_index);
    result
}

fn actor_info(
    player_index: i32,
    order: usize,
    source: &PlayerSetting,
    is_teams: bool,
) -> PlayerModel {
    let character_id = source.character_id.unwrap_or(-1);
    let character = if character_id >= 0 {
        character_name(character_id)
    } else {
        "Unknown".to_string()
    };
    let name = if let Some(name) = source.display_name.as_deref().filter(|s| !s.is_empty()) {
        name.to_string()
    } else if let Some(name) = source.nametag.as_deref().filter(|s| !s.is_empty()) {
        name.to_string()
    } else if source.type_id == Some(1) || source.cpu_level.map(|level| level > 0).unwrap_or(false)
    {
        format!("CPU {}", player_index + 1)
    } else {
        format!("Player {}", player_index + 1)
    };
    PlayerModel {
        player_index,
        order,
        port: source.port.unwrap_or(player_index + 1),
        character_id,
        character,
        name,
        connect_code: source.connect_code.clone().filter(|code| !code.is_empty()),
        team_id: source.team_id,
        team_shade: source.team_shade.unwrap_or(0),
        is_teams,
        start_stocks: source.start_stocks.unwrap_or(4),
        final_stocks: 0,
        final_percent: None,
        color_key: "",
        color: "",
        samples: Vec::new(),
        stock_losses: Vec::new(),
        follower: None,
    }
}

fn normalize_hurtbox(value: Option<i32>) -> HurtboxState {
    match value {
        Some(1) => HurtboxState::Invulnerable,
        Some(v) if v > 0 => HurtboxState::Intangible,
        _ => HurtboxState::Vulnerable,
    }
}

struct Tracker {
    state_id: i32,
    counter: Option<f64>,
    state_frame: f64,
    frame: i32,
    start: ActionStart,
}

struct DraftSample {
    x: Option<f64>,
    y: Option<f64>,
    prev_x: Option<f64>,
    prev_y: Option<f64>,
    opacity: f64,
    is_charging_smash: bool,
    facing: i32,
    state_id: i32,
    state_frame: f64,
    stocks: Option<i32>,
    percent: Option<f64>,
    shield: f64,
    trigger: Option<f64>,
    joystick_x: f64,
    joystick_y: f64,
    hurtbox_collision_state: HurtboxState,
    l_cancel_missed: bool,
    start_facing: i32,
    start_trigger: Option<f64>,
    start_joystick_x: f64,
    start_joystick_y: f64,
    start_l_cancel_missed: bool,
}

fn finite(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite())
}

fn build_sample(
    post: &PostFrame,
    pre: Option<&PreFrame>,
    frame_number: i32,
    tracker: Option<&Tracker>,
    previous_position: Option<(f64, f64)>,
) -> (DraftSample, Tracker) {
    let state_id = post.action_state_id.unwrap_or(-1);
    let counter = finite(post.action_state_counter);
    let facing = if post.facing_direction.map(|v| v < 0.0).unwrap_or(false) {
        -1
    } else {
        1
    };
    let trigger_raw = finite(pre.and_then(|p| p.trigger));
    let joystick_x = finite(pre.and_then(|p| p.joystick_x)).unwrap_or(0.0);
    let joystick_y = finite(pre.and_then(|p| p.joystick_y)).unwrap_or(0.0);
    let l_cancel_missed = post.l_cancel_status == Some(2);

    let new_action = tracker
        .map(|t| {
            t.state_id != state_id
                || (counter.is_some()
                    && t.counter.is_some()
                    && counter.unwrap() < t.counter.unwrap())
        })
        .unwrap_or(true);
    let start = if new_action || tracker.is_none() {
        ActionStart {
            facing,
            trigger: trigger_raw,
            joystick_x,
            joystick_y,
            l_cancel_missed,
        }
    } else {
        tracker.unwrap().start.clone()
    };

    let same_state = tracker.map(|t| t.state_id == state_id).unwrap_or(false);
    let delta = tracker
        .map(|t| (frame_number as i64 - t.frame as i64).max(1) as f64)
        .unwrap_or(0.0);
    let state_frame = if let Some(counter) = counter {
        if counter >= 0.0 {
            counter
        } else if same_state {
            tracker.unwrap().state_frame + delta
        } else {
            0.0
        }
    } else if same_state {
        tracker.unwrap().state_frame + delta
    } else {
        0.0
    };

    let next_tracker = Tracker {
        state_id,
        counter,
        state_frame,
        frame: frame_number,
        start: start.clone(),
    };

    let x = finite(post.position_x);
    let y = finite(post.position_y);
    let prev_x = previous_position.map(|p| p.0).or(x);
    let prev_y = previous_position.map(|p| p.1).or(y);

    let draft = DraftSample {
        x,
        y,
        prev_x,
        prev_y,
        opacity: 1.0,
        is_charging_smash: false,
        facing,
        state_id,
        state_frame: state_frame.max(0.0),
        stocks: post.stocks_remaining,
        percent: finite(post.percent),
        shield: finite(post.shield_size).unwrap_or(0.0),
        trigger: trigger_raw,
        joystick_x,
        joystick_y,
        hurtbox_collision_state: normalize_hurtbox(post.hurtbox_collision_state),
        l_cancel_missed,
        start_facing: start.facing,
        start_trigger: start.trigger,
        start_joystick_x: start.joystick_x,
        start_joystick_y: start.joystick_y,
        start_l_cancel_missed: start.l_cancel_missed,
    };
    (draft, next_tracker)
}

fn draft_to_sample(draft: DraftSample, frame: i32, x: f64, y: f64) -> Sample {
    Sample {
        frame,
        x,
        y,
        prev_x: draft.prev_x.unwrap_or(x),
        prev_y: draft.prev_y.unwrap_or(y),
        opacity: draft.opacity,
        is_charging_smash: draft.is_charging_smash,
        facing: draft.facing,
        state_id: draft.state_id,
        state_frame: draft.state_frame,
        stocks: draft.stocks,
        percent: draft.percent,
        shield: draft.shield,
        trigger: draft.trigger,
        joystick_x: draft.joystick_x,
        joystick_y: draft.joystick_y,
        hurtbox_collision_state: draft.hurtbox_collision_state,
        l_cancel_missed: draft.l_cancel_missed,
        start_facing: draft.start_facing,
        start_trigger: draft.start_trigger,
        start_joystick_x: draft.start_joystick_x,
        start_joystick_y: draft.start_joystick_y,
        start_l_cancel_missed: draft.start_l_cancel_missed,
    }
}

fn apply_fod_stage_events(left: &mut f64, right: &mut f64, events: &[StageEvent]) {
    for event in events {
        let Some(height) = finite(event.height) else {
            continue;
        };
        match event.platform {
            Some(1) => *left = height,
            Some(0) | None => *right = height,
            _ => {}
        }
    }
}

fn fod_platform_timeline(
    entries: &[(i32, &Frame)],
    first_frame: i32,
    last_frame: i32,
) -> FodPlatforms {
    let mut left = FOD_INITIAL_LEFT_HEIGHT;
    let mut right = FOD_INITIAL_RIGHT_HEIGHT;
    for (frame_number, frame) in entries {
        if *frame_number >= first_frame {
            break;
        }
        apply_fod_stage_events(&mut left, &mut right, &frame.stage_events);
    }
    let mut changes = vec![FodChange {
        frame: first_frame,
        left,
        right,
    }];
    for (frame_number, frame) in entries {
        if *frame_number < first_frame {
            continue;
        }
        if *frame_number > last_frame {
            break;
        }
        let (mut next_left, mut next_right) = (left, right);
        apply_fod_stage_events(&mut next_left, &mut next_right, &frame.stage_events);
        if next_left == left && next_right == right {
            continue;
        }
        left = next_left;
        right = next_right;
        if let Some(previous) = changes.last_mut() {
            if previous.frame == *frame_number {
                previous.left = left;
                previous.right = right;
                continue;
            }
        }
        changes.push(FodChange {
            frame: *frame_number,
            left,
            right,
        });
    }
    FodPlatforms {
        initial_left: FOD_INITIAL_LEFT_HEIGHT,
        initial_right: FOD_INITIAL_RIGHT_HEIGHT,
        changes,
    }
}

fn item_tracks(entries: &[(i32, &Frame)], first_frame: i32, last_frame: i32) -> Vec<ItemTrack> {
    let mut tracks: HashMap<
        (Option<i64>, Option<i64>, i32),
        (Option<i64>, Option<i64>, i32, Vec<ItemSample>),
    > = HashMap::new();
    let mut order: Vec<(Option<i64>, Option<i64>, i32)> = Vec::new();

    for (frame_number, frame) in entries {
        for item in &frame.items {
            let Some(type_id) = item.type_id else {
                continue;
            };
            let Some(x) = finite(item.position_x) else {
                continue;
            };
            let Some(y) = finite(item.position_y) else {
                continue;
            };
            let instance_id = item.instance_id;
            let spawn_id = item.spawn_id;
            let key = (instance_id, spawn_id, type_id);
            let entry = tracks.entry(key).or_insert_with(|| {
                order.push(key);
                (instance_id, spawn_id, type_id, Vec::new())
            });
            let facing = if finite(item.facing_direction)
                .map(|v| v < 0.0)
                .unwrap_or(false)
            {
                -1
            } else {
                1
            };
            entry.3.push(ItemSample {
                frame: *frame_number,
                x,
                y,
                state: item.state,
                facing,
                velocity_x: finite(item.velocity_x),
                velocity_y: finite(item.velocity_y),
                owner: item.owner,
                missile_type: item.missile_type,
                charge_power: item.charge_power,
            });
        }
    }

    let mut result = Vec::new();
    for key in order {
        let Some((instance_id, spawn_id, type_id, mut samples)) = tracks.remove(&key) else {
            continue;
        };
        samples.sort_by_key(|sample| sample.frame);
        let mut deduped: Vec<ItemSample> = Vec::new();
        for sample in samples {
            if let Some(last) = deduped.last_mut() {
                if last.frame == sample.frame {
                    *last = sample;
                    continue;
                }
            }
            deduped.push(sample);
        }
        let before: Vec<ItemSample> = deduped
            .iter()
            .filter(|sample| sample.frame <= first_frame)
            .cloned()
            .collect();
        let mut visible: Vec<ItemSample> = deduped
            .iter()
            .filter(|sample| sample.frame >= first_frame && sample.frame <= last_frame)
            .cloned()
            .collect();
        if visible.is_empty() {
            continue;
        }
        if let Some(last_before) = before.last() {
            if visible[0].frame > first_frame {
                let mut prepended = last_before.clone();
                prepended.frame = first_frame;
                visible.insert(0, prepended);
            }
        }
        if visible.is_empty() {
            continue;
        }
        let first = visible[0].frame;
        let last = visible[visible.len() - 1].frame;
        result.push(ItemTrack {
            instance_id,
            spawn_id,
            type_id,
            samples: visible,
            first_frame: first,
            last_frame: last,
        });
    }
    result.sort_by(|a, b| {
        a.first_frame
            .cmp(&b.first_frame)
            .then_with(|| a.type_id.cmp(&b.type_id))
    });
    result
}

fn compute_camera_samples(
    entries: &[(i32, &Frame)],
    active_player_indexes: &[i32],
    first_frame: i32,
    last_frame: i32,
) -> Vec<CameraSample> {
    let mut samples = Vec::new();
    let mut center_x: Option<f64> = None;
    let mut center_y: Option<f64> = None;
    let mut scale: Option<f64> = None;
    let padding = 25.0;
    let minimum_range = 100.0;
    let follow_speed = 0.04;

    for (frame_number, frame) in entries {
        let mut points: Vec<(f64, f64)> = Vec::new();
        for index in active_player_indexes {
            let Some(post) = frame.players.get(index).and_then(|slot| slot.post.as_ref()) else {
                continue;
            };
            // Do not let KO'd players drag the follow camera toward their
            // off-screen/death positions.
            if matches!(post.action_state_id, Some(0..=10)) {
                continue;
            }
            if let (Some(x), Some(y)) = (finite(post.position_x), finite(post.position_y)) {
                points.push((x, y));
            }
        }
        if !points.is_empty() {
            let x_min = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min) - padding;
            let x_max = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max) + padding;
            let y_min = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min) - padding;
            let y_max = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max) + padding;
            let new_center_x = (x_min + x_max) / 2.0;
            let new_center_y = (y_min + y_max) / 2.0;
            let x_range = (x_max - x_min).max(minimum_range);
            let y_range = (y_max - y_min).max(minimum_range);
            let target_scale = (640.0 / x_range).min(480.0 / y_range);
            if center_x.is_none() {
                center_x = Some(new_center_x);
                center_y = Some(new_center_y);
                scale = Some(5.0 + (target_scale - 5.0) * follow_speed);
            } else {
                center_x =
                    Some(center_x.unwrap() + (new_center_x - center_x.unwrap()) * follow_speed);
                center_y =
                    Some(center_y.unwrap() + (new_center_y - center_y.unwrap()) * follow_speed);
                scale = Some(scale.unwrap() + (target_scale - scale.unwrap()) * follow_speed);
            }
        }
        if *frame_number >= first_frame && *frame_number <= last_frame {
            samples.push(CameraSample {
                frame: *frame_number,
                cx: center_x.unwrap_or(0.0),
                cy: center_y.unwrap_or(0.0),
                scale: scale.unwrap_or(5.0),
            });
        }
    }
    samples
}

/// Chargeable smash attack action states.
fn is_smash_attack_state(state_id: i32) -> bool {
    matches!(state_id, 58..=64)
}

fn charging_smash_frames(
    entries: &[(i32, &Frame)],
    player_index: i32,
    follower: bool,
) -> HashSet<i32> {
    let mut result = HashSet::new();
    let mut run_key: Option<(i32, f64)> = None;
    let mut run_frames: Vec<i32> = Vec::new();
    let mut flush = |run_key: &mut Option<(i32, f64)>, run_frames: &mut Vec<i32>| {
        if let Some((state_id, _)) = *run_key {
            if run_frames.len() >= 2 && is_smash_attack_state(state_id) {
                result.extend(run_frames.iter().copied());
            }
        }
        *run_key = None;
        run_frames.clear();
    };
    for (frame_number, frame) in entries {
        let slot = if follower {
            frame.followers.get(&player_index)
        } else {
            frame.players.get(&player_index)
        };
        let Some(post) = slot.and_then(|slot| slot.post.as_ref()) else {
            flush(&mut run_key, &mut run_frames);
            continue;
        };
        let state_id = post.action_state_id.unwrap_or(-1);
        let counter = finite(post.action_state_counter);
        if is_smash_attack_state(state_id) {
            if let Some(counter) = counter {
                let key = (state_id, counter);
                if run_key == Some(key) {
                    run_frames.push(*frame_number);
                } else {
                    flush(&mut run_key, &mut run_frames);
                    run_key = Some(key);
                    run_frames.push(*frame_number);
                }
            } else {
                flush(&mut run_key, &mut run_frames);
            }
        } else {
            flush(&mut run_key, &mut run_frames);
        }
    }
    flush(&mut run_key, &mut run_frames);
    result
}

fn death_opacity(
    state_id: i32,
    key: (i32, bool),
    frame_number: i32,
    progress: &mut HashMap<(i32, bool), (i32, f64)>,
) -> f64 {
    // Melee's DeadDown..DeadUpFallHitCameraIce states (0..=10) are death
    // animations; Rebirth (12) and RebirthWait (13) return the fighter on the
    // angel platform and make it visible again.
    if !(0..=10).contains(&state_id) {
        progress.remove(&key);
        return 1.0;
    }
    let elapsed = match progress.get(&key).copied() {
        Some((previous_frame, previous_elapsed)) => {
            previous_elapsed + (frame_number as i64 - previous_frame as i64).max(1) as f64
        }
        None => 0.0,
    };
    progress.insert(key, (frame_number, elapsed));
    (1.0 - elapsed / DEATH_FADE_FRAMES).max(0.0)
}

/// Normalise Slippi settings + frame data into the model consumed by the SVG renderer.
pub fn build_match_model(
    settings: Option<&Settings>,
    metadata: Option<&Metadata>,
    frames: &BTreeMap<i32, Frame>,
    game_end: Option<&GameEnd>,
    options: &ModelOptions,
) -> Result<MatchModel, String> {
    let settings = settings.ok_or_else(|| "Replay has no readable game settings.".to_string())?;
    let entries = frame_entries(frames);
    if entries.is_empty() {
        return Err("Replay has no readable frame data.".to_string());
    }

    let stage_id = settings.stage_id;
    let stage = get_stage(stage_id)?;

    let available_first = entries[0].0;
    let available_last = entries[entries.len() - 1].0;
    let mut first_frame: i64 = options.from_frame.unwrap_or(available_first as i64);
    let mut last_frame: i64 = options.to_frame.unwrap_or(available_last as i64);
    first_frame = first_frame.max(available_first as i64);
    last_frame = last_frame.min(available_last as i64);
    if first_frame > last_frame {
        let raw_first = options.from_frame.unwrap_or(first_frame);
        let raw_last = options.to_frame.unwrap_or(last_frame);
        return Err(format!(
            "Frame range {raw_first}..{raw_last} is outside the replay ({available_first}..{available_last})."
        ));
    }
    let first_frame = first_frame as i32;
    let last_frame = last_frame as i32;
    let span_frames = (last_frame as i64 - first_frame as i64).max(0);
    if span_frames > MAX_FRAME_SPAN {
        return Err(format!(
            "Frame span {span_frames} exceeds maximum supported span ({MAX_FRAME_SPAN})."
        ));
    }

    let configured = configured_players(settings, &entries);
    let is_teams = settings.is_teams;
    let mut players: Vec<PlayerModel> = configured
        .iter()
        .enumerate()
        .map(|(order, entry)| actor_info(entry.player_index, order, &entry.source, is_teams))
        .collect();

    let main_charging: HashMap<i32, HashSet<i32>> = players
        .iter()
        .map(|player| {
            (
                player.player_index,
                charging_smash_frames(&entries, player.player_index, false),
            )
        })
        .collect();
    let follower_charging: HashMap<i32, HashSet<i32>> = players
        .iter()
        .map(|player| {
            (
                player.player_index,
                charging_smash_frames(&entries, player.player_index, true),
            )
        })
        .collect();

    let mut trackers: HashMap<(i32, bool), Tracker> = HashMap::new();
    let mut last_stocks: HashMap<i32, i32> = HashMap::new();
    let mut last_positions: HashMap<(i32, bool), (f64, f64)> = HashMap::new();
    let mut death_progress: HashMap<(i32, bool), (i32, f64)> = HashMap::new();
    let mut follower_samples: HashMap<i32, Vec<Sample>> = HashMap::new();

    for (frame_number, frame) in &entries {
        let frame_number = *frame_number;
        for player in players.iter_mut() {
            let player_index = player.player_index;
            let post = frame
                .players
                .get(&player_index)
                .and_then(|slot| slot.post.as_ref());
            let follower_post = frame
                .followers
                .get(&player_index)
                .and_then(|slot| slot.post.as_ref());

            if let Some(post) = post {
                let pre = frame
                    .players
                    .get(&player_index)
                    .and_then(|slot| slot.pre.as_ref());
                let key = (player_index, false);
                let previous_position = last_positions.get(&key).copied();
                let (mut draft, next_tracker) = build_sample(
                    post,
                    pre,
                    frame_number,
                    trackers.get(&key),
                    previous_position,
                );
                draft.opacity =
                    death_opacity(draft.state_id, key, frame_number, &mut death_progress);
                draft.is_charging_smash = main_charging
                    .get(&player_index)
                    .map(|frames| frames.contains(&frame_number))
                    .unwrap_or(false);
                let x = draft.x;
                let y = draft.y;
                trackers.insert(key, next_tracker);
                if let (Some(x), Some(y)) = (x, y) {
                    last_positions.insert(key, (x, y));
                    if let Some(stocks) = draft.stocks {
                        if let Some(before) = last_stocks.get(&player_index).copied() {
                            if stocks < before
                                && frame_number >= first_frame
                                && frame_number <= last_frame
                            {
                                player.stock_losses.push(StockLoss {
                                    frame: frame_number,
                                    x,
                                    y,
                                    lost: before - stocks,
                                    percent: draft.percent,
                                });
                            }
                        }
                        last_stocks.insert(player_index, stocks);
                    }
                    if frame_number >= first_frame && frame_number <= last_frame {
                        player
                            .samples
                            .push(draft_to_sample(draft, frame_number, x, y));
                    }
                }
            }

            if let Some(follower_post) = follower_post {
                let pre = frame
                    .followers
                    .get(&player_index)
                    .and_then(|slot| slot.pre.as_ref());
                let key = (player_index, true);
                let previous_position = last_positions.get(&key).copied();
                let (mut draft, next_tracker) = build_sample(
                    follower_post,
                    pre,
                    frame_number,
                    trackers.get(&key),
                    previous_position,
                );
                draft.opacity =
                    death_opacity(draft.state_id, key, frame_number, &mut death_progress);
                draft.is_charging_smash = follower_charging
                    .get(&player_index)
                    .map(|frames| frames.contains(&frame_number))
                    .unwrap_or(false);
                let x = draft.x;
                let y = draft.y;
                trackers.insert(key, next_tracker);
                if let (Some(x), Some(y)) = (x, y) {
                    last_positions.insert(key, (x, y));
                    if frame_number >= first_frame && frame_number <= last_frame {
                        follower_samples
                            .entry(player_index)
                            .or_default()
                            .push(draft_to_sample(draft, frame_number, x, y));
                    }
                }
            }
        }
    }

    let mut active_players: Vec<PlayerModel> = players
        .into_iter()
        .filter(|player| !player.samples.is_empty())
        .collect();
    if active_players.is_empty() {
        return Err("Replay has no player positions in the selected frame range.".to_string());
    }

    for (index, player) in active_players.iter_mut().enumerate() {
        player.order = index;
        let first = player.samples.first().unwrap().clone();
        let last = player.samples.last().unwrap().clone();
        player.final_stocks = last.stocks.unwrap_or(player.start_stocks);
        player.final_percent = last.percent;
        if player.start_stocks < player.final_stocks {
            player.start_stocks = player.final_stocks;
        }
        if let Some(first_stocks) = first.stocks {
            player.start_stocks = player.start_stocks.max(first_stocks);
        }
        if player.start_stocks < 1 {
            player.start_stocks = 1.max(first.stocks.unwrap_or(1));
        }

        if let Some(samples) = follower_samples.remove(&player.player_index) {
            if !samples.is_empty() {
                let nana_scheme = color_scheme_for(
                    player.player_index,
                    player.is_teams,
                    player.team_id,
                    player.team_shade,
                    true,
                );
                player.follower = Some(FollowerModel {
                    player_index: player.player_index,
                    character_id: player.character_id,
                    internal_id: if player.character_id == 14 {
                        Some(11)
                    } else {
                        None
                    },
                    samples,
                    final_stocks: player.final_stocks,
                    final_percent: player.final_percent,
                    color_key: nana_scheme.key,
                    color: nana_scheme.light,
                });
            }
        }
        let scheme = color_scheme_for(
            player.player_index,
            player.is_teams,
            player.team_id,
            player.team_shade,
            false,
        );
        player.color_key = scheme.key;
        player.color = scheme.light;
    }

    let span_frames = (last_frame as i64 - first_frame as i64).max(0);
    let duration_seconds = (span_frames as f64 / 60.0).max(1.0 / 60.0);
    let fod_platforms = if stage.dynamic == Some(StageDynamic::Fod) {
        Some(fod_platform_timeline(&entries, first_frame, last_frame))
    } else {
        None
    };
    let active_indexes: Vec<i32> = active_players.iter().map(|p| p.player_index).collect();
    let camera_samples = compute_camera_samples(&entries, &active_indexes, first_frame, last_frame);
    let items = item_tracks(&entries, first_frame, last_frame);

    Ok(MatchModel {
        source: None,
        hash: None,
        stage,
        stage_id: stage_id.unwrap_or(-1),
        is_teams,
        start_at: metadata.and_then(|m| m.start_at.clone()),
        played_on: metadata.and_then(|m| m.played_on.clone()),
        first_frame,
        last_frame,
        frame_count: (span_frames + 1) as i32,
        duration_seconds,
        game_end: game_end.cloned(),
        fod_platforms,
        camera_samples,
        items,
        players: active_players,
    })
}
