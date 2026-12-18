//! Exact stage geometry from SlippiLab (MIT), in Melee world units (y-up,
//! origin at the centre of the main stage's top surface).
//!
//! Only the six standard competitive stages are supported. Pokémon Stadium is
//! rendered in its frozen (no transformations) layout.

use std::collections::HashMap;
use std::sync::LazyLock;

pub const FOD_INITIAL_LEFT_HEIGHT: f64 = 20.0;
pub const FOD_INITIAL_RIGHT_HEIGHT: f64 = 27.44186047;
pub const FOD_HEIGHT_COEFFICIENT: f64 = 0.80625;

pub const SUPPORTED_STAGE_NAMES: &str =
    "Battlefield, Final Destination, Yoshi's Story, Dream Land, Pokémon Stadium (Frozen) and Fountain of Dreams";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageDynamic {
    Fod,
    Randall,
}

#[derive(Debug, Clone, Copy)]
pub struct FodSide {
    pub x1: f64,
    pub x2: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct FodCenter {
    pub x1: f64,
    pub x2: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct FodGeometry {
    pub left: FodSide,
    pub right: FodSide,
    pub center: FodCenter,
}

pub struct Stage {
    pub id: i32,
    pub name: &'static str,
    /// `[[left, bottom], [right, top]]`
    pub blastzones: [[f64; 2]; 2],
    pub main: &'static [[f64; 2]],
    /// `[x1, y, x2]`
    pub platforms: &'static [[f64; 3]],
    pub dynamic: Option<StageDynamic>,
    pub fod: Option<FodGeometry>,
}

static STAGES: LazyLock<HashMap<i32, Stage>> = LazyLock::new(|| {
    let mut map = HashMap::new();

    map.insert(
        2,
        Stage {
            id: 2,
            name: "Fountain of Dreams",
            blastzones: [[-198.75, -146.25], [198.75, 202.5]],
            main: &[
                [-63.33, 0.62],
                [-53.5, 0.62],
                [-51.0, 0.0],
                [51.0, 0.0],
                [53.5, 0.62],
                [63.33, 0.62],
                [63.35, 0.62],
                [63.35, -4.5],
                [59.33, -15.0],
                [56.9, -19.5],
                [55.0, -27.0],
                [52.0, -32.0],
                [48.0, -38.0],
                [41.0, -42.0],
                [19.0, -49.5],
                [13.0, -54.5],
                [10.0, -62.0],
                [8.8, -72.0],
                [8.8, -150.0],
                [-8.8, -150.0],
                [-8.8, -72.0],
                [-10.0, -62.0],
                [-13.0, -54.5],
                [-19.0, -49.5],
                [-41.0, -42.0],
                [-48.0, -38.0],
                [-52.0, -32.0],
                [-55.0, -27.0],
                [-56.9, -19.5],
                [-59.33, -15.0],
                [-63.35, -4.5],
                [-63.35, 0.62],
                [-63.35, -4.5],
                [-63.33, 0.62],
            ],
            platforms: &[],
            dynamic: Some(StageDynamic::Fod),
            fod: Some(FodGeometry {
                left: FodSide {
                    x1: -49.5,
                    x2: -21.0,
                },
                right: FodSide { x1: 21.0, x2: 49.5 },
                center: FodCenter {
                    x1: -14.25,
                    x2: 14.25,
                    y: 42.75,
                },
            }),
        },
    );

    map.insert(
        3,
        Stage {
            id: 3,
            name: "Pokémon Stadium (Frozen)",
            blastzones: [[-230.0, -111.0], [230.0, 180.0]],
            main: &[
                [87.75, 0.0],
                [87.75, -4.0],
                [73.75, -15.0],
                [73.75, -17.75],
                [60.0, -17.75],
                [60.0, -38.0],
                [15.0, -60.0],
                [15.0, -112.0],
                [-15.0, -112.0],
                [-15.0, -60.0],
                [-60.0, -38.0],
                [-60.0, -17.75],
                [-73.75, -17.75],
                [-73.75, -15.0],
                [-87.75, -4.0],
                [-87.75, 0.0],
                [87.75, 0.0],
            ],
            platforms: &[[-55.0, 25.0, -25.0], [25.0, 25.0, 55.0]],
            dynamic: None,
            fod: None,
        },
    );

    map.insert(
        8,
        Stage {
            id: 8,
            name: "Yoshi's Story",
            blastzones: [[-175.7, -91.0], [173.6, 169.0]],
            main: &[
                [-54.0, -91.0],
                [-54.0, -47.0],
                [-53.0, -46.0],
                [-53.0, -31.0],
                [-54.0, -30.0],
                [-54.0, -28.0],
                [-53.0, -27.0],
                [-53.0, -12.0],
                [-53.0, -12.0],
                [-54.0, -11.0],
                [-55.0, -8.0],
                [-56.0, -7.0],
                [-56.0, -3.5],
                [-39.0, 0.0],
                [39.0, 0.0],
                [56.0, -3.5],
                [56.0, -7.0],
                [55.0, -8.0],
                [54.0, -11.0],
                [53.0, -12.0],
                [53.0, -27.0],
                [54.0, -28.0],
                [54.0, -30.0],
                [53.0, -31.0],
                [53.0, -46.0],
                [54.0, -47.0],
                [54.0, -91.0],
                [-54.0, -91.0],
            ],
            platforms: &[
                [-59.5, 23.45, -28.0],
                [28.0, 23.45, 59.5],
                [-15.75, 42.0, 15.75],
            ],
            dynamic: Some(StageDynamic::Randall),
            fod: None,
        },
    );

    map.insert(
        28,
        Stage {
            id: 28,
            name: "Dream Land",
            blastzones: [[-255.0, -123.0], [255.0, 250.0]],
            main: &[
                [-76.5, -11.0],
                [-77.25, 0.0],
                [77.25, 0.0],
                [76.5, -11.0],
                [76.5, -11.0],
                [65.75, -36.0],
                [-65.75, -36.0],
                [-76.5, -11.0],
            ],
            platforms: &[
                [-61.393, 30.142, -31.725],
                [31.704, 30.243, 63.075],
                [-19.018, 51.425, 19.017],
            ],
            dynamic: None,
            fod: None,
        },
    );

    map.insert(
        31,
        Stage {
            id: 31,
            name: "Battlefield",
            blastzones: [[-224.0, -108.8], [224.0, 200.0]],
            main: &[
                [-68.4, 0.0],
                [68.4, 0.0],
                [65.0, -6.0],
                [36.0, -19.0],
                [39.0, -21.0],
                [33.0, -25.0],
                [30.0, -29.0],
                [29.0, -35.0],
                [10.0, -40.0],
                [10.0, -30.0],
                [-10.0, -30.0],
                [-10.0, -40.0],
                [-29.0, -35.0],
                [-30.0, -29.0],
                [-33.0, -25.0],
                [-39.0, -21.0],
                [-36.0, -19.0],
                [-65.0, -6.0],
                [-68.4, 0.0],
            ],
            platforms: &[
                [-57.6, 27.2, -20.0],
                [20.0, 27.2, 57.6],
                [-18.8, 54.4, 18.8],
            ],
            dynamic: None,
            fod: None,
        },
    );

    map.insert(
        32,
        Stage {
            id: 32,
            name: "Final Destination",
            blastzones: [[-246.0, -140.0], [246.0, 188.0]],
            main: &[
                [-85.6, 0.0],
                [85.6, 0.0],
                [85.6, -10.0],
                [65.0, -20.0],
                [65.0, -30.0],
                [60.0, -47.0],
                [50.0, -55.0],
                [45.0, -56.0],
                [-45.0, -56.0],
                [-50.0, -55.0],
                [-60.0, -47.0],
                [-65.0, -30.0],
                [-65.0, -20.0],
                [-85.6, -10.0],
                [-85.6, 0.0],
            ],
            platforms: &[],
            dynamic: None,
            fod: None,
        },
    );

    map
});

pub fn is_supported_stage(stage_id: i32) -> bool {
    STAGES.contains_key(&stage_id)
}

pub fn get_stage(stage_id: Option<i32>) -> Result<&'static Stage, String> {
    let id = stage_id.unwrap_or(0);
    if let Some(stage) = STAGES.get(&id) {
        return Ok(stage);
    }
    let label = if id >= 0 {
        format!("stage id {id}")
    } else {
        "an unknown stage".to_string()
    };
    Err(format!(
        "Unsupported stage ({label}). Supported stages: {SUPPORTED_STAGE_NAMES}."
    ))
}

pub fn get_stage_id(stage_id: i32) -> Result<&'static Stage, String> {
    get_stage(Some(stage_id))
}

