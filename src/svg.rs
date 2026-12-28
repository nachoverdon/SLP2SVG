//! Render a normalized match model as a self-contained animated SVG (SMIL +
//! CSS only, no scripts, no external resources, transparent background).

use crate::action_states::action_name;
use crate::characters::internal_character_id;
use crate::items::item_shape;
use crate::model::{FodChange, HurtboxState, ItemTrack, MatchModel, PlayerModel, Sample};
use crate::slippilab_assets::{load_character_pack, LabPack, MISSING};
use crate::stages::{
    randall_points, StageDynamic, FOD_HEIGHT_COEFFICIENT, FOD_INITIAL_LEFT_HEIGHT,
    FOD_INITIAL_RIGHT_HEIGHT,
};
use crate::util::{escape_xml, fixed, fmt, fmt_time, format_clock, percent_value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

const VIEW_W: f64 = 730.0;
const VIEW_H: f64 = 600.0;
const DEFAULT_WIDTH: i32 = 900;
const STAGE_PADDING: f64 = 20.0;
const LOOP_HOLD_SECONDS: f64 = 3.0;
/// Extra multiplier on top of the SlippiLab follow-camera scale. The follow
/// camera already frames the players; 1.0 matches the reference viewer.
const CAMERA_ZOOM: f64 = 1.0;
const CAMERA_KEYFRAME_STEP: i32 = 4;

const MAG_RADIUS: f64 = 30.0;
const MAG_CLIP_RADIUS: f64 = 27.0;
const MAG_ZOOM: f64 = 2.7;
const MAG_VERTICAL_OFFSET: f64 = 22.7;
const MAG_EDGE_X: f64 = 50.0;
const MAG_EDGE_TOP: f64 = 50.0;
const MAG_EDGE_BOTTOM: f64 = VIEW_H - 80.0;
const MAG_POSITION_STEP: i32 = 4;

const FALLBACK_PATH: &str =
    "M490 610 L482 565 L465 520 C460 480 475 430 500 415 C525 430 540 480 535 520 L518 565 L510 610 Z";

fn fallback_pack() -> Arc<LabPack> {
    static FALLBACK: OnceLock<Arc<LabPack>> = OnceLock::new();
    FALLBACK
        .get_or_init(|| {
            Arc::new(LabPack {
                version: 1,
                scale: 1.0,
                shield_offset: [0.0, 8.0],
                shield_size: 10.0,
                action_map: Vec::new(),
                animations: Vec::new(),
            })
        })
        .clone()
}

#[derive(Debug, Clone, Default)]
pub struct RenderOptions {
    pub width: Option<i32>,
    pub height: Option<i32>,
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

fn duration_string(duration: f64) -> String {
    let value = if duration.is_finite() && duration != 0.0 {
        duration.max(1.0 / 60.0)
    } else {
        1.0 / 60.0
    };
    format!("{:.3}s", value)
}

fn frame_time(frame: i32, first_frame: i32, last_frame: i32) -> f64 {
    if last_frame <= first_frame {
        return 0.0;
    }
    clamp(
        (frame as i64 - first_frame as i64) as f64 / (last_frame as i64 - first_frame as i64) as f64,
        0.0,
        1.0,
    )
}

fn linear_key_times(frames: &[i32], first_frame: i32, last_frame: i32) -> String {
    let mut times: Vec<f64> = frames
        .iter()
        .map(|frame| frame_time(*frame, first_frame, last_frame))
        .collect();
    if times.len() == 1 {
        return "0;1".to_string();
    }
    times[0] = 0.0;
    let last_index = times.len() - 1;
    times[last_index] = 1.0;
    for i in 1..times.len() {
        if times[i] <= times[i - 1] {
            times[i] = (times[i - 1] + 0.000001).min(1.0);
        }
    }
    if times[last_index] < 1.0 {
        times[last_index] = 1.0;
    }
    times
        .iter()
        .map(|t| fmt_time(*t))
        .collect::<Vec<_>>()
        .join(";")
}

fn align_samples(samples: &[Sample], match_model: &MatchModel) -> Vec<Sample> {
    let mut aligned: Vec<Sample> = samples
        .iter()
        .filter(|sample| {
            sample.frame >= match_model.first_frame && sample.frame <= match_model.last_frame
        })
        .cloned()
        .collect();
    if aligned.is_empty() {
        return aligned;
    }
    if aligned[0].frame > match_model.first_frame {
        let mut first = aligned[0].clone();
        first.frame = match_model.first_frame;
        aligned.insert(0, first);
    }
    let last = aligned.last().unwrap().clone();
    if last.frame < match_model.last_frame {
        let mut last = last;
        last.frame = match_model.last_frame;
        aligned.push(last);
    }
    aligned
}

#[derive(Debug, Clone)]
struct DiscreteAnimation {
    initial: String,
    values: String,
    times: String,
    changed: bool,
}

fn build_discrete_changes(
    entries: &[(i32, String)],
    first_frame: i32,
    last_frame: i32,
) -> Option<DiscreteAnimation> {
    let mut changes: Vec<(i32, String)> = Vec::new();
    for entry in entries {
        if changes.last().map(|last| last.1 != entry.1).unwrap_or(true) {
            changes.push(entry.clone());
        }
    }
    if changes.is_empty() {
        return None;
    }
    let initial = changes[0].1.clone();
    if changes.len() == 1 || last_frame <= first_frame {
        return Some(DiscreteAnimation {
            initial: initial.clone(),
            values: format!("{initial};{initial}"),
            times: "0;1".to_string(),
            changed: false,
        });
    }
    if changes[0].0 > first_frame {
        changes.insert(0, (first_frame, initial.clone()));
    }
    let last = changes.last().unwrap().clone();
    if last.0 < last_frame {
        changes.push((last_frame, last.1));
    }
    let mut times: Vec<f64> = changes
        .iter()
        .map(|entry| frame_time(entry.0, first_frame, last_frame))
        .collect();
    times[0] = 0.0;
    let last_index = times.len() - 1;
    times[last_index] = 1.0;
    for i in 1..times.len() {
        if times[i] <= times[i - 1] {
            times[i] = (times[i - 1] + 0.000001).min(1.0);
        }
    }
    Some(DiscreteAnimation {
        initial,
        values: changes
            .iter()
            .map(|entry| entry.1.as_str())
            .collect::<Vec<_>>()
            .join(";"),
        times: times
            .iter()
            .map(|t| fmt_time(*t))
            .collect::<Vec<_>>()
            .join(";"),
        changed: true,
    })
}

#[derive(Debug, Clone)]
struct LinearAnimation {
    initial: String,
    values: String,
    times: String,
    #[allow(dead_code)]
    animated: bool,
}

fn linear_animation(
    entries: &[(i32, String)],
    first_frame: i32,
    last_frame: i32,
) -> LinearAnimation {
    if entries.len() == 1 {
        let value = entries[0].1.clone();
        return LinearAnimation {
            initial: value.clone(),
            values: format!("{value};{value}"),
            times: "0;1".to_string(),
            animated: false,
        };
    }
    let mut times: Vec<f64> = entries
        .iter()
        .map(|entry| frame_time(entry.0, first_frame, last_frame))
        .collect();
    times[0] = 0.0;
    let last_index = times.len() - 1;
    times[last_index] = 1.0;
    for i in 1..times.len() {
        if times[i] <= times[i - 1] {
            times[i] = (times[i - 1] + 0.000001).min(1.0);
        }
    }
    LinearAnimation {
        initial: entries[0].1.clone(),
        values: entries
            .iter()
            .map(|entry| entry.1.as_str())
            .collect::<Vec<_>>()
            .join(";"),
        times: times
            .iter()
            .map(|t| fmt_time(*t))
            .collect::<Vec<_>>()
            .join(";"),
        animated: last_frame > first_frame,
    }
}

#[derive(Clone, Copy)]
struct CameraFrame {
    frame: i32,
    cx: f64,
    cy: f64,
    scale: f64,
}

struct CameraTrack {
    frames: Vec<CameraFrame>,
    by_frame: HashMap<i32, CameraFrame>,
}

impl CameraTrack {
    fn from_model(match_model: &MatchModel) -> Self {
        let mut frames: Vec<CameraFrame> = match_model
            .camera_samples
            .iter()
            .map(|sample| CameraFrame {
                frame: sample.frame,
                cx: sample.cx,
                cy: sample.cy,
                scale: sample.scale * CAMERA_ZOOM,
            })
            .collect();
        frames.sort_by_key(|frame| frame.frame);
        if frames.is_empty() {
            let [[left, bottom], [right, top]] = match_model.stage.blastzones;
            let span_x = (right - left).max(1.0);
            let span_y = (top - bottom).max(1.0);
            let scale = ((VIEW_W - STAGE_PADDING * 2.0) / span_x)
                .min((VIEW_H - STAGE_PADDING * 2.0) / span_y)
                * CAMERA_ZOOM;
            frames.push(CameraFrame {
                frame: match_model.first_frame,
                cx: (left + right) / 2.0,
                cy: (bottom + top) / 2.0,
                scale,
            });
        }
        let by_frame = frames.iter().map(|frame| (frame.frame, *frame)).collect();
        Self { frames, by_frame }
    }

    fn at(&self, frame: i32) -> CameraFrame {
        if let Some(sample) = self.by_frame.get(&frame) {
            return *sample;
        }
        // Fallback for a frame without an exact camera sample: nearest sample.
        let mut best = self.frames[0];
        let mut best_distance = (best.frame - frame).abs();
        for sample in &self.frames[1..] {
            let distance = (sample.frame - frame).abs();
            if distance < best_distance {
                best = *sample;
                best_distance = distance;
            }
        }
        best
    }

    fn initial(&self) -> CameraFrame {
        self.frames[0]
    }

    fn screen_point(camera: &CameraFrame, x: f64, y: f64) -> (f64, f64) {
        (
            VIEW_W / 2.0 + camera.scale * (x - camera.cx),
            VIEW_H / 2.0 - camera.scale * (y - camera.cy),
        )
    }

    fn animations(&self, first_frame: i32, last_frame: i32, duration: &str) -> (String, String) {
        let mut selected: Vec<CameraFrame> = Vec::new();
        let mut last_kept: Option<i32> = None;
        for (index, sample) in self.frames.iter().enumerate() {
            let keep = index == 0
                || index + 1 == self.frames.len()
                || last_kept
                    .map(|last| sample.frame - last >= CAMERA_KEYFRAME_STEP)
                    .unwrap_or(true);
            if keep {
                selected.push(*sample);
                last_kept = Some(sample.frame);
            }
        }
        let scale_entries: Vec<(i32, String)> = selected
            .iter()
            .map(|sample| {
                (
                    sample.frame,
                    format!("{} {}", fmt(sample.scale, 3), fmt(sample.scale, 3)),
                )
            })
            .collect();
        let translate_entries: Vec<(i32, String)> = selected
            .iter()
            .map(|sample| {
                (
                    sample.frame,
                    format!("{} {}", fmt(-sample.cx, 2), fmt(-sample.cy, 2)),
                )
            })
            .collect();
        let scale = linear_animation(&scale_entries, first_frame, last_frame);
        let translate = linear_animation(&translate_entries, first_frame, last_frame);
        let constant = |animation: &LinearAnimation| {
            animation
                .values
                .split(';')
                .all(|value| value == animation.initial)
        };
        let scale_animate = if constant(&scale) {
            String::new()
        } else {
            format!(
                "<animateTransform attributeName=\"transform\" type=\"scale\" values=\"{}\" keyTimes=\"{}\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>",
                scale.values, scale.times, duration
            )
        };
        let translate_animate = if constant(&translate) {
            String::new()
        } else {
            format!(
                "<animateTransform attributeName=\"transform\" type=\"translate\" values=\"{}\" keyTimes=\"{}\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>",
                translate.values, translate.times, duration
            )
        };
        (scale_animate, translate_animate)
    }
}

fn mag_safe_position(sx: f64, sy: f64) -> (f64, f64) {
    (
        clamp(sx, MAG_EDGE_X, VIEW_W - MAG_EDGE_X),
        clamp(sy, MAG_EDGE_TOP, MAG_EDGE_BOTTOM),
    )
}

fn points_attr(points: &[[f64; 2]]) -> String {
    points
        .iter()
        .map(|[x, y]| format!("{},{}", fmt(*x, 2), fmt(*y, 2)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn render_moving_fod_platform(
    x1: f64,
    x2: f64,
    left_side: bool,
    match_model: &MatchModel,
    duration: &str,
) -> String {
    let changes: Vec<FodChange> = match_model
        .fod_platforms
        .as_ref()
        .map(|timeline| timeline.changes.clone())
        .unwrap_or_else(|| {
            vec![FodChange {
                frame: match_model.first_frame,
                left: FOD_INITIAL_LEFT_HEIGHT,
                right: FOD_INITIAL_RIGHT_HEIGHT,
            }]
        });
    let entries: Vec<(i32, String)> = changes
        .iter()
        .map(|change| {
            let raw = if left_side { change.left } else { change.right };
            let height = if raw.is_finite() { raw } else { 0.0 } * FOD_HEIGHT_COEFFICIENT;
            (
                change.frame,
                format!(
                    "{},{} {},{}",
                    fmt(x1, 2),
                    fmt(height, 2),
                    fmt(x2, 2),
                    fmt(height, 2)
                ),
            )
        })
        .collect();
    let animation =
        build_discrete_changes(&entries, match_model.first_frame, match_model.last_frame);
    let animate = match (&animation, match_model.last_frame > match_model.first_frame) {
        (Some(animation), true) => format!(
            "<animate attributeName=\"points\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            escape_xml(&animation.values),
            animation.times,
            duration
        ),
        _ => String::new(),
    };
    let initial = animation
        .as_ref()
        .map(|animation| animation.initial.as_str())
        .unwrap_or(entries[0].1.as_str());
    format!(
        "<polyline class=\"platform\" points=\"{}\" fill=\"none\" stroke=\"#1e293b\" stroke-width=\"1\">{}</polyline>",
        initial, animate
    )
}

fn render_randall(match_model: &MatchModel, duration: &str) -> String {
    let span = match_model.last_frame as i64 - match_model.first_frame as i64;
    if span < 0 || span > crate::model::MAX_FRAME_SPAN {
        return String::new();
    }
    let mut frames = Vec::with_capacity((span + 1) as usize);
    for frame in match_model.first_frame..=match_model.last_frame {
        frames.push(frame);
    }
    if frames.is_empty() {
        return String::new();
    }
    let values: Vec<String> = frames
        .iter()
        .map(|frame| points_attr(&randall_points(*frame)))
        .collect();
    if frames.len() == 1 {
        return format!(
            "<polyline class=\"randall\" points=\"{}\" fill=\"none\" stroke=\"#94a3b8\" stroke-width=\"1\"/>",
            values[0]
        );
    }
    let key_times = linear_key_times(&frames, match_model.first_frame, match_model.last_frame);
    format!(
        "<polyline class=\"randall\" points=\"{}\" fill=\"none\" stroke=\"#94a3b8\" stroke-width=\"1\">\n      <animate attributeName=\"points\" values=\"{}\" keyTimes=\"{}\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>\n    </polyline>",
        values[0],
        values.join(";"),
        key_times,
        duration
    )
}

fn render_stage(match_model: &MatchModel, duration: &str) -> String {
    let stage = match_model.stage;
    let mut parts: Vec<String> = Vec::new();
    let main_points = stage
        .main
        .iter()
        .map(|[x, y]| format!("{},{}", fmt(*x, 2), fmt(*y, 2)))
        .collect::<Vec<_>>()
        .join(" ");
    parts.push(format!(
        "<polyline class=\"stage-shape\" points=\"{}\" fill=\"#1e293b\" stroke=\"#1e293b\" stroke-width=\"1\"/>",
        main_points
    ));
    for [x1, y, x2] in stage.platforms {
        parts.push(format!(
            "<polyline class=\"platform\" points=\"{},{} {},{} \" fill=\"none\" stroke=\"#1e293b\" stroke-width=\"1\"/>",
            fmt(*x1, 2),
            fmt(*y, 2),
            fmt(*x2, 2),
            fmt(*y, 2)
        ).replace(" \" fill", "\" fill"));
    }
    if stage.dynamic == Some(StageDynamic::Fod) {
        if let Some(fod) = stage.fod {
            parts.push(render_moving_fod_platform(
                fod.left.x1,
                fod.left.x2,
                true,
                match_model,
                duration,
            ));
            parts.push(render_moving_fod_platform(
                fod.right.x1,
                fod.right.x2,
                false,
                match_model,
                duration,
            ));
            parts.push(format!(
                "<polyline class=\"platform\" points=\"{},{} {},{}\" fill=\"none\" stroke=\"#1e293b\" stroke-width=\"1\"/>",
                fmt(fod.center.x1, 2),
                fmt(fod.center.y, 2),
                fmt(fod.center.x2, 2),
                fmt(fod.center.y, 2)
            ));
        }
    }
    if stage.dynamic == Some(StageDynamic::Randall) {
        parts.push(render_randall(match_model, duration));
    }
    parts.join("\n")
}

fn pack_for_actor(
    character_id: i32,
    internal_id: Option<usize>,
    is_follower: bool,
) -> Arc<LabPack> {
    let resolved = if is_follower {
        internal_id.or_else(|| {
            if character_id == 14 {
                Some(11)
            } else {
                internal_character_id(character_id)
            }
        })
    } else {
        internal_character_id(character_id)
    };
    match resolved {
        Some(id) => load_character_pack(id).unwrap_or_else(|_| fallback_pack()),
        None => fallback_pack(),
    }
}

fn compute_rotation(character: &str, sample: &Sample, animation_name: &str) -> f64 {
    if animation_name == "DamageFlyRoll" {
        let dx = sample.x - sample.prev_x;
        let dy = sample.y - sample.prev_y;
        return dy.atan2(dx).to_degrees() - 90.0;
    }
    if (character == "Fox" || character == "Falco")
        && (sample.state_id == 355 || sample.state_id == 356)
    {
        let joystick_x = sample.start_joystick_x;
        let joystick_y = sample.start_joystick_y;
        let degrees = if joystick_x == 0.0 && joystick_y == 0.0 {
            90.0
        } else {
            joystick_y.atan2(joystick_x).to_degrees()
        };
        return degrees
            - if sample.start_facing == -1 {
                180.0
            } else {
                0.0
            };
    }
    0.0
}

#[derive(Debug, Clone, Copy)]
struct Shield {
    cx: f64,
    cy: f64,
    r: f64,
}

#[derive(Debug, Clone, Copy)]
struct Shine {
    x: f64,
    y: f64,
}

fn is_guard_animation(name: &str) -> bool {
    matches!(name, "GuardOn" | "Guard" | "GuardReflect" | "GuardDamage")
}

fn compute_shield(pack: &LabPack, sample: &Sample, animation_name: &str) -> Option<Shield> {
    if !is_guard_animation(animation_name) {
        return None;
    }
    let trigger_strength = if animation_name == "GuardDamage" {
        sample.start_trigger.unwrap_or(0.0)
    } else {
        match sample.trigger {
            None => 1.0,
            Some(trigger) if trigger == 0.0 => 1.0,
            Some(trigger) => trigger,
        }
    };
    let trigger_multiplier = 1.0 - (0.5 * (trigger_strength - 0.3)) / 0.7;
    let health = if sample.shield.is_finite() {
        sample.shield
    } else {
        0.0
    };
    let size_multiplier = ((health * trigger_multiplier) / 60.0) * 0.85 + 0.15;
    Some(Shield {
        cx: sample.x + pack.shield_offset[0] * sample.facing as f64,
        cy: sample.y + pack.shield_offset[1],
        r: pack.shield_size * size_multiplier,
    })
}

fn compute_shine(
    character: &str,
    pack: &LabPack,
    sample: &Sample,
    animation_name: &str,
) -> Option<Shine> {
    let spacie = character == "Fox" || character == "Falco";
    let active =
        spacie && (animation_name.contains("SpecialLw") || animation_name.contains("SpecialAirLw"));
    if !active {
        return None;
    }
    Some(Shine {
        x: sample.x,
        y: sample.y + (pack.shield_offset[1] * 3.0) / 4.0,
    })
}

struct ActorEntry {
    frame: i32,
    path: Arc<str>,
    facing: i32,
    rotation: f64,
    outer_color: &'static str,
    shield: Option<Shield>,
    shine: Option<Shine>,
}

struct ActorView<'a> {
    character_id: i32,
    character: &'a str,
    internal_id: Option<usize>,
    samples: &'a [Sample],
    is_follower: bool,
}

fn resolve_actor_entries(
    view: &ActorView<'_>,
    match_model: &MatchModel,
) -> (Vec<Sample>, Vec<ActorEntry>, Arc<LabPack>) {
    let aligned = align_samples(view.samples, match_model);
    if aligned.is_empty() {
        return (aligned, Vec::new(), fallback_pack());
    }
    let pack = pack_for_actor(view.character_id, view.internal_id, view.is_follower);
    let fallback_arc: Arc<str> = Arc::from(FALLBACK_PATH);
    let mut entries = Vec::with_capacity(aligned.len());
    let mut previous_path: Option<Arc<str>> = None;

    for sample in &aligned {
        let state_id = sample.state_id;
        let action_index = if state_id >= 0 {
            pack.action_map.get(state_id as usize).copied()
        } else {
            None
        };
        let animation = match action_index {
            Some(index) if index != MISSING => pack.animations.get(index as usize),
            _ => None,
        };
        let animation_name = animation.and_then(|animation| {
            if animation.name.is_empty() {
                None
            } else {
                Some(animation.name.clone())
            }
        });
        if let Some(animation) = animation {
            if !animation.frames.is_empty() {
                let frame_index = if sample.state_frame.is_finite() {
                    (sample.state_frame.max(0.0).floor() as usize) % animation.frames.len()
                } else {
                    0
                };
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
                if !candidate.is_empty() {
                    previous_path = Some(candidate);
                }
            }
        }
        let resolved_name = animation_name.unwrap_or_else(|| action_name(state_id));
        if previous_path.is_none() {
            previous_path = Some(fallback_arc.clone());
        }
        let follows_facing = resolved_name.contains("Jump")
            || resolved_name == "SpecialHi"
            || resolved_name == "SpecialAirHi";
        let facing = if follows_facing {
            sample.facing
        } else {
            sample.start_facing
        };
        let rotation = compute_rotation(view.character, sample, &resolved_name);
        let outer_color = if sample.start_l_cancel_missed {
            "red"
        } else if sample.is_charging_smash {
            "yellow"
        } else if sample.hurtbox_collision_state != HurtboxState::Vulnerable {
            "blue"
        } else {
            "black"
        };
        let shield = compute_shield(&pack, sample, &resolved_name);
        let shine = compute_shine(view.character, &pack, sample, &resolved_name);
        entries.push(ActorEntry {
            frame: sample.frame,
            path: previous_path.clone().unwrap(),
            facing,
            rotation,
            outer_color,
            shield,
            shine,
        });
    }
    (aligned, entries, pack)
}

fn render_shield(
    color: &str,
    entries: &[ActorEntry],
    match_model: &MatchModel,
    duration: &str,
) -> String {
    if !entries.iter().any(|entry| entry.shield.is_some()) {
        return String::new();
    }
    let first = &entries[0];
    let initial = first
        .shield
        .or_else(|| entries.iter().find_map(|entry| entry.shield))
        .unwrap_or(Shield {
            cx: 0.0,
            cy: 0.0,
            r: 0.0,
        });
    let cx_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| {
            (
                entry.frame,
                fmt(entry.shield.map(|s| s.cx).unwrap_or(initial.cx), 2),
            )
        })
        .collect();
    let cy_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| {
            (
                entry.frame,
                fmt(entry.shield.map(|s| s.cy).unwrap_or(initial.cy), 2),
            )
        })
        .collect();
    let r_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| {
            (
                entry.frame,
                fmt(entry.shield.map(|s| s.r).unwrap_or(0.0), 2),
            )
        })
        .collect();
    let cx = linear_animation(&cx_entries, match_model.first_frame, match_model.last_frame);
    let cy = linear_animation(&cy_entries, match_model.first_frame, match_model.last_frame);
    let r = linear_animation(&r_entries, match_model.first_frame, match_model.last_frame);
    let opacity_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| {
            (
                entry.frame,
                if entry.shield.is_some() { "0.6" } else { "0" }.to_string(),
            )
        })
        .collect();
    let opacity = build_discrete_changes(
        &opacity_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let mut animations = Vec::new();
    if match_model.last_frame > match_model.first_frame {
        animations.push(format!(
            "<animate attributeName=\"cx\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            cx.values, cx.times, duration
        ));
        animations.push(format!(
            "<animate attributeName=\"cy\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            cy.values, cy.times, duration
        ));
        animations.push(format!(
            "<animate attributeName=\"r\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            r.values, r.times, duration
        ));
    }
    if let Some(opacity) = opacity.filter(|opacity| opacity.changed) {
        animations.push(format!(
            "<animate attributeName=\"opacity\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            opacity.values, opacity.times, duration
        ));
    }
    format!(
        "<circle class=\"shield\" cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" opacity=\"{}\">{}</circle>",
        fixed(initial.cx, 2),
        fixed(initial.cy, 2),
        r.initial,
        color,
        if first.shield.is_some() { "0.6" } else { "0" },
        animations.join("")
    )
}

fn hexagon_path(radius: f64) -> String {
    let side_x = (2.0 * std::f64::consts::PI / 6.0).sin();
    let side_y = 0.5;
    let offsets = [
        [0.0, 1.0],
        [side_x, side_y],
        [side_x, -side_y],
        [0.0, -1.0],
        [-side_x, -side_y],
        [-side_x, side_y],
    ];
    let ring = |scale: f64| -> String {
        let mut out = String::new();
        for (index, [x, y]) in offsets.iter().enumerate() {
            if index > 0 {
                out.push(' ');
            }
            out.push_str(&format!(
                "{}{} {}",
                if index == 0 { "M" } else { "L" },
                fmt(radius * x * scale, 2),
                fmt(radius * y * scale, 2)
            ));
        }
        out.push_str(" Z");
        out
    };
    format!("{} {}", ring(1.0), ring(0.6))
}

fn render_shine(entries: &[ActorEntry], match_model: &MatchModel, duration: &str) -> String {
    if !entries.iter().any(|entry| entry.shine.is_some()) {
        return String::new();
    }
    let first_shine = entries
        .iter()
        .find_map(|entry| entry.shine)
        .unwrap_or(Shine { x: 0.0, y: 0.0 });
    let initial = entries[0].shine.unwrap_or(first_shine);
    let translate_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| {
            let shine = entry.shine.unwrap_or(initial);
            (
                entry.frame,
                format!("{} {}", fmt(shine.x, 2), fmt(shine.y, 2)),
            )
        })
        .collect();
    let translate = linear_animation(
        &translate_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let opacity_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| {
            (
                entry.frame,
                if entry.shine.is_some() { "1" } else { "0" }.to_string(),
            )
        })
        .collect();
    let opacity = build_discrete_changes(
        &opacity_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let mut animations = Vec::new();
    if match_model.last_frame > match_model.first_frame {
        animations.push(format!(
            "<animateTransform attributeName=\"transform\" type=\"translate\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            translate.values, translate.times, duration
        ));
    }
    if let Some(opacity) = opacity.filter(|opacity| opacity.changed) {
        animations.push(format!(
            "<animate attributeName=\"opacity\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            opacity.values, opacity.times, duration
        ));
    }
    let path = format!(
        "<path d=\"{}\" fill=\"#8abce9\" fill-rule=\"evenodd\"/>",
        hexagon_path(6.0)
    );
    format!(
        "<g class=\"shine\" transform=\"translate({} {})\" opacity=\"{}\">{}{}</g>",
        fmt(initial.x, 2),
        fmt(initial.y, 2),
        if entries[0].shine.is_some() { "1" } else { "0" },
        animations.join(""),
        path
    )
}

struct Visibility {
    initial: String,
    animate: String,
}

fn item_visibility(track: &ItemTrack, match_model: &MatchModel, duration: &str) -> Visibility {
    let show_frame = track.first_frame;
    let hide_frame = if track.last_frame < match_model.last_frame {
        Some(track.last_frame + 1)
    } else {
        None
    };
    if show_frame <= match_model.first_frame && hide_frame.is_none() {
        return Visibility {
            initial: "1".to_string(),
            animate: String::new(),
        };
    }
    let mut times = vec![0.0_f64];
    let mut values = vec![if show_frame <= match_model.first_frame {
        "1".to_string()
    } else {
        "0".to_string()
    }];
    if show_frame > match_model.first_frame {
        times.push(frame_time(
            show_frame,
            match_model.first_frame,
            match_model.last_frame,
        ));
        values.push("1".to_string());
    }
    if let Some(hide_frame) = hide_frame {
        if hide_frame <= match_model.last_frame {
            times.push(frame_time(
                hide_frame,
                match_model.first_frame,
                match_model.last_frame,
            ));
            values.push("0".to_string());
        }
    }
    if *times.last().unwrap() < 1.0 {
        times.push(1.0);
        values.push(values.last().unwrap().clone());
    }
    for i in 1..times.len() {
        if times[i] <= times[i - 1] {
            times[i] = (times[i - 1] + 0.000001).min(1.0);
        }
    }
    Visibility {
        initial: values[0].clone(),
        animate: format!(
            "<animate attributeName=\"opacity\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            values.join(";"),
            times.iter().map(|t| fmt_time(*t)).collect::<Vec<_>>().join(";"),
            duration
        ),
    }
}

struct PositionAnimation {
    values: String,
    times: String,
}

fn item_position_animation(
    samples: &[crate::model::ItemSample],
    first_frame: i32,
    last_frame: i32,
) -> PositionAnimation {
    let first = format!("{} {}", fmt(samples[0].x, 2), fmt(samples[0].y, 2));
    let mut values: Vec<String> = Vec::new();
    let mut times: Vec<f64> = Vec::new();
    if samples[0].frame > first_frame {
        values.push(first.clone());
        times.push(0.0);
    }
    for sample in samples {
        let time = frame_time(sample.frame, first_frame, last_frame);
        let value = format!("{} {}", fmt(sample.x, 2), fmt(sample.y, 2));
        if let Some(last_index) = times.len().checked_sub(1) {
            if time <= times[last_index] {
                values[last_index] = value;
                times[last_index] = (times[last_index] + 0.000001).min(1.0);
                continue;
            }
        }
        values.push(value);
        times.push(time);
    }
    if times.is_empty() || times[0] > 0.0 {
        values.insert(0, first.clone());
        times.insert(0, 0.0);
    }
    PositionAnimation {
        values: values.join(";"),
        times: times
            .iter()
            .map(|t| fmt_time(*t))
            .collect::<Vec<_>>()
            .join(";"),
    }
}

fn render_items(
    match_model: &MatchModel,
    duration: &str,
    shapes: &[Option<String>],
    shared_shapes: &HashMap<String, usize>,
) -> String {
    let mut parts = Vec::new();
    for (track, shape) in match_model.items.iter().zip(shapes.iter()) {
        if track.samples.is_empty() {
            continue;
        }
        let Some(shape) = shape else {
            continue;
        };
        let first = &track.samples[0];
        let shape_markup = match shared_shapes.get(shape) {
            Some(id) => format!("<use href=\"#s{id}\"/>"),
            None => shape.clone(),
        };
        let position = item_position_animation(
            &track.samples,
            match_model.first_frame,
            match_model.last_frame,
        );
        let visibility = item_visibility(track, match_model, duration);
        let translate_animate = if track.samples.len() > 1 {
            format!(
                "<animateTransform attributeName=\"transform\" type=\"translate\" values=\"{}\" keyTimes=\"{}\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>",
                position.values, position.times, duration
            )
        } else {
            String::new()
        };
        let facing_entries: Vec<(i32, String)> = track
            .samples
            .iter()
            .map(|sample| {
                (
                    sample.frame,
                    if sample.facing < 0 { "-1 1" } else { "1 1" }.to_string(),
                )
            })
            .collect();
        let facing_animation = build_discrete_changes(
            &facing_entries,
            match_model.first_frame,
            match_model.last_frame,
        );
        let facing_animate = match facing_animation {
            Some(animation) if animation.changed => format!(
                "<animateTransform attributeName=\"transform\" type=\"scale\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
                animation.values, animation.times, duration
            ),
            _ => String::new(),
        };
        let facing_group = format!(
            "<g transform=\"scale({})\">{}{}</g>",
            if first.facing < 0 { "-1 1" } else { "1 1" },
            facing_animate,
            shape_markup
        );
        parts.push(format!(
            "<g class=\"item\" data-type=\"{}\" opacity=\"{}\">\n      {}\n      <g transform=\"translate({} {})\">{}{}</g>\n    </g>",
            track.type_id,
            visibility.initial,
            visibility.animate,
            fmt(first.x, 2),
            fmt(first.y, 2),
            translate_animate,
            facing_group
        ));
    }
    parts.join("\n")
}

fn find_attr_span(tag: &str, name: &str) -> Option<(usize, usize)> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some((start, end))
}

