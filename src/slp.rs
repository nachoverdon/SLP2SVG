//! Slippi .slp replay reader: event stream, settings, frame updates, items,
//! stage events and UBJSON metadata.

use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub start_at: Option<String>,
    pub played_on: Option<String>,
    pub last_frame: Option<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct PlayerSetting {
    pub player_index: Option<i32>,
    pub port: Option<i32>,
    pub character_id: Option<i32>,
    pub type_id: Option<i32>,
    pub start_stocks: Option<i32>,
    pub team_shade: Option<i32>,
    pub team_id: Option<i32>,
    pub cpu_level: Option<i32>,
    pub display_name: Option<String>,
    pub nametag: Option<String>,
    pub connect_code: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub stage_id: Option<i32>,
    pub is_teams: bool,
    pub players: Vec<PlayerSetting>,
}

#[derive(Debug, Clone, Default)]
pub struct PreFrame {
    pub frame: Option<i32>,
    pub player_index: Option<i32>,
    pub is_follower: bool,
    pub action_state_id: Option<i32>,
    pub position_x: Option<f64>,
    pub position_y: Option<f64>,
    pub facing_direction: Option<f64>,
    pub joystick_x: Option<f64>,
    pub joystick_y: Option<f64>,
    pub trigger: Option<f64>,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct PostFrame {
    pub frame: Option<i32>,
    pub player_index: Option<i32>,
    pub is_follower: bool,
    pub internal_character_id: Option<i32>,
    pub action_state_id: Option<i32>,
    pub position_x: Option<f64>,
    pub position_y: Option<f64>,
    pub facing_direction: Option<f64>,
    pub percent: Option<f64>,
    pub shield_size: Option<f64>,
    pub stocks_remaining: Option<i32>,
    pub action_state_counter: Option<f64>,
    pub l_cancel_status: Option<i32>,
    pub hurtbox_collision_state: Option<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct PlayerFrame {
    pub pre: Option<PreFrame>,
    pub post: Option<PostFrame>,
}

#[derive(Debug, Clone, Default)]
pub struct ItemUpdate {
    pub frame: Option<i32>,
    pub type_id: Option<i32>,
    pub state: Option<i32>,
    pub facing_direction: Option<f64>,
    pub velocity_x: Option<f64>,
    pub velocity_y: Option<f64>,
    pub position_x: Option<f64>,
    pub position_y: Option<f64>,
    pub damage_taken: Option<i32>,
    pub expiration_timer: Option<f64>,
    pub spawn_id: Option<i64>,
    pub missile_type: Option<i32>,
    pub turnip_face: Option<i32>,
    pub charge_shot_launched: Option<i32>,
    pub charge_power: Option<i32>,
    pub owner: Option<i32>,
    pub instance_id: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct StageEvent {
    pub frame: Option<i32>,
    pub platform: Option<i32>,
    pub height: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub frame: Option<i32>,
    pub players: BTreeMap<i32, PlayerFrame>,
    pub followers: BTreeMap<i32, PlayerFrame>,
    pub items: Vec<ItemUpdate>,
    pub stage_events: Vec<StageEvent>,
}

#[derive(Debug, Clone, Default)]
pub struct GameEnd {
    pub game_end_method: Option<i32>,
    pub lras_initiator_index: Option<i32>,
    pub placements: Vec<(i32, i32)>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedReplay {
    pub metadata: Option<Metadata>,
    pub settings: Option<Settings>,
    pub frames: BTreeMap<i32, Frame>,
    pub game_end: Option<GameEnd>,
}

const MAX_SPLIT_BUFFER_BYTES: usize = 16 * 1024 * 1024;
const MAX_UBJSON_DEPTH: usize = 32;
const MAX_UBJSON_ELEMENTS: usize = 100_000;
const MAX_UBJSON_STRING_BYTES: usize = 1024 * 1024;

fn read_u8(buf: &[u8], offset: usize) -> Option<u8> {
    buf.get(offset).copied()
}

fn read_i8(buf: &[u8], offset: usize) -> Option<i8> {
    buf.get(offset).map(|b| *b as i8)
}

fn read_u16_be(buf: &[u8], offset: usize) -> Option<u16> {
    if offset.checked_add(2)? > buf.len() {
        return None;
    }
    Some(u16::from_be_bytes([buf[offset], buf[offset + 1]]))
}

fn read_i16_be(buf: &[u8], offset: usize) -> Option<i16> {
    if offset.checked_add(2)? > buf.len() {
        return None;
    }
    Some(i16::from_be_bytes([buf[offset], buf[offset + 1]]))
}

fn read_u32_be(buf: &[u8], offset: usize) -> Option<u32> {
    if offset.checked_add(4)? > buf.len() {
        return None;
    }
    Some(u32::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ]))
}

fn read_i32_be(buf: &[u8], offset: usize) -> Option<i32> {
    read_u32_be(buf, offset).map(|v| v as i32)
}

fn read_i64_be(buf: &[u8], offset: usize) -> Option<i64> {
    if offset.checked_add(8)? > buf.len() {
        return None;
    }
    Some(i64::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
        buf[offset + 4],
        buf[offset + 5],
        buf[offset + 6],
        buf[offset + 7],
    ]))
}