const RANDALL_CORNERS: &[(i32, [f64; 2])] = &[
    (416, [-33.184478759765625, 89.75263977050781]),
    (417, [-33.04470443725586, 90.07878112792969]),
    (418, [-32.904930114746094, 90.40492248535156]),
    (419, [-32.76515197753906, 90.73107147216797]),
    (420, [-32.49260711669922, 90.92455291748047]),
    (421, [-32.16635513305664, 91.06437683105469]),
    (422, [-31.84010314941406, 91.20419311523438]),
    (423, [-31.513851165771484, 91.3440170288086]),
    (469, [-15.1948881149292, 91.3371353149414]),
    (470, [-14.868742942810059, 91.1973648071289]),
    (471, [-14.542601585388184, 91.05758666992188]),
    (472, [-14.216456413269043, 90.91781616210938]),
    (473, [-13.967143058776855, 90.71036529541016]),
    (474, [-13.869664192199707, 90.36917877197266]),
    (475, [-13.772183418273926, 90.02799224853516]),
    (476, [-13.674698829650879, 89.68680572509766]),
    (1069, [-31.59004211425781, -103.554931640625]),
    (1070, [-31.907413482666016, -103.39625549316406]),
    (1071, [-32.22478485107422, -103.23756408691406]),
    (1072, [-32.54215621948242, -103.07887268066406]),
    (1073, [-32.7216796875, -102.77439880371094]),
    (1074, [-32.89775085449219, -102.46626281738281]),
    (1075, [-33.07382583618164, -102.15814208984375]),
    (1016, [-13.679760932922363, -101.919677734375]),
    (1017, [-13.819535255432129, -102.24581909179688]),
    (1018, [-13.959305763244629, -102.57196044921875]),
    (1019, [-14.099089622497559, -102.8981018066406]),
    (1020, [-14.320136070251465, -103.1476135253906]),
    (1021, [-14.6375150680542, -103.3063049316406]),
    (1022, [-14.954894065856934, -103.4649963378906]),
];