fn retime_tag(tag: &str, scale: f64) -> String {
    let Some((values_start, values_end)) = find_attr_span(tag, "values") else {
        return tag.to_string();
    };
    let Some((key_start, key_end)) = find_attr_span(tag, "keyTimes") else {
        return tag.to_string();
    };
    let values_part = &tag[values_start..values_end];
    let key_part = &tag[key_start..key_end];
    let mut values: Vec<String> = values_part.split(';').map(|s| s.to_string()).collect();
    let mut times: Vec<f64> = Vec::new();
    for piece in key_part.split(';') {
        match piece.parse::<f64>() {
            Ok(value) if value.is_finite() => times.push(value),
            _ => return tag.to_string(),
        }
    }
    if times.is_empty() {
        return tag.to_string();
    }
    let mut scaled: Vec<f64> = times.iter().map(|time| time * scale).collect();
    scaled[0] = 0.0;
    for i in 1..scaled.len() {
        if scaled[i] <= scaled[i - 1] {
            scaled[i] = (scaled[i - 1] + 0.000001).min(scale);
        }
    }
    values.push(values.last().unwrap().clone());
    scaled.push(1.0);

    let new_values = values.join(";");
    let new_times = scaled
        .iter()
        .map(|t| fmt_time(*t))
        .collect::<Vec<_>>()
        .join(";");
    let mut replacements = vec![
        (values_start, values_end, new_values),
        (key_start, key_end, new_times),
    ];
    replacements.sort_by_key(|(start, _, _)| *start);
    let mut out = String::with_capacity(tag.len() + 32);
    let mut cursor = 0usize;
    for (start, end, replacement) in replacements {
        out.push_str(&tag[cursor..start]);
        out.push_str(&replacement);
        cursor = end;
    }
    out.push_str(&tag[cursor..]);
    out
}