fn read_f32_be(buf: &[u8], offset: usize) -> Option<f64> {
    read_u32_be(buf, offset).map(|v| f32::from_bits(v) as f64)
}

fn read_f64_be(buf: &[u8], offset: usize) -> Option<f64> {
    if offset.checked_add(8)? > buf.len() {
        return None;
    }
    Some(f64::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
        buf[offset + 4],
        buf[offset + 5],
        buf[offset + 6],
        buf[offset + 7],
    ]))
}

fn c_string(bytes: &[u8], to_halfwidth: bool) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    // Slippi settings names/connect codes are stored in CP932 (Shift_JIS with
    // Windows extensions), not UTF-8.
    let (decoded, _, _) = encoding_rs::SHIFT_JIS.decode(&bytes[..end]);
    let decoded = decoded.into_owned();
    if to_halfwidth {
        to_halfwidth_str(&decoded)
    } else {
        decoded
    }
}

fn to_halfwidth_str(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            let code = ch as u32;
            if code > 0xff00 && code < 0xff5f {
                char::from_u32(0x0020 + (code - 0xff00)).unwrap_or(ch)
            } else if code == 0x3000 {
                ' '
            } else if code == 0x2019 {
                '\''
            } else if code == 0x201d {
                '"'
            } else {
                ch
            }
        })
        .collect()
}

fn parse_game_start(buf: &[u8]) -> (Settings, (u8, u8, u8)) {
    let version = (
        read_u8(buf, 0x1).unwrap_or(0),
        read_u8(buf, 0x2).unwrap_or(0),
        read_u8(buf, 0x3).unwrap_or(0),
    );
    let stage_id = read_u16_be(buf, 0x13).map(|v| v as i32);
    let is_teams = read_u8(buf, 0xd).unwrap_or(0) != 0;
    let mut players = Vec::new();
    for player_index in 0..4usize {
        let offset = player_index * 0x24;
        let character_id = read_u8(buf, 0x65 + offset).map(|v| v as i32);
        let type_id = read_u8(buf, 0x66 + offset).map(|v| v as i32);
        let start_stocks = read_u8(buf, 0x67 + offset).map(|v| v as i32);
        let team_shade = read_u8(buf, 0x6c + offset).map(|v| v as i32);
        let team_id = read_u8(buf, 0x6e + offset).map(|v| v as i32);
        let cpu_level = read_u8(buf, 0x74 + offset).map(|v| v as i32);

        let nametag_start = 0x161 + player_index * 0x10;
        let nametag = read_slice(buf, nametag_start, 0x10)
            .map(|slice| c_string(slice, true))
            .filter(|s| !s.is_empty());
        let display_start = 0x1a5 + player_index * 0x1f;
        let display_name = read_slice(buf, display_start, 0x1f)
            .map(|slice| c_string(slice, true))
            .filter(|s| !s.is_empty());
        let connect_start = 0x221 + player_index * 0x0a;
        let connect_code = read_slice(buf, connect_start, 0x0a)
            .map(|slice| c_string(slice, true))
            .filter(|s| !s.is_empty());

        players.push(PlayerSetting {
            player_index: Some(player_index as i32),
            port: Some(player_index as i32 + 1),
            character_id,
            type_id,
            start_stocks,
            team_shade,
            team_id,
            cpu_level,
            display_name,
            nametag,
            connect_code,
        });
    }
    // Slippi's parser filters out empty slots (player type 3).
    players.retain(|player| player.type_id != Some(3));
    (
        Settings {
            stage_id,
            is_teams,
            players,
        },
        version,
    )
}

