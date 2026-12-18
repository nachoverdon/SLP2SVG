//! Projectile/item visuals for Slippi's item update stream. Sizes follow the
//! hitbox-space sizes used by SlippiLab's viewer (1/256 world units), while
//! colours keep each projectile recognizable against the stage. Effects with
//! no useful visual (shadows, capes, the blaster prop itself) are skipped.

use crate::util::fmt;

const HITBOX: f64 = 1.0 / 256.0;

fn is_laser(type_id: i32) -> bool {
    matches!(type_id, 0x36 | 0x37)
}

fn is_fireball(type_id: i32) -> bool {
    matches!(type_id, 0x30 | 0x69)
}

fn is_skipped(type_id: i32) -> bool {
    matches!(
        type_id,
        0x38 | 0x39 // Fox/Falco shadows
            | 0x4a | 0x4b // Fox/Falco blaster prop
            | 0x53 | 0x54 // Mario/Dr. Mario cape
    )
}

fn laser_shape(type_id: i32) -> String {
    let offsets: &[f64] = if type_id == 0x37 {
        &[-200.0, -933.0, -1666.0, -2400.0]
    } else {
        &[-200.0, -933.0, -1666.0]
    };
    let points: Vec<f64> = offsets.iter().map(|offset| offset * HITBOX).collect();
    let first = points[0];
    let last = points[points.len() - 1];
    let radius = fmt(300.0 * HITBOX, 2);
    let mut circles = String::new();
    for offset in &points {
        circles.push_str(&format!(
            "<circle cx=\"{}\" cy=\"0\" r=\"{}\" fill=\"#ef4444\"/>",
            fmt(*offset, 2),
            radius
        ));
    }
    format!(
        "<g class=\"item-laser\"><line x1=\"{}\" y1=\"0\" x2=\"{}\" y2=\"0\" stroke=\"#ef4444\" stroke-width=\".8\" stroke-linecap=\"round\"/>{}</g>",
        fmt(first, 2),
        fmt(last, 2),
        circles
    )
}

fn pill_shape() -> String {
    "<g class=\"item-pill\">\n    <path d=\"M0 -1 H-1 A1 1 0 0 0 -1 1 H0 Z\" fill=\"#ef4444\"/>\n    <path d=\"M0 -1 H1 A1 1 0 0 1 1 1 H0 Z\" fill=\"#f8fafc\"/>\n    <path d=\"M-1 -1 H1 A1 1 0 0 1 1 1 H-1 A1 1 0 0 1 -1 -1 Z\" fill=\"none\" stroke=\"#991b1b\" stroke-width=\".18\"/>\n  </g>".to_string()
}

fn fireball_shape(type_id: i32) -> String {
    let luigi = type_id == 0x69;
    let radius = (if luigi { 500.0 } else { 600.0 }) * HITBOX;
    format!(
        "<circle class=\"item-fireball\" cx=\"0\" cy=\"0\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\".25\"/>",
        fmt(radius, 2),
        if luigi { "#22c55e" } else { "#f97316" },
        if luigi { "#15803d" } else { "#c2410c" }
    )
}

/// Return an SVG fragment in local item coordinates, or `None` for hidden effects.
pub fn item_shape(type_id: i32, state: Option<i32>, missile_type: Option<i32>) -> Option<String> {
    if is_skipped(type_id) {
        return None;
    }
    if is_laser(type_id) {
        return Some(laser_shape(type_id));
    }
    if is_fireball(type_id) {
        return Some(fireball_shape(type_id));
    }

    let shape = match type_id {
        0x31 => pill_shape(), // Dr. Mario's pill
        0x3a | 0x3b => "<circle class=\"item-bomb\" cx=\"0\" cy=\"0\" r=\"2\" fill=\"#334155\" stroke=\"#0f172a\" stroke-width=\".3\"/>".to_string(),
        0x4f | 0x50 => format!(
            "<circle class=\"item-needle\" cx=\"0\" cy=\"0\" r=\"{}\" fill=\"#e2e8f0\" stroke=\"#64748b\" stroke-width=\".2\"/>",
            fmt(500.0 * HITBOX, 2)
        ),
        0x56 => {
            let exploding = state == Some(2);
            let radius = (if exploding { 2500.0 } else { 1000.0 }) * HITBOX;
            format!(
                "<circle class=\"item-egg\" cx=\"0\" cy=\"0\" r=\"{}\" fill=\"{}\" stroke=\"#d97706\" stroke-width=\".25\" opacity=\"{}\"/>",
                fmt(radius, 2),
                if exploding { "#f59e0b" } else { "#fef3c7" },
                if exploding { ".8" } else { "1" }
            )
        }
        0x5d => {
            let exploding = state == Some(3);
            let radius = (if exploding { 1536.0 } else { 500.0 }) * HITBOX;
            format!(
                "<circle class=\"item-bomb\" cx=\"0\" cy=\"0\" r=\"{}\" fill=\"{}\" stroke=\"#475569\" stroke-width=\".25\" opacity=\"{}\"/>",
                fmt(radius, 2),
                if exploding { "#f97316" } else { "#94a3b8" },
                if exploding { ".8" } else { "1" }
            )
        }
        0x5e => format!(
            "<circle class=\"item-chargeshot\" cx=\"0\" cy=\"0\" r=\"{}\" fill=\"#cbd5e1\" stroke=\"#64748b\" stroke-width=\".3\"/>",
            fmt(700.0 * HITBOX, 2)
        ),
        0x5f => {
            let radius = (if missile_type == Some(0) { 500.0 } else { 600.0 }) * HITBOX;
            format!(
                "<circle class=\"item-missile\" cx=\"0\" cy=\"0\" r=\"{}\" fill=\"#94a3b8\" stroke=\"#475569\" stroke-width=\".3\"/>",
                fmt(radius, 2)
            )
        }
        0x63 => format!(
            "<g class=\"item-turnip\">\n        <circle cx=\"0\" cy=\"0\" r=\"{}\" fill=\"#f5f5f4\" stroke=\"#a3a3a3\" stroke-width=\".25\"/>\n        <path d=\"M0 -2.2 L-.7 -3.1 H.7 Z\" fill=\"#22c55e\"/>\n      </g>",
            fmt(600.0 * HITBOX, 2)
        ),
        _ => "<circle class=\"item-marker\" cx=\"0\" cy=\"0\" r=\"2\" fill=\"#94a3b8\" stroke=\"#f8fafc\" stroke-width=\".3\"/>".to_string(),
    };
    Some(shape)
}