/// Scale the replay's normalized animation timeline into the final loop and add
/// a 3 second hold of the last frame before the SVG restarts.
fn retime_animations(markup: String, replay_duration: f64, total_duration: f64) -> String {
    let scale = replay_duration / total_duration;
    let mut out = String::with_capacity(markup.len() + markup.len() / 40);
    let mut i = 0usize;
    while let Some(relative) = markup[i..].find('<') {
        let start = i + relative;
        out.push_str(&markup[i..start]);
        let Some(end_relative) = markup[start..].find('>') else {
            out.push_str(&markup[start..]);
            return out;
        };
        let end = start + end_relative + 1;
        let tag = &markup[start..end];
        if tag.starts_with("<animate ") || tag.starts_with("<animateTransform ") {
            out.push_str(&retime_tag(tag, scale));
        } else {
            out.push_str(tag);
        }
        i = end;
    }
    out.push_str(&markup[i..]);
    out
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

fn parse_iso_utc(raw: &str) -> Option<(i64, i64, i64, i64, i64)> {
    if !raw.is_ascii() || raw.len() < 19 {
        return None;
    }
    let bytes = raw.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b'T' && bytes[10] != b't' && bytes[10] != b' ')
    {
        return None;
    }
    if bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    let year: i64 = raw[0..4].parse().ok()?;
    let month: i64 = raw[5..7].parse().ok()?;
    let day: i64 = raw[8..10].parse().ok()?;
    let hour: i64 = raw[11..13].parse().ok()?;
    let minute: i64 = raw[14..16].parse().ok()?;
    let _second: i64 = raw[17..19].parse().ok()?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
    {
        return None;
    }
    let mut index = 19usize;
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
    }
    let rest = &raw[index..];
    let offset_minutes: i64 = if rest.is_empty() || rest == "Z" || rest == "z" {
        0
    } else if rest.starts_with('+') || rest.starts_with('-') {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let body = &rest[1..];
        let (oh, om) = if body.len() == 5 && body.as_bytes()[2] == b':' {
            (
                body[0..2].parse::<i64>().ok()?,
                body[3..5].parse::<i64>().ok()?,
            )
        } else if body.len() == 4 {
            (
                body[0..2].parse::<i64>().ok()?,
                body[2..4].parse::<i64>().ok()?,
            )
        } else {
            return None;
        };
        sign * (oh * 60 + om)
    } else {
        return None;
    };

    let total_minutes =
        days_from_civil(year, month, day) * 1440 + hour * 60 + minute - offset_minutes;
    let utc_days = total_minutes.div_euclid(1440);
    let utc_minutes = total_minutes.rem_euclid(1440);
    let (utc_year, utc_month, utc_day) = civil_from_days(utc_days);
    Some((
        utc_year,
        utc_month,
        utc_day,
        utc_minutes / 60,
        utc_minutes % 60,
    ))
}