fn read_slice(buf: &[u8], start: usize, length: usize) -> Option<&[u8]> {
    let end = start.checked_add(length)?;
    if end > buf.len() {
        None
    } else {
        Some(&buf[start..end])
    }
}

fn parse_pre_frame(buf: &[u8]) -> PreFrame {
    PreFrame {
        frame: read_i32_be(buf, 0x1),
        player_index: read_u8(buf, 0x5).map(|v| v as i32),
        is_follower: read_u8(buf, 0x6).unwrap_or(0) != 0,
        action_state_id: read_u16_be(buf, 0xb).map(|v| v as i32),
        position_x: read_f32_be(buf, 0xd),
        position_y: read_f32_be(buf, 0x11),
        facing_direction: read_f32_be(buf, 0x15),
        joystick_x: read_f32_be(buf, 0x19),
        joystick_y: read_f32_be(buf, 0x1d),
        trigger: read_f32_be(buf, 0x29),
        percent: read_f32_be(buf, 0x3c),
    }
}

fn parse_post_frame(buf: &[u8]) -> PostFrame {
    PostFrame {
        frame: read_i32_be(buf, 0x1),
        player_index: read_u8(buf, 0x5).map(|v| v as i32),
        is_follower: read_u8(buf, 0x6).unwrap_or(0) != 0,
        internal_character_id: read_u8(buf, 0x7).map(|v| v as i32),
        action_state_id: read_u16_be(buf, 0x8).map(|v| v as i32),
        position_x: read_f32_be(buf, 0xa),
        position_y: read_f32_be(buf, 0xe),
        facing_direction: read_f32_be(buf, 0x12),
        percent: read_f32_be(buf, 0x16),
        shield_size: read_f32_be(buf, 0x1a),
        stocks_remaining: read_u8(buf, 0x21).map(|v| v as i32),
        action_state_counter: read_f32_be(buf, 0x22),
        l_cancel_status: read_u8(buf, 0x33).map(|v| v as i32),
        hurtbox_collision_state: read_u8(buf, 0x34).map(|v| v as i32),
    }
}

fn parse_item_update(buf: &[u8]) -> ItemUpdate {
    ItemUpdate {
        frame: read_i32_be(buf, 0x1),
        type_id: read_u16_be(buf, 0x5).map(|v| v as i32),
        state: read_u8(buf, 0x7).map(|v| v as i32),
        facing_direction: read_f32_be(buf, 0x8),
        velocity_x: read_f32_be(buf, 0xc),
        velocity_y: read_f32_be(buf, 0x10),
        position_x: read_f32_be(buf, 0x14),
        position_y: read_f32_be(buf, 0x18),
        damage_taken: read_u16_be(buf, 0x1c).map(|v| v as i32),
        expiration_timer: read_f32_be(buf, 0x1e),
        spawn_id: read_u32_be(buf, 0x22).map(|v| v as i64),
        missile_type: read_u8(buf, 0x26).map(|v| v as i32),
        turnip_face: read_u8(buf, 0x27).map(|v| v as i32),
        charge_shot_launched: read_u8(buf, 0x28).map(|v| v as i32),
        charge_power: read_u8(buf, 0x29).map(|v| v as i32),
        owner: read_i8(buf, 0x2a).map(|v| v as i32),
        instance_id: read_u16_be(buf, 0x2b).map(|v| v as i64),
    }
}

fn parse_game_end(buf: &[u8]) -> GameEnd {
    let mut placements = Vec::new();
    for player_index in 0..4i32 {
        if let Some(position) = read_i8(buf, 0x3 + player_index as usize) {
            placements.push((player_index, position as i32));
        }
    }
    GameEnd {
        game_end_method: read_u8(buf, 0x1).map(|v| v as i32),
        lras_initiator_index: read_i8(buf, 0x2).map(|v| v as i32),
        placements,
    }
}

struct SlpParserState {
    settings: Option<Settings>,
    settings_complete: bool,
    version: (u8, u8, u8),
    frames: BTreeMap<i32, Frame>,
    game_end: Option<GameEnd>,
}

