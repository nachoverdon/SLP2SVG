//! Slippi external character ids and SlippiLab-compatible fighter colors.

pub const CHARACTER_NAMES: &[&str] = &[
    "Captain Falcon",
    "Donkey Kong",
    "Fox",
    "Mr. Game & Watch",
    "Kirby",
    "Bowser",
    "Link",
    "Luigi",
    "Mario",
    "Marth",
    "Mewtwo",
    "Ness",
    "Peach",
    "Pikachu",
    "Ice Climbers",
    "Jigglypuff",
    "Samus",
    "Yoshi",
    "Zelda",
    "Sheik",
    "Falco",
    "Young Link",
    "Dr. Mario",
    "Roy",
    "Pichu",
    "Ganondorf",
];

/// Slippi external character id -> SlippiLab internal character id.
pub const EXTERNAL_TO_INTERNAL: &[usize] = &[
    2, 3, 1, 24, 4, 5, 6, 17, 0, 18, 16, 8, 9, 12, 10, 15, 13, 14, 19, 7, 22, 20, 21, 26, 23, 25,
];

pub struct ColorScheme {
    pub key: &'static str,
    pub light: &'static str,
    pub dark: &'static str,
}

const COLOR_SCHEMES: &[ColorScheme] = &[
    ColorScheme {
        key: "red-700",
        light: "#B91C1C",
        dark: "#EF4444",
    },
    ColorScheme {
        key: "red-600",
        light: "#DC2626",
        dark: "#F87171",
    },
    ColorScheme {
        key: "red-800",
        light: "#991B1B",
        dark: "#EF4444",
    },
    ColorScheme {
        key: "blue-700",
        light: "#1D4ED8",
        dark: "#3B82F6",
    },
    ColorScheme {
        key: "blue-600",
        light: "#2563EB",
        dark: "#60A5FA",
    },
    ColorScheme {
        key: "blue-800",
        light: "#1E40AF",
        dark: "#3B82F6",
    },
    ColorScheme {
        key: "yellow-500",
        light: "#EAB308",
        dark: "#FACC15",
    },
    ColorScheme {
        key: "yellow-400",
        light: "#FACC15",
        dark: "#FDE047",
    },
    ColorScheme {
        key: "green-700",
        light: "#15803D",
        dark: "#22C55E",
    },
    ColorScheme {
        key: "green-600",
        light: "#16A34A",
        dark: "#4ADE80",
    },
    ColorScheme {
        key: "green-800",
        light: "#166534",
        dark: "#22C55E",
    },
];

const SOLO_SCHEMES: &[(&str, &str)] = &[
    ("red-700", "red-600"),
    ("blue-700", "blue-600"),
    ("yellow-500", "yellow-400"),
    ("green-700", "green-600"),
];

const TEAM_SCHEMES: &[(&str, &str)] = &[
    ("red-800", "red-600"),
    ("green-800", "green-600"),
    ("blue-800", "blue-600"),
];

fn color_scheme(key: &str) -> &'static ColorScheme {
    COLOR_SCHEMES
        .iter()
        .find(|scheme| scheme.key == key)
        .expect("known color scheme")
}

pub fn character_name(external_id: i32) -> String {
    if external_id >= 0 {
        if let Some(name) = CHARACTER_NAMES.get(external_id as usize) {
            return (*name).to_string();
        }
        return format!("Character {external_id}");
    }
    "Unknown".to_string()
}

pub fn internal_character_id(external_id: i32) -> Option<usize> {
    if external_id < 0 {
        return None;
    }
    EXTERNAL_TO_INTERNAL.get(external_id as usize).copied()
}

/// Pick SlippiLab's player palette for a slot.
pub fn color_scheme_for(
    order: i32,
    is_teams: bool,
    team_id: Option<i32>,
    team_shade: i32,
    nana: bool,
) -> &'static ColorScheme {
    if is_teams {
        let team = team_id
            .filter(|id| *id >= 0 && (*id as usize) < TEAM_SCHEMES.len())
            .map(|id| id as usize)
            .unwrap_or(0);
        let pair = TEAM_SCHEMES[team];
        let shade = if nana {
            1
        } else if team_shade >= 0 {
            team_shade
        } else {
            0
        };
        let key = if shade == 0 { pair.0 } else { pair.1 };
        return color_scheme(key);
    }
    let len = SOLO_SCHEMES.len() as i32;
    let index = order.rem_euclid(len) as usize;
    let pair = SOLO_SCHEMES[index];
    let key = if nana { pair.1 } else { pair.0 };
    color_scheme(key)
}

pub fn color_for_player(index: i32) -> &'static str {
    color_scheme_for(index, false, None, 0, false).light
}