fn format_replay_date(start_at: Option<&str>) -> Option<String> {
    let raw = start_at?;
    if raw.is_empty() {
        return None;
    }
    let Some((year, month, day, hour, minute)) = parse_iso_utc(raw) else {
        return Some(raw.to_string());
    };
    Some(format!(
        "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC"
    ))
}

fn render_timeline(match_model: &MatchModel, total_duration: f64, duration: &str) -> String {
    let x = 22;
    let y = 570;
    let width = 686;
    let progress = clamp(match_model.duration_seconds / total_duration, 0.0, 1.0);
    let date = format_replay_date(match_model.start_at.as_deref());
    let progress_text = fmt_time(progress);
    let date_markup = match date {
        Some(date) => format!(
            "<text class=\"replay-date\" x=\"708\" y=\"{}\" text-anchor=\"end\">{}</text>",
            y + 19,
            escape_xml(&date)
        ),
        None => String::new(),
    };
    format!(
        "<g class=\"timeline\">\n    <rect class=\"timeline-track\" x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"4\" rx=\"2\"/>\n    <rect class=\"timeline-fill\" x=\"{x}\" y=\"{y}\" width=\"0\" height=\"4\" rx=\"2\">\n      <animate attributeName=\"width\" values=\"0;{};{}\" keyTimes=\"0;{};1\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>\n    </rect>\n    <circle class=\"timeline-knob\" cx=\"{x}\" cy=\"{}\" r=\"6\">\n      <animate attributeName=\"cx\" values=\"{x};{};{}\" keyTimes=\"0;{};1\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>\n    </circle>\n    <text class=\"timeline-label\" x=\"708\" y=\"{}\" text-anchor=\"end\">{}</text>\n    {}\n  </g>",
        fmt(width as f64, 2),
        fmt(width as f64, 2),
        progress_text,
        duration,
        y + 2,
        fmt((x + width) as f64, 2),
        fmt((x + width) as f64, 2),
        progress_text,
        duration,
        y - 9,
        escape_xml(&format_clock(match_model.duration_seconds)),
        date_markup
    )
}