impl SlpParserState {
    fn new() -> Self {
        Self {
            settings: None,
            settings_complete: false,
            version: (0, 0, 0),
            frames: BTreeMap::new(),
            game_end: None,
        }
    }

    fn ensure_frame(&mut self, frame_number: i32) -> &mut Frame {
        self.frames.entry(frame_number).or_default()
    }

    fn handle_game_start(&mut self, buf: &[u8]) {
        let (settings, version) = parse_game_start(buf);
        self.version = version;
        self.settings = Some(settings);
        if version.0 > 1 || (version.0 == 1 && version.1 >= 6) {
            self.settings_complete = true;
        }
    }

    fn handle_post_metadata_fix(&mut self, post: &PostFrame) {
        if self.settings_complete {
            return;
        }
        let frame = post.frame.unwrap_or(0);
        if frame <= -123 {
            if let (Some(player_index), Some(internal_id)) =
                (post.player_index, post.internal_character_id)
            {
                if let Some(settings) = self.settings.as_mut() {
                    if let Some(player) = settings
                        .players
                        .iter_mut()
                        .find(|p| p.player_index == Some(player_index))
                    {
                        match internal_id {
                            0x7 => player.character_id = Some(0x13),
                            0x13 => player.character_id = Some(0x12),
                            _ => {}
                        }
                    }
                }
            }
        }
        if frame > -123 {
            self.settings_complete = true;
        }
    }

    fn handle_pre(&mut self, buf: &[u8]) {
        let pre = parse_pre_frame(buf);
        let Some(frame_number) = pre.frame else {
            return;
        };
        let Some(player_index) = pre.player_index else {
            return;
        };
        let frame = self.ensure_frame(frame_number);
        frame.frame = Some(frame_number);
        let target = if pre.is_follower {
            &mut frame.followers
        } else {
            &mut frame.players
        };
        target.entry(player_index).or_default().pre = Some(pre);
    }

    fn handle_post(&mut self, buf: &[u8]) {
        let post = parse_post_frame(buf);
        if !self.settings_complete {
            self.handle_post_metadata_fix(&post);
        }
        let Some(frame_number) = post.frame else {
            return;
        };
        let Some(player_index) = post.player_index else {
            return;
        };
        let is_follower = post.is_follower;
        let frame = self.ensure_frame(frame_number);
        frame.frame = Some(frame_number);
        let target = if is_follower {
            &mut frame.followers
        } else {
            &mut frame.players
        };
        target.entry(player_index).or_default().post = Some(post);
    }

    fn handle_frame_start(&mut self, buf: &[u8]) {
        if let Some(frame_number) = read_i32_be(buf, 0x1) {
            self.ensure_frame(frame_number);
        }
    }

    fn handle_bookend(&mut self, buf: &[u8]) {
        if let Some(frame_number) = read_i32_be(buf, 0x1) {
            self.ensure_frame(frame_number);
        }
    }

    fn handle_item(&mut self, buf: &[u8]) {
        let item = parse_item_update(buf);
        let Some(frame_number) = item.frame else {
            return;
        };
        let frame = self.ensure_frame(frame_number);
        frame.items.push(item);
    }

    fn handle_fod(&mut self, buf: &[u8]) {
        let Some(frame_number) = read_i32_be(buf, 0x1) else {
            return;
        };
        let event = StageEvent {
            frame: Some(frame_number),
            platform: read_i8(buf, 0x5).map(|v| v as i32),
            height: read_f32_be(buf, 0x6),
        };
        self.ensure_frame(frame_number).stage_events.push(event);
    }

    fn handle_whispy(&mut self, buf: &[u8]) {
        if let Some(frame_number) = read_i32_be(buf, 0x1) {
            self.ensure_frame(frame_number)
                .stage_events
                .push(StageEvent {
                    frame: Some(frame_number),
                    platform: None,
                    height: None,
                });
        }
    }

    fn handle_stadium(&mut self, buf: &[u8]) {
        if let Some(frame_number) = read_i32_be(buf, 0x1) {
            self.ensure_frame(frame_number)
                .stage_events
                .push(StageEvent {
                    frame: Some(frame_number),
                    platform: None,
                    height: None,
                });
        }
    }