/// Randall's position for a raw Slippi frame number, from SlippiLab's Stage.tsx.
pub fn randall_points(raw_frame: i32) -> [[f64; 2]; 2] {
    let frame_in_lap = raw_frame.rem_euclid(1200);
    let width = 11.9;
    let (y, left_x);
    if frame_in_lap > 476 && frame_in_lap < 1016 {
        let start = 101.235443115234;
        let speed = -0.35484;
        let section = (frame_in_lap - 477) as f64;
        y = -13.64989;
        left_x = start - width + speed * section;
    } else if frame_in_lap > 1022 && frame_in_lap < 1069 {
        let start = -15.2778692245483;
        let speed = -0.354839325;
        let section = (frame_in_lap - 1023) as f64;
        y = start + speed * section;
        left_x = -103.6;
    } else if frame_in_lap > 1075 || frame_in_lap < 416 {
        let start = -101.850006103516;
        let speed = 0.35484;
        let section = (frame_in_lap + if frame_in_lap < 416 { 125 } else { -1076 }) as f64;
        y = -33.2489;
        left_x = start + speed * section;
    } else if frame_in_lap > 423 && frame_in_lap < 469 {
        let start = -31.16023254394531;
        let speed = 0.354839325;
        let section = (frame_in_lap - 424) as f64;
        y = start + speed * section;
        left_x = 91.35;
    } else {
        let corner = RANDALL_CORNERS
            .iter()
            .find(|(frame, _)| *frame == frame_in_lap)
            .map(|(_, point)| *point);
        match corner {
            Some(point) => {
                y = point[0];
                left_x = point[1];
            }
            None => return randall_points(0),
        }
    }
    [[left_x, y], [left_x + width, y]]
}