struct PoseRun {
    path: Arc<str>,
    start_frame: i32,
    end_frame: i32,
}

struct PoseTimeline {
    initial: String,
    animate: String,
}

fn pose_opacity_timeline(
    runs: &[PoseRun],
    first_frame: i32,
    last_frame: i32,
    physical_first_frame: i32,
    duration: &str,
) -> PoseTimeline {
    let initial_active = runs[0].start_frame == physical_first_frame;
    let mut raw: Vec<(i32, String)> = vec![(
        first_frame,
        if initial_active { "1" } else { "0" }.to_string(),
    )];
    for run in runs {
        if run.start_frame > first_frame {
            raw.push((run.start_frame, "1".to_string()));
        }
        if run.end_frame < last_frame {
            raw.push((run.end_frame, "0".to_string()));
        }
    }
    let mut cleaned: Vec<(i32, String)> = Vec::new();
    for entry in raw {
        if let Some(last) = cleaned.last_mut() {
            if last.0 == entry.0 {
                last.1 = entry.1;
                continue;
            }
            if last.1 != entry.1 {
                cleaned.push(entry);
            }
        } else {
            cleaned.push(entry);
        }
    }
    let initial = if initial_active { "1" } else { "0" }.to_string();
    if cleaned.is_empty() {
        return PoseTimeline {
            initial,
            animate: String::new(),
        };
    }
    if cleaned.len() == 1 {
        return PoseTimeline {
            initial: cleaned[0].1.clone(),
            animate: String::new(),
        };
    }
    let last_entry = cleaned.last().unwrap().clone();
    if last_entry.0 < last_frame {
        cleaned.push((last_frame, last_entry.1));
    }
    let mut times: Vec<f64> = cleaned
        .iter()
        .map(|entry| frame_time(entry.0, first_frame, last_frame))
        .collect();
    times[0] = 0.0;
    let last_index = times.len() - 1;
    times[last_index] = 1.0;
    for i in 1..times.len() {
        if times[i] <= times[i - 1] {
            times[i] = (times[i - 1] + 0.000001).min(1.0);
        }
    }
    PoseTimeline {
        initial,
        animate: format!(
            "<animate attributeName=\"opacity\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            cleaned.iter().map(|e| e.1.as_str()).collect::<Vec<_>>().join(";"),
            times.iter().map(|t| fmt_time(*t)).collect::<Vec<_>>().join(";"),
            duration
        ),
    }
}

fn build_pose_elements(
    entries: &[ActorEntry],
    first_frame: i32,
    last_frame: i32,
    duration: &str,
    shared_paths: &HashMap<Arc<str>, usize>,
) -> String {
    let mut runs: Vec<PoseRun> = Vec::new();
    for entry in entries {
        let frame = entry.frame;
        if let Some(last) = runs.last_mut() {
            if last.path.as_ref() == entry.path.as_ref() {
                last.end_frame = frame;
                continue;
            }
        }
        runs.push(PoseRun {
            path: entry.path.clone(),
            start_frame: frame,
            end_frame: frame,
        });
    }
    for i in 0..runs.len() {
        runs[i].end_frame = if i + 1 < runs.len() {
            runs[i + 1].start_frame
        } else {
            last_frame
        };
    }
    let mut records: Vec<(Arc<str>, Vec<PoseRun>)> = Vec::new();
    let mut by_path: HashMap<Arc<str>, usize> = HashMap::new();
    for run in runs {
        if let Some(index) = by_path.get(&run.path).copied() {
            records[index].1.push(run);
        } else {
            let index = records.len();
            by_path.insert(run.path.clone(), index);
            records.push((run.path.clone(), vec![run]));
        }
    }
    let physical_first_frame = entries[0].frame;
    let elements: Vec<String> = records
        .iter()
        .map(|(path, path_runs)| {
            let timeline = pose_opacity_timeline(
                path_runs,
                first_frame,
                last_frame,
                physical_first_frame,
                duration,
            );
            if let Some(id) = shared_paths.get(path) {
                format!(
                    "<use href=\"#p{}\" opacity=\"{}\">{}</use>",
                    id, timeline.initial, timeline.animate
                )
            } else {
                format!(
                    "<path d=\"{}\" opacity=\"{}\">{}</path>",
                    escape_xml(path),
                    timeline.initial,
                    timeline.animate
                )
            }
        })
        .collect();
    elements.join("\n")
}

struct ResolvedActor {
    player_index: i32,
    color: &'static str,
    is_follower: bool,
    aligned: Vec<Sample>,
    entries: Vec<ActorEntry>,
    pack: Arc<LabPack>,
}