    fn handle_game_end(&mut self, buf: &[u8]) {
        self.game_end = Some(parse_game_end(buf));
    }
}

fn parse_message_sizes(data: &[u8], raw_position: usize) -> HashMap<u8, u16> {
    let mut sizes = HashMap::new();
    if data.get(raw_position).copied() != Some(0x35) {
        return sizes;
    }
    let Some(payload_length) = data.get(raw_position + 1).copied() else {
        return sizes;
    };
    sizes.insert(0x35, payload_length as u16);
    let payload_start = raw_position + 2;
    let entries_len = payload_length.saturating_sub(1) as usize;
    if payload_start + entries_len > data.len() {
        return sizes;
    }
    let buf = &data[payload_start..payload_start + entries_len];
    let mut i = 0usize;
    while i < entries_len {
        if i + 2 >= entries_len {
            break;
        }
        let command = buf[i];
        let size = ((buf[i + 1] as u16) << 8) | buf[i + 2] as u16;
        sizes.insert(command, size);
        i += 3;
    }
    sizes
}

fn old_message_sizes() -> HashMap<u8, u16> {
    let mut sizes = HashMap::new();
    sizes.insert(0x36, 0x140);
    sizes.insert(0x37, 0x6);
    sizes.insert(0x38, 0x46);
    sizes.insert(0x39, 0x1);
    sizes
}

fn parse_event_stream(
    data: &[u8],
    raw_position: usize,
    raw_length: usize,
    message_sizes: &HashMap<u8, u16>,
    state: &mut SlpParserState,
) {
    let mut read_position = raw_position;
    let stop_at = raw_position.saturating_add(raw_length).min(data.len());
    let mut split_buffer: Vec<u8> = Vec::new();

    while read_position < stop_at {
        let command = data[read_position];
        let Some(payload_size) = message_sizes.get(&command).copied() else {
            break;
        };
        let buffer_len = payload_size as usize + 1;
        if buffer_len > stop_at - read_position {
            break;
        }
        let raw_buffer = &data[read_position..read_position + buffer_len];
        let mut command_byte = command;
        let mut buffer_owned: Option<Vec<u8>> = None;

        if command == 0x10 {
            // Split message (SPLIT_MESSAGE).
            if raw_buffer.len() < 0x205 {
                read_position += buffer_len;
                continue;
            }
            let size = u16::from_be_bytes([raw_buffer[0x201], raw_buffer[0x202]]) as usize;
            let is_last = raw_buffer[0x204] != 0;
            let internal_command = raw_buffer[0x203];
            if split_buffer.is_empty() {
                split_buffer.push(internal_command);
            }
            let end = (1 + size).min(raw_buffer.len());
            if end > 1 {
                let chunk = &raw_buffer[1..end];
                if split_buffer.len().saturating_add(chunk.len()) > MAX_SPLIT_BUFFER_BYTES {
                    split_buffer.clear();
                    break;
                }
                split_buffer.extend_from_slice(chunk);
            }
            if is_last {
                let merged = std::mem::take(&mut split_buffer);
                if let Some(first) = merged.first().copied() {
                    command_byte = first;
                }
                buffer_owned = Some(merged);
            } else {
                read_position += buffer_len;
                continue;
            }
        }

        let buffer: &[u8] = buffer_owned.as_deref().unwrap_or(raw_buffer);
        match command_byte {
            0x35 => {}
            0x36 => state.handle_game_start(buffer),
            0x37 => state.handle_pre(buffer),
            0x38 => state.handle_post(buffer),
            0x39 => state.handle_game_end(buffer),
            0x3a => state.handle_frame_start(buffer),
            0x3b => state.handle_item(buffer),
            0x3c => state.handle_bookend(buffer),
            0x3d => {} // GECKO_LIST
            0x3f => state.handle_fod(buffer),
            0x40 => state.handle_whispy(buffer),
            0x41 => state.handle_stadium(buffer),
            _ => {}
        }
        read_position += buffer_len;
    }
}

// ---------------------------------------------------------------------------
// Minimal UBJSON decoder for the metadata block (mirrors @shelacek/ubjson).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
#[allow(dead_code)]
enum Ubjson {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Array(Vec<Ubjson>),
    Object(BTreeMap<String, Ubjson>),
}