fn render_actor(
    actor: &ResolvedActor,
    match_model: &MatchModel,
    duration: &str,
    shared_paths: &HashMap<Arc<str>, usize>,
) -> String {
    let aligned = &actor.aligned;
    let entries = &actor.entries;
    let pack = &actor.pack;
    if aligned.is_empty() || entries.is_empty() {
        return String::new();
    }
    let first = &entries[0];
    let facing_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| {
            (
                entry.frame,
                if entry.facing < 0 { "-1 1" } else { "1 1" }.to_string(),
            )
        })
        .collect();
    let rotation_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| (entry.frame, fmt(entry.rotation, 2)))
        .collect();
    let stroke_entries: Vec<(i32, String)> = entries
        .iter()
        .map(|entry| (entry.frame, entry.outer_color.to_string()))
        .collect();
    let position_entries: Vec<(i32, String)> = aligned
        .iter()
        .map(|sample| {
            (
                sample.frame,
                format!("{} {}", fmt(sample.x, 2), fmt(sample.y, 2)),
            )
        })
        .collect();
    let facing_animation = build_discrete_changes(
        &facing_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let rotation_animation = build_discrete_changes(
        &rotation_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let stroke_animation = build_discrete_changes(
        &stroke_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let position = linear_animation(
        &position_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let opacity_entries: Vec<(i32, String)> = aligned
        .iter()
        .map(|sample| (sample.frame, fmt(sample.opacity, 3)))
        .collect();
    let opacity_animation = build_discrete_changes(
        &opacity_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let (opacity_attr, opacity_animate) = match opacity_animation {
        Some(animation) => {
            let attr = if animation.initial == "1" {
                String::new()
            } else {
                format!(" opacity=\"{}\"", animation.initial)
            };
            let animate = if animation.changed {
                format!(
                    "<animate attributeName=\"opacity\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
                    animation.values, animation.times, duration
                )
            } else {
                String::new()
            };
            (attr, animate)
        }
        None => (String::new(), String::new()),
    };
    let opacity_line = if opacity_animate.is_empty() {
        String::new()
    } else {
        format!("\n    {opacity_animate}")
    };

    let position_animate = if match_model.last_frame > match_model.first_frame || aligned.len() > 1
    {
        format!(
            "<animateTransform attributeName=\"transform\" type=\"translate\" values=\"{}\" keyTimes=\"{}\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            position.values, position.times, duration
        )
    } else {
        String::new()
    };
    let fallback_position = if position_animate.is_empty() {
        format!(
            "<animateTransform attributeName=\"transform\" type=\"translate\" values=\"{0};{0}\" keyTimes=\"0;1\" calcMode=\"linear\" dur=\"{1}\" repeatCount=\"indefinite\"/>",
            position.initial, duration
        )
    } else {
        String::new()
    };
    let rotation_animate = match rotation_animation {
        Some(animation) if animation.changed => format!(
            "<animateTransform attributeName=\"transform\" type=\"rotate\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            animation.values, animation.times, duration
        ),
        _ => String::new(),
    };
    let facing_animation = facing_animation.unwrap();
    let facing_animate = format!(
        "<animateTransform attributeName=\"transform\" type=\"scale\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
        facing_animation.values, facing_animation.times, duration
    );
    let stroke_animate = match stroke_animation {
        Some(animation) if animation.changed => format!(
            "<animate attributeName=\"stroke\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            animation.values, animation.times, duration
        ),
        _ => String::new(),
    };
    let scale = fmt(pack.scale, 3);
    let body_id = if actor.is_follower {
        format!("pb{}-f", actor.player_index)
    } else {
        format!("pb{}", actor.player_index)
    };
    let poses = build_pose_elements(
        entries,
        match_model.first_frame,
        match_model.last_frame,
        duration,
        shared_paths,
    );
    let shield = render_shield(actor.color, entries, match_model, duration);
    let shine = render_shine(entries, match_model, duration);
    format!(
        "<g class=\"player{}\" data-player=\"{}\"{}>{}\n    <g transform=\"translate({} {})\">\n      {}{}\n      <g id=\"{}\" transform=\"translate(0 8)\">\n        <g transform=\"rotate({})\">\n          {}\n          <g transform=\"translate(0 -8)\">\n            <g transform=\"scale({} {})\">\n              <g transform=\"scale({} 1)\">\n                {}\n                <g transform=\"scale(.1 -.1) translate(-500 -500)\">\n                  <g class=\"poses\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\">{}\n                    {}\n                  </g>\n                </g>\n              </g>\n            </g>\n          </g>\n        </g>\n      </g>\n    </g>\n    {}\n    {}\n  </g>",
        if actor.is_follower { " follower" } else { "" },
        actor.player_index,
        opacity_attr,
        opacity_line,
        fmt(aligned[0].x, 2),
        fmt(aligned[0].y, 2),
        position_animate,
        fallback_position,
        body_id,
        fmt(first.rotation, 2),
        rotation_animate,
        scale,
        scale,
        if first.facing < 0 { -1 } else { 1 },
        facing_animate,
        actor.color,
        first.outer_color,
        stroke_animate,
        poses,
        shield,
        shine
    )
}

struct PercentSegment {
    value: String,
    start_frame: i32,
    end_frame: i32,
}

fn percent_segments(aligned: &[Sample], player: &PlayerModel) -> Vec<PercentSegment> {
    let mut previous = player
        .samples
        .first()
        .and_then(|sample| sample.percent)
        .filter(|value| value.is_finite())
        .unwrap_or(0.0);
    let mut segments: Vec<PercentSegment> = Vec::new();
    for sample in aligned {
        if let Some(percent) = sample.percent.filter(|v| v.is_finite()) {
            previous = percent;
        }
        let value = percent_value(Some(previous));
        if let Some(last) = segments.last_mut() {
            if last.value == value {
                last.end_frame = sample.frame;
                continue;
            }
            last.end_frame = sample.frame;
        }
        segments.push(PercentSegment {
            value,
            start_frame: sample.frame,
            end_frame: sample.frame,
        });
    }
    if let Some(last) = segments.last_mut() {
        last.end_frame = aligned
            .last()
            .map(|sample| sample.frame)
            .unwrap_or(last.end_frame);
    }
    segments
}

fn render_opacity_for_segment(
    segment: &PercentSegment,
    segments: &[PercentSegment],
    match_model: &MatchModel,
    duration: &str,
) -> String {
    if segments.len() <= 1 || match_model.last_frame <= match_model.first_frame {
        return String::new();
    }
    let first_frame = match_model.first_frame;
    let last_frame = match_model.last_frame;
    let start = frame_time(segment.start_frame, first_frame, last_frame);
    let end = frame_time(segment.end_frame, first_frame, last_frame);
    let mut points: Vec<(f64, &str)> = vec![(0.0, if start == 0.0 { "1" } else { "0" })];
    if start > 0.0 && start < 1.0 {
        points.push((start, "1"));
    }
    if end > 0.0 && end < 1.0 {
        points.push((end, "0"));
    }
    points.push((1.0, if end >= 1.0 { "1" } else { "0" }));
    let mut deduped: Vec<(f64, &str)> = Vec::new();
    for point in points {
        if let Some(last) = deduped.last_mut() {
            if point.0 <= last.0 {
                last.1 = point.1;
                continue;
            }
        }
        deduped.push(point);
    }
    if deduped.len() < 2 {
        return String::new();
    }
    format!(
        "<animate attributeName=\"opacity\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
        deduped.iter().map(|p| p.1).collect::<Vec<_>>().join(";"),
        deduped.iter().map(|p| fmt_time(p.0)).collect::<Vec<_>>().join(";"),
        duration
    )
}

struct StockCircle {
    index: i32,
    initial_active: bool,
    animate: String,
}

fn render_stock_circles(
    player: &PlayerModel,
    aligned: &[Sample],
    match_model: &MatchModel,
    duration: &str,
) -> Vec<StockCircle> {
    let mut max_stocks = 1.max(player.start_stocks);
    let mut previous_stocks = aligned
        .first()
        .and_then(|sample| sample.stocks)
        .unwrap_or(max_stocks);
    let mut stock_entries: Vec<(i32, i32)> = Vec::new();
    for sample in aligned {
        if let Some(stocks) = sample.stocks {
            previous_stocks = stocks;
        }
        max_stocks = max_stocks.max(previous_stocks);
        stock_entries.push((sample.frame, previous_stocks));
    }
    let mut circles = Vec::new();
    for index in 0..max_stocks {
        let active_entries: Vec<(i32, String)> = stock_entries
            .iter()
            .map(|(frame, stocks)| (*frame, if *stocks > index { "1" } else { "0" }.to_string()))
            .collect();
        let opacity = build_discrete_changes(
            &active_entries,
            match_model.first_frame,
            match_model.last_frame,
        );
        let initial_active = stock_entries
            .first()
            .map(|(_, stocks)| *stocks > index)
            .unwrap_or(false);
        let animate = match opacity {
            Some(opacity) if opacity.changed => format!(
                "<animate attributeName=\"opacity\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
                opacity.values, opacity.times, duration
            ),
            _ => String::new(),
        };
        circles.push(StockCircle {
            index,
            initial_active,
            animate,
        });
    }
    circles
}

fn render_hud(match_model: &MatchModel, duration: &str) -> String {
    if match_model.players.is_empty() {
        return String::new();
    }
    let n = match_model.players.len();
    let pad = 22.0;
    let mut parts = Vec::new();
    for (index, player) in match_model.players.iter().enumerate() {
        let aligned = align_samples(&player.samples, match_model);
        if aligned.is_empty() {
            continue;
        }
        let compact = n > 2;
        let anchor;
        let x;
        if n <= 2 {
            anchor = if index == 0 { "start" } else { "end" };
            x = if index == 0 { pad } else { VIEW_W - pad };
        } else {
            anchor = "start";
            let column_width = (VIEW_W - pad * 2.0) / n as f64;
            x = pad + column_width * index as f64;
        }

        let stock_circles = render_stock_circles(player, &aligned, match_model, duration);
        let circle_radius = if compact { 4.5 } else { 5.5 };
        let circle_gap = if compact { 12.0 } else { 15.0 };
        let name_y = pad + if compact { 1.0 } else { 2.0 };
        let percent_y = pad + if compact { 23.0 } else { 29.0 };
        let stock_y = pad + if compact { 36.0 } else { 47.0 };
        let stock_markup: String = stock_circles
            .iter()
            .map(|circle| {
                let cx = if anchor == "end" {
                    x - circle_radius - circle.index as f64 * circle_gap
                } else {
                    x + circle_radius + circle.index as f64 * circle_gap
                };
                format!(
                    "<circle class=\"stock\" cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"#000000\" stroke-width=\"1.5\" opacity=\"{}\">{}</circle>",
                    fmt(cx, 2),
                    fmt(stock_y, 2),
                    circle_radius,
                    player.color,
                    if circle.initial_active { "1" } else { "0" },
                    circle.animate
                )
            })
            .collect();

        let percent_size = if compact { 20 } else { 26 };
        let name_size = if compact { 12 } else { 14 };
        let segments = percent_segments(&aligned, player);
        let percent_markup: String = segments
            .iter()
            .map(|segment| {
                let opacity = if segment.start_frame == match_model.first_frame
                    && segment.end_frame == match_model.last_frame
                {
                    String::new()
                } else {
                    render_opacity_for_segment(segment, &segments, match_model, duration)
                };
                let initial_visible = segments.len() == 1 || segment.start_frame == match_model.first_frame;
                format!(
                    "<text class=\"hud-percent\" x=\"{}\" y=\"{}\" text-anchor=\"{}\" font-size=\"{}\" font-weight=\"700\" fill=\"{}\" stroke=\"#ffffff\" stroke-width=\"4\" paint-order=\"stroke\" opacity=\"{}\">{}{}</text>",
                    fmt(x, 2),
                    fmt(percent_y, 2),
                    anchor,
                    percent_size,
                    player.color,
                    if initial_visible { "1" } else { "0" },
                    escape_xml(&segment.value),
                    opacity
                )
            })
            .collect::<Vec<_>>()
            .join("");

        let raw_name = player.name.clone();
        let short_name = if raw_name.chars().count() > 22 {
            let prefix: String = raw_name.chars().take(21).collect();
            format!("{prefix}…")
        } else {
            raw_name
        };
        let character = player.character.trim();
        let label = if character.is_empty() {
            short_name
        } else {
            format!("{short_name} ({character})")
        };
        parts.push(format!(
            "<g class=\"hud-player\" data-player=\"{}\">\n      <text class=\"hud-name\" x=\"{}\" y=\"{}\" text-anchor=\"{}\" font-size=\"{}\" font-weight=\"700\" fill=\"{}\" stroke=\"#ffffff\" stroke-width=\"3\" paint-order=\"stroke\">{}</text>\n      {}\n      {}\n    </g>",
            player.player_index,
            fmt(x, 2),
            fmt(name_y, 2),
            anchor,
            name_size,
            player.color,
            escape_xml(&label),
            percent_markup,
            stock_markup
        ));
    }
    format!("<g class=\"hud\">{}</g>", parts.join("\n"))
}

struct BubbleFrame {
    frame: i32,
    visible: bool,
    bx: f64,
    by: f64,
    angle: f64,
}

struct MagnifierData {
    player_index: i32,
    color: &'static str,
    opacity_initial: String,
    opacity_animate: String,
    translate_initial: String,
    translate_animate: String,
    rotate_initial: String,
    rotate_animate: String,
}

fn prepare_magnifier(
    actor: &ResolvedActor,
    match_model: &MatchModel,
    camera: &CameraTrack,
    duration: &str,
) -> Option<MagnifierData> {
    if actor.is_follower || actor.aligned.is_empty() {
        return None;
    }
    let mut frames: Vec<BubbleFrame> = Vec::with_capacity(actor.aligned.len());
    for sample in &actor.aligned {
        let camera_frame = camera.at(sample.frame);
        let (sx, sy) = CameraTrack::screen_point(&camera_frame, sample.x, sample.y);
        let dead = (0..=10).contains(&sample.state_id);
        let offscreen = sx < 0.0 || sx > VIEW_W || sy < 0.0 || sy > VIEW_H;
        let visible = offscreen && !dead && sample.opacity > 0.01;
        let (bx, by) = mag_safe_position(sx, sy);
        let dx = sx - bx;
        let dy = sy - by;
        let angle = if dx.abs() < 1e-9 && dy.abs() < 1e-9 {
            0.0
        } else {
            dy.atan2(dx).to_degrees()
        };
        frames.push(BubbleFrame {
            frame: sample.frame,
            visible,
            bx,
            by,
            angle,
        });
    }
    if !frames.iter().any(|frame| frame.visible) {
        return None;
    }

    let opacity_entries: Vec<(i32, String)> = frames
        .iter()
        .map(|frame| {
            (
                frame.frame,
                if frame.visible { "1" } else { "0" }.to_string(),
            )
        })
        .collect();
    let opacity = build_discrete_changes(
        &opacity_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let (opacity_initial, opacity_animate) = match opacity {
        Some(animation) => {
            let animate = if animation.changed {
                format!(
                    "<animate attributeName=\"opacity\" values=\"{}\" keyTimes=\"{}\" calcMode=\"discrete\" dur=\"{}\" repeatCount=\"indefinite\"/>",
                    animation.values, animation.times, duration
                )
            } else {
                String::new()
            };
            (animation.initial, animate)
        }
        None => ("0".to_string(), String::new()),
    };

    let mut key_frames: BTreeSet<i32> = BTreeSet::new();
    let first_frame = frames[0].frame;
    let last_frame = frames[frames.len() - 1].frame;
    key_frames.insert(first_frame);
    key_frames.insert(last_frame);
    for index in 0..frames.len() {
        let frame = &frames[index];
        let transition = index > 0 && frames[index - 1].visible != frame.visible;
        if transition || (frame.visible && (frame.frame - first_frame) % MAG_POSITION_STEP == 0) {
            key_frames.insert(frame.frame);
        }
        if index > 0 && frames[index - 1].visible && !frame.visible {
            key_frames.insert(frames[index - 1].frame);
        }
    }
    let by_frame: HashMap<i32, usize> = frames
        .iter()
        .enumerate()
        .map(|(index, frame)| (frame.frame, index))
        .collect();
    let mut translate_entries: Vec<(i32, String)> = Vec::new();
    let mut rotate_entries: Vec<(i32, String)> = Vec::new();
    let mut previous_angle: Option<f64> = None;
    for frame_number in key_frames {
        let Some(index) = by_frame.get(&frame_number).copied() else {
            continue;
        };
        let frame = &frames[index];
        translate_entries.push((
            frame_number,
            format!("{} {}", fmt(frame.bx, 1), fmt(frame.by, 1)),
        ));
        let mut angle = frame.angle;
        if let Some(previous) = previous_angle {
            while angle - previous > 180.0 {
                angle -= 360.0;
            }
            while angle - previous < -180.0 {
                angle += 360.0;
            }
        }
        previous_angle = Some(angle);
        rotate_entries.push((frame_number, fmt(angle, 1)));
    }
    let translate = linear_animation(
        &translate_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let rotate = linear_animation(
        &rotate_entries,
        match_model.first_frame,
        match_model.last_frame,
    );
    let constant = |animation: &LinearAnimation| {
        animation
            .values
            .split(';')
            .all(|value| value == animation.initial)
    };
    let translate_animate = if constant(&translate) {
        String::new()
    } else {
        format!(
            "<animateTransform attributeName=\"transform\" type=\"translate\" values=\"{}\" keyTimes=\"{}\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            translate.values, translate.times, duration
        )
    };
    let rotate_animate = if constant(&rotate) {
        String::new()
    } else {
        format!(
            "<animateTransform attributeName=\"transform\" type=\"rotate\" values=\"{}\" keyTimes=\"{}\" calcMode=\"linear\" dur=\"{}\" repeatCount=\"indefinite\"/>",
            rotate.values, rotate.times, duration
        )
    };
    Some(MagnifierData {
        player_index: actor.player_index,
        color: actor.color,
        opacity_initial,
        opacity_animate,
        translate_initial: translate.initial,
        translate_animate,
        rotate_initial: rotate.initial,
        rotate_animate,
    })
}

fn render_magnifier(data: &MagnifierData) -> String {
    format!(
        "<g class=\"magnifier\" data-player=\"{}\" opacity=\"{}\">\n      {}\n      <g transform=\"translate({})\">\n        {}\n        <circle class=\"magnifier-bg\" cx=\"0\" cy=\"0\" r=\"{}\" stroke=\"{}\" stroke-width=\"4\"/>\n        <g clip-path=\"url(#mc{})\">\n          <g transform=\"translate(0 {}) scale({} -{})\">\n            <use href=\"#pb{}\"/>\n          </g>\n        </g>\n        <polygon points=\"33,-5 45,0 33,5\" fill=\"{}\" transform=\"rotate({})\">\n          {}\n        </polygon>\n      </g>\n    </g>",
        data.player_index,
        data.opacity_initial,
        data.opacity_animate,
        data.translate_initial,
        data.translate_animate,
        fmt(MAG_RADIUS, 2),
        data.color,
        data.player_index,
        fmt(MAG_VERTICAL_OFFSET, 2),
        fmt(MAG_ZOOM, 2),
        fmt(MAG_ZOOM, 2),
        data.player_index,
        data.color,
        data.rotate_initial,
        data.rotate_animate
    )
}

fn style_block() -> &'static str {
    r#"<style>
    svg { background: transparent; font-family: "Segoe UI", "Helvetica Neue", Helvetica, Arial, sans-serif; }
    .stage-shape { fill: #1e293b; stroke: #1e293b; }
    .platform { fill: none; stroke: #1e293b; }
    .randall { fill: none; stroke: #94a3b8; }
    .timeline-track { fill: #cbd5e1; opacity: .6; }
    .timeline-fill { fill: #2563eb; }
    .timeline-knob { fill: #2563eb; }
    .timeline-label { fill: #334155; font-size: 10px; font-weight: 600; }
    .replay-date { fill: #475569; font-size: 9px; }
    .magnifier-bg { fill: #e2e8f0; fill-opacity: .92; }
    .hud-name { stroke: #ffffff; stroke-width: 3px; paint-order: stroke; }
    .hud-percent { stroke: #ffffff; stroke-width: 4px; paint-order: stroke; }
    .stock { stroke: #000000; }
    @media (prefers-color-scheme: dark) {
      .stage-shape { fill: #475569; stroke: #cbd5e1; }
      .platform { stroke: #cbd5e1; }
      .randall { stroke: #cbd5e1; }
      .timeline-track { fill: #475569; }
      .timeline-fill { fill: #60a5fa; }
      .timeline-knob { fill: #60a5fa; }
      .timeline-label { fill: #cbd5e1; }
      .replay-date { fill: #94a3b8; }
      .magnifier-bg { fill: #1e293b; fill-opacity: .92; }
      .hud-name { stroke: #0f172a; }
      .hud-percent { stroke: #0f172a; }
      .stock { stroke: #ffffff; }
    }
  </style>"#
}

/// Render a complete match model as a self-contained animated SVG.
pub fn render_match_svg(match_model: &MatchModel, options: &RenderOptions) -> String {
    let width = options.width.map(|w| w.max(1)).unwrap_or(DEFAULT_WIDTH);
    let height = match options.height {
        Some(h) if h >= 1 => h,
        _ => ((width as f64 * VIEW_H / VIEW_W) + 0.5).floor() as i32,
    };
    let total_seconds = match_model.duration_seconds + LOOP_HOLD_SECONDS;
    let duration = duration_string(total_seconds);
    let matchup = match_model
        .players
        .iter()
        .map(|player| player.character.as_str())
        .collect::<Vec<_>>()
        .join(" vs ");
    let names = match_model
        .players
        .iter()
        .map(|player| player.name.as_str())
        .collect::<Vec<_>>()
        .join(" vs ");
    let camera = CameraTrack::from_model(match_model);
    let initial_camera = camera.initial();
    let (camera_scale_animate, camera_translate_animate) =
        camera.animations(match_model.first_frame, match_model.last_frame, &duration);

    let mut resolved_actors: Vec<ResolvedActor> = Vec::new();
    for player in &match_model.players {
        let view = ActorView {
            character_id: player.character_id,
            character: &player.character,
            internal_id: None,
            samples: &player.samples,
            is_follower: false,
        };
        let (aligned, entries, pack) = resolve_actor_entries(&view, match_model);
        if !aligned.is_empty() && !entries.is_empty() {
            resolved_actors.push(ResolvedActor {
                player_index: player.player_index,
                color: player.color,
                is_follower: false,
                aligned,
                entries,
                pack,
            });
        }
        if let Some(follower) = &player.follower {
            if !follower.samples.is_empty() {
                let follower_view = ActorView {
                    character_id: player.character_id,
                    character: &player.character,
                    internal_id: follower.internal_id,
                    samples: &follower.samples,
                    is_follower: true,
                };
                let (aligned, entries, pack) = resolve_actor_entries(&follower_view, match_model);
                if !aligned.is_empty() && !entries.is_empty() {
                    resolved_actors.push(ResolvedActor {
                        player_index: player.player_index,
                        color: follower.color,
                        is_follower: true,
                        aligned,
                        entries,
                        pack,
                    });
                }
            }
        }
    }

    let mut path_counts: HashMap<Arc<str>, usize> = HashMap::new();
    for actor in &resolved_actors {
        let mut seen: HashSet<Arc<str>> = HashSet::new();
        for entry in &actor.entries {
            if seen.insert(entry.path.clone()) {
                *path_counts.entry(entry.path.clone()).or_insert(0) += 1;
            }
        }
    }
    let mut shared_path_list: Vec<Arc<str>> = Vec::new();
    let mut shared_path_ids: HashMap<Arc<str>, usize> = HashMap::new();
    for actor in &resolved_actors {
        let mut seen: HashSet<Arc<str>> = HashSet::new();
        for entry in &actor.entries {
            if !seen.insert(entry.path.clone()) {
                continue;
            }
            if path_counts.get(&entry.path).copied().unwrap_or(0) >= 2
                && !shared_path_ids.contains_key(&entry.path)
            {
                let id = shared_path_list.len();
                shared_path_ids.insert(entry.path.clone(), id);
                shared_path_list.push(entry.path.clone());
            }
        }
    }
    let shared_path_lookup: HashMap<Arc<str>, usize> = shared_path_ids.clone();

    let item_shapes: Vec<Option<String>> = match_model
        .items
        .iter()
        .map(|track| {
            track
                .samples
                .first()
                .and_then(|first| item_shape(track.type_id, first.state, first.missile_type))
        })
        .collect();
    let mut shape_counts: HashMap<String, usize> = HashMap::new();
    for shape in item_shapes.iter().flatten() {
        *shape_counts.entry(shape.clone()).or_insert(0) += 1;
    }
    let mut shared_shape_list: Vec<String> = Vec::new();
    let mut shared_shape_ids: HashMap<String, usize> = HashMap::new();
    for shape in item_shapes.iter().flatten() {
        if shape_counts.get(shape).copied().unwrap_or(0) >= 2
            && !shared_shape_ids.contains_key(shape)
        {
            let id = shared_shape_list.len();
            shared_shape_ids.insert(shape.clone(), id);
            shared_shape_list.push(shape.clone());
        }
    }

    let magnifier_data: Vec<MagnifierData> = resolved_actors
        .iter()
        .filter_map(|actor| prepare_magnifier(actor, match_model, &camera, &duration))
        .collect();

    let mut defs_parts: Vec<String> = Vec::new();
    for data in &magnifier_data {
        defs_parts.push(format!(
            "<clipPath id=\"mc{}\"><circle cx=\"0\" cy=\"0\" r=\"{}\"/></clipPath>",
            data.player_index,
            fmt(MAG_CLIP_RADIUS, 2)
        ));
    }
    for (id, path) in shared_path_list.iter().enumerate() {
        defs_parts.push(format!("<path id=\"p{id}\" d=\"{}\"/>", escape_xml(path)));
    }
    for (id, shape) in shared_shape_list.iter().enumerate() {
        defs_parts.push(format!("<g id=\"s{id}\">{shape}</g>"));
    }
    let defs_block = if defs_parts.is_empty() {
        String::new()
    } else {
        format!("  <defs>\n    {}\n  </defs>\n", defs_parts.join("\n    "))
    };

    let actors: Vec<String> = resolved_actors
        .iter()
        .map(|actor| render_actor(actor, match_model, &duration, &shared_path_lookup))
        .collect();
    let stage_markup = render_stage(match_model, &duration);
    let items_markup = render_items(match_model, &duration, &item_shapes, &shared_shape_ids);
    let camera_layer = format!(
        "<g class=\"camera-root\" transform=\"translate({} {})\">\n    <g class=\"camera-scale\" transform=\"scale({} {})\">\n      {}\n      <g transform=\"scale(1 -1)\">\n        <g class=\"camera-pan\" transform=\"translate({} {})\">\n          {}\n          <g class=\"world\">\n            {}\n            {}\n            {}\n          </g>\n        </g>\n      </g>\n    </g>\n  </g>",
        fmt(VIEW_W / 2.0, 2),
        fmt(VIEW_H / 2.0, 2),
        fmt(initial_camera.scale, 3),
        fmt(initial_camera.scale, 3),
        camera_scale_animate,
        fmt(-initial_camera.cx, 2),
        fmt(-initial_camera.cy, 2),
        camera_translate_animate,
        stage_markup,
        actors.join("\n"),
        items_markup
    );
    let magnifier_markup: Vec<String> = magnifier_data.iter().map(render_magnifier).collect();
    let magnifier_block = if magnifier_markup.is_empty() {
        String::new()
    } else {
        format!(
            "  <g class=\"magnifiers\">\n    {}\n  </g>\n",
            magnifier_markup.join("\n    ")
        )
    };

    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 730 600\" role=\"img\" aria-labelledby=\"title desc\" preserveAspectRatio=\"xMidYMid meet\" style=\"height: auto;\">\n  <title id=\"title\">{} on {}</title>\n  <desc id=\"desc\">Animated SVG of {} ({}) on {}; {} second replay with a 3 second hold before looping.</desc>\n  {}\n{}  {}\n{}  {}\n</svg>",
        escape_xml(&matchup),
        escape_xml(match_model.stage.name),
        escape_xml(&names),
        escape_xml(&matchup),
        escape_xml(match_model.stage.name),
        fixed(match_model.duration_seconds, 2),
        style_block(),
        defs_block,
        camera_layer,
        magnifier_block,
        render_hud(match_model, &duration)
    );
    let retimed = retime_animations(document, match_model.duration_seconds, total_seconds);
    if let Some(position) = retimed.rfind("</svg>") {
        let mut out = String::with_capacity(retimed.len() + 1024);
        out.push_str(&retimed[..position]);
        out.push_str(&render_timeline(match_model, total_seconds, &duration));
        out.push_str("\n</svg>");
        out
    } else {
        retimed
    }
}