impl Ubjson {
    fn as_str(&self) -> Option<&str> {
        match self {
            Ubjson::Str(value) => Some(value),
            _ => None,
        }
    }
    fn as_i64(&self) -> Option<i64> {
        match self {
            Ubjson::Int(value) => Some(*value),
            Ubjson::Float(value) => Some(*value as i64),
            _ => None,
        }
    }
    fn get(&self, key: &str) -> Option<&Ubjson> {
        match self {
            Ubjson::Object(map) => map.get(key),
            _ => None,
        }
    }
}

struct UbjsonDecoder<'a> {
    data: &'a [u8],
    pos: usize,
    depth: usize,
    elements: usize,
}

impl<'a> UbjsonDecoder<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            depth: 0,
            elements: 0,
        }
    }

    fn charge_elements(&mut self, count: usize) -> Result<(), String> {
        let next = self
            .elements
            .checked_add(count)
            .ok_or_else(|| "UBJSON element limit exceeded".to_string())?;
        if next > MAX_UBJSON_ELEMENTS {
            return Err("UBJSON element limit exceeded".to_string());
        }
        self.elements = next;
        Ok(())
    }

    fn enter_container(&mut self) -> Result<(), String> {
        if self.depth >= MAX_UBJSON_DEPTH {
            return Err("UBJSON nesting depth exceeded".to_string());
        }
        self.depth += 1;
        Ok(())
    }

    fn leave_container(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn parse(&mut self) -> Result<Ubjson, String> {
        self.parse_value(None)
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn next_marker(&mut self) -> Result<u8, String> {
        loop {
            if self.pos >= self.data.len() {
                return Err("unexpected EOF".to_string());
            }
            let marker = self.data[self.pos];
            self.pos += 1;
            if marker == b'N' {
                continue;
            }
            return Ok(marker);
        }
    }

    fn peek_marker(&mut self) -> Result<u8, String> {
        loop {
            if self.pos >= self.data.len() {
                return Err("unexpected EOF".to_string());
            }
            let marker = self.data[self.pos];
            if marker == b'N' {
                self.pos += 1;
                continue;
            }
            return Ok(marker);
        }
    }

    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self.pos.checked_add(len).ok_or("unexpected EOF")?;
        if end > self.data.len() {
            return Err("unexpected EOF".to_string());
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn parse_value(&mut self, forced: Option<u8>) -> Result<Ubjson, String> {
        self.charge_elements(1)?;
        let marker = match forced {
            Some(b'N') | None => self.next_marker()?,
            Some(marker) => marker,
        };
        match marker {
            b'Z' => Ok(Ubjson::Null),
            b'T' => Ok(Ubjson::Bool(true)),
            b'F' => Ok(Ubjson::Bool(false)),
            b'i' => Ok(Ubjson::Int(self.read_exact(1)?[0] as i8 as i64)),
            b'U' => Ok(Ubjson::Int(self.read_exact(1)?[0] as i64)),
            b'I' => {
                let value = read_i16_be(self.data, self.pos).ok_or("unexpected EOF")?;
                self.pos += 2;
                Ok(Ubjson::Int(value as i64))
            }
            b'l' => {
                let value = read_i32_be(self.data, self.pos).ok_or("unexpected EOF")?;
                self.pos += 4;
                Ok(Ubjson::Int(value as i64))
            }
            b'L' => {
                let value = read_i64_be(self.data, self.pos).ok_or("unexpected EOF")?;
                self.pos += 8;
                Ok(Ubjson::Int(value))
            }
            b'd' => {
                let value = read_f32_be(self.data, self.pos).ok_or("unexpected EOF")?;
                self.pos += 4;
                Ok(Ubjson::Float(value))
            }
            b'D' => {
                let value = read_f64_be(self.data, self.pos).ok_or("unexpected EOF")?;
                self.pos += 8;
                Ok(Ubjson::Float(value))
            }
            b'C' => {
                let value = self.read_exact(1)?[0] as char;
                Ok(Ubjson::Str(value.to_string()))
            }
            b'S' => {
                let len = self.parse_string_length()?;
                let bytes = self.read_exact(len)?;
                Ok(Ubjson::Str(String::from_utf8_lossy(bytes).into_owned()))
            }
            b'H' => {
                let len = self.parse_string_length()?;
                let bytes = self.read_exact(len)?;
                let text = String::from_utf8_lossy(bytes);
                let value = text.parse::<f64>().unwrap_or(f64::NAN);
                Ok(Ubjson::Float(value))
            }
            b'[' => {
                self.enter_container()?;
                let result = self.parse_array();
                self.leave_container();
                result
            }
            b'{' => {
                self.enter_container()?;
                let result = self.parse_object();
                self.leave_container();
                result
            }
            _ => Err(format!("unexpected UBJSON type {}", marker as char)),
        }
    }

    fn parse_length(&mut self) -> Result<usize, String> {
        let value = self.parse_value(None)?;
        let count = match value {
            Ubjson::Int(v) if v >= 0 => {
                usize::try_from(v).map_err(|_| "invalid length/count".to_string())?
            }
            _ => return Err("invalid length/count".to_string()),
        };
        Ok(count)
    }

    fn parse_string_length(&mut self) -> Result<usize, String> {
        let len = self.parse_length()?;
        if len > MAX_UBJSON_STRING_BYTES || len > self.remaining() {
            return Err("invalid string length".to_string());
        }
        Ok(len)
    }

    fn parse_descriptor(&mut self) -> Result<(Option<u8>, Option<usize>), String> {
        let mut typed = None;
        let mut count = None;
        if self.remaining() > 0 && self.peek_marker()? == b'$' {
            self.pos += 1;
            typed = Some(self.next_marker()?);
        }
        if self.remaining() > 0 && self.peek_marker()? == b'#' {
            self.pos += 1;
            count = Some(self.parse_length()?);
        }
        Ok((typed, count))
    }

    fn parse_array(&mut self) -> Result<Ubjson, String> {
        let (typed, count) = self.parse_descriptor()?;
        let mut values = Vec::new();
        if let Some(count) = count {
            if let Some(marker) = typed {
                if marker == b'Z' {
                    self.charge_elements(count)?;
                    values.extend(std::iter::repeat(Ubjson::Null).take(count));
                } else if marker == b'T' || marker == b'F' {
                    self.charge_elements(count)?;
                    let value = marker == b'T';
                    values.extend(std::iter::repeat(Ubjson::Bool(value)).take(count));
                } else {
                    if count > MAX_UBJSON_ELEMENTS.saturating_sub(self.elements) {
                        return Err("UBJSON element limit exceeded".to_string());
                    }
                    for _ in 0..count {
                        values.push(self.parse_value(Some(marker))?);
                    }
                }
            } else {
                if count > MAX_UBJSON_ELEMENTS.saturating_sub(self.elements) {
                    return Err("UBJSON element limit exceeded".to_string());
                }
                for _ in 0..count {
                    values.push(self.parse_value(None)?);
                }
            }
        } else {
            loop {
                let peek = self.peek_marker()?;
                if peek == b']' {
                    self.pos += 1;
                    break;
                }
                values.push(self.parse_value(if typed.is_some() { typed } else { None })?);
                if self.pos >= self.data.len() {
                    break;
                }
            }
        }
        Ok(Ubjson::Array(values))
    }

    fn parse_key_string(&mut self) -> Result<String, String> {
        let len = self.parse_string_length()?;
        let bytes = self.read_exact(len)?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn parse_object(&mut self) -> Result<Ubjson, String> {
        let (typed, count) = self.parse_descriptor()?;
        let mut map = BTreeMap::new();
        if let Some(count) = count {
            if count > MAX_UBJSON_ELEMENTS.saturating_sub(self.elements) {
                return Err("UBJSON element limit exceeded".to_string());
            }
            for _ in 0..count {
                let key = self.parse_key_string()?;
                let value = self.parse_value(typed)?;
                map.insert(key, value);
            }
        } else {
            loop {
                let peek = self.peek_marker()?;
                if peek == b'}' {
                    self.pos += 1;
                    break;
                }
                let key = self.parse_key_string()?;
                let value = self.parse_value(typed)?;
                map.insert(key, value);
            }
        }
        Ok(Ubjson::Object(map))
    }
}

fn parse_metadata_value(bytes: &[u8]) -> Option<Metadata> {
    let mut decoder = UbjsonDecoder::new(bytes);
    let value = decoder.parse().ok()?;
    let mut metadata = Metadata::default();
    if let Some(start_at) = value.get("startAt").and_then(Ubjson::as_str) {
        metadata.start_at = Some(start_at.to_string());
    }
    if let Some(played_on) = value.get("playedOn").and_then(Ubjson::as_str) {
        metadata.played_on = Some(played_on.to_string());
    }
    if let Some(last_frame) = value.get("lastFrame").and_then(Ubjson::as_i64) {
        metadata.last_frame = Some(last_frame as i32);
    }
    Some(metadata)
}

/// Read the raw file layout and parse everything needed by the renderer.
pub fn parse_slp(data: &[u8]) -> ParsedReplay {
    let first = data.first().copied().unwrap_or(0);
    let raw_position: usize;
    let raw_length: usize;
    let metadata: Option<Metadata>;

    if first == 0x36 {
        raw_position = 0;
        raw_length = data.len();
        metadata = None;
    } else if first == b'{' && data.len() >= 15 {
        raw_position = 15;
        let declared = read_u32_be(data, 11).unwrap_or(0) as usize;
        raw_length = if declared > 0 {
            declared
        } else {
            data.len().saturating_sub(raw_position)
        };
        let metadata_position = raw_position
            .checked_add(raw_length)
            .and_then(|end| end.checked_add(10));
        if let Some(metadata_position) = metadata_position {
            if metadata_position < data.len() && data.len() > metadata_position + 1 {
                let metadata_length = data.len() - metadata_position - 1;
                metadata = parse_metadata_value(
                    &data[metadata_position..metadata_position + metadata_length],
                );
            } else {
                metadata = None;
            }
        } else {
            metadata = None;
        }
    } else {
        raw_position = 0;
        raw_length = data.len();
        metadata = None;
    }

    let message_sizes = if raw_position == 0 {
        old_message_sizes()
    } else {
        parse_message_sizes(data, raw_position)
    };

    let mut state = SlpParserState::new();
    parse_event_stream(data, raw_position, raw_length, &message_sizes, &mut state);

    ParsedReplay {
        metadata,
        settings: state.settings,
        frames: state.frames,
        game_end: state.game_end,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_cp932_connect_codes_and_fullwidth_names() {
        assert_eq!(c_string(b"BAZ\x81\x94701\0", true), "BAZ#701");
        assert_eq!(c_string(b"\x82\x60bazoo\0", true), "Abazoo");
    }

    #[test]
    fn rejects_ubjson_forged_typed_array_count() {
        // [$Z#L<i64::MAX>
        let mut payload = vec![b'[', b'$', b'Z', b'#', b'L'];
        payload.extend_from_slice(&i64::MAX.to_be_bytes());
        let mut decoder = UbjsonDecoder::new(&payload);
        assert!(decoder.parse().is_err());
    }

    #[test]
    fn rejects_ubjson_excessive_nesting_depth() {
        let mut payload = vec![b'['; MAX_UBJSON_DEPTH + 4];
        payload.extend(std::iter::repeat(b']').take(MAX_UBJSON_DEPTH + 4));
        let mut decoder = UbjsonDecoder::new(&payload);
        assert!(decoder.parse().is_err());
    }

    #[test]
    fn handles_forced_noop_ubjson_markers_without_recursing() {
        let payload = vec![b'N', b'N', b'T'];
        let mut decoder = UbjsonDecoder::new(&payload);
        let parsed = decoder.parse_value(Some(b'N')).unwrap();
        assert!(matches!(parsed, Ubjson::Bool(true)));
    }

    #[test]
    fn stops_on_unbounded_split_message_buffer() {
        let mut sizes = HashMap::new();
        sizes.insert(0x10, 0x204);
        // Many non-final split chunks carrying 0x200 bytes each.
        let chunk_count = (MAX_SPLIT_BUFFER_BYTES / 0x200) + 4;
        let mut data = Vec::with_capacity(chunk_count * 0x205);
        for _ in 0..chunk_count {
            data.push(0x10);
            data.extend_from_slice(&[0u8; 0x200]);
            data.extend_from_slice(&0x200u16.to_be_bytes());
            data.push(0x36); // internal command
            data.push(0x00); // is_last = false
        }
        let mut state = SlpParserState::new();
        parse_event_stream(&data, 0, data.len(), &sizes, &mut state);
        assert!(state.settings.is_none());
    }
}
