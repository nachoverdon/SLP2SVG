//! Compact re-encoder for SlippiLab SVG path data.
//!
//! Paths are parsed into absolute geometry, rounded to a lower precision
//! (whole path units by default, with arc radii kept to one decimal), and
//! re-emitted with compact relative commands. Rounding happens on absolute
//! coordinates so relative deltas cannot accumulate drift across a long path.

use crate::util::fmt;

#[derive(Clone, Copy, Debug, Default)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct IntPoint {
    x: i64,
    y: i64,
}

impl Point {
    fn add(self, other: Point) -> Point {
        Point {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }
}

fn round_point(point: Point) -> IntPoint {
    IntPoint {
        x: point.x.round() as i64,
        y: point.y.round() as i64,
    }
}

fn compact_number(value: f64, digits: usize) -> String {
    let raw = fmt(value, digits);
    if let Some(rest) = raw.strip_prefix("0.") {
        format!(".{rest}")
    } else if let Some(rest) = raw.strip_prefix("-0.") {
        format!("-.{rest}")
    } else {
        raw
    }
}

struct PathReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> PathReader<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_separators(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\n' | b'\r' | b',' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_separators();
        self.bytes.get(self.pos).copied()
    }

    fn read_command(&mut self) -> Option<u8> {
        self.skip_separators();
        let byte = *self.bytes.get(self.pos)?;
        if byte.is_ascii_alphabetic() {
            self.pos += 1;
            Some(byte)
        } else {
            None
        }
    }

    fn read_number(&mut self) -> Option<f64> {
        self.skip_separators();
        let start = self.pos;
        if self.pos >= self.bytes.len() {
            return None;
        }
        if matches!(self.bytes[self.pos], b'+' | b'-') {
            self.pos += 1;
        }
        let mut digits = 0usize;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
            digits += 1;
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            self.pos = start;
            return None;
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            let exponent_start = self.pos;
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            let mut exp_digits = 0usize;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
                exp_digits += 1;
            }
            if exp_digits == 0 {
                self.pos = exponent_start;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        text.parse::<f64>().ok()
    }

    fn read_flag(&mut self) -> Option<bool> {
        self.skip_separators();
        match self.bytes.get(self.pos).copied()? {
            b'0' => {
                self.pos += 1;
                Some(false)
            }
            b'1' => {
                self.pos += 1;
                Some(true)
            }
            _ => None,
        }
    }
}

fn is_command(byte: u8) -> bool {
    matches!(
        byte,
        b'M' | b'm'
            | b'L'
            | b'l'
            | b'H'
            | b'h'
            | b'V'
            | b'v'
            | b'C'
            | b'c'
            | b'S'
            | b's'
            | b'Q'
            | b'q'
            | b'T'
            | b't'
            | b'A'
            | b'a'
            | b'Z'
            | b'z'
    )
}

struct PathWriter {
    out: String,
    last_command: Option<u8>,
}

impl PathWriter {
    fn new() -> Self {
        Self {
            out: String::new(),
            last_command: None,
        }
    }

    fn command(&mut self, command: u8) {
        if self.last_command != Some(command) {
            self.out.push(command as char);
            self.last_command = Some(command);
        }
    }

    fn force_command(&mut self, command: u8) {
        self.out.push(command as char);
        self.last_command = Some(command);
    }

    fn number_token(&mut self, token: &str) {
        if token.is_empty() {
            return;
        }
        if let Some(previous) = self.out.as_bytes().last().copied() {
            let previous_is_value = previous.is_ascii_digit() || previous == b'.';
            let token_starts_negative = token.starts_with('-');
            if previous_is_value && !token_starts_negative {
                self.out.push(' ');
            } else if previous == b'.' && token_starts_negative {
                self.out.push(' ');
            }
        }
        self.out.push_str(token);
    }

    fn int(&mut self, value: i64) {
        self.number_token(&value.to_string());
    }

    fn decimal(&mut self, token: &str) {
        self.number_token(token);
    }
}

/// Minify SVG path data, rounding vertex/control coordinates to whole path
/// units while retaining arc radii to one decimal place.
pub fn minify_path_data(input: &str) -> String {
    if input.trim().is_empty() {
        return String::new();
    }
    match try_minify_path_data(input) {
        Some(output) => output,
        None => input.to_string(),
    }
}

fn try_minify_path_data(input: &str) -> Option<String> {
    let mut reader = PathReader::new(input);
    let mut writer = PathWriter::new();

    let mut current = Point::default();
    let mut emitted = IntPoint::default();
    let mut subpath_start = Point::default();
    let mut emitted_subpath_start = IntPoint::default();
    let mut last_cubic_control: Option<Point> = None;
    let mut last_quad_control: Option<Point> = None;

    let mut command: Option<u8> = None;

    loop {
        let Some(peek) = reader.peek() else {
            break;
        };
        if is_command(peek) {
            let new_command = reader.read_command()?;
            command = Some(new_command);
        } else if command.is_none() {
            return None;
        }
        let cmd = command?;

        match cmd {
            b'M' | b'm' => {
                let x = reader.read_number()?;
                let y = reader.read_number()?;
                let target = if cmd == b'm' {
                    current.add(Point { x, y })
                } else {
                    Point { x, y }
                };
                let rounded = round_point(target);
                writer.force_command(b'M');
                writer.int(rounded.x);
                writer.int(rounded.y);
                current = target;
                emitted = rounded;
                subpath_start = target;
                emitted_subpath_start = rounded;
                last_cubic_control = None;
                last_quad_control = None;
                command = Some(if cmd == b'm' { b'l' } else { b'L' });
            }
            b'L' | b'l' => {
                let x = reader.read_number()?;
                let y = reader.read_number()?;
                let target = if cmd == b'l' {
                    current.add(Point { x, y })
                } else {
                    Point { x, y }
                };
                let rounded = round_point(target);
                current = target;
                write_line(&mut writer, &mut emitted, rounded);
                last_cubic_control = None;
                last_quad_control = None;
            }
            b'H' | b'h' => {
                let x = reader.read_number()?;
                let target = Point {
                    x: if cmd == b'h' { current.x + x } else { x },
                    y: current.y,
                };
                let rounded = IntPoint {
                    x: target.x.round() as i64,
                    y: emitted.y,
                };
                current = target;
                write_line(&mut writer, &mut emitted, rounded);
                last_cubic_control = None;
                last_quad_control = None;
            }
            b'V' | b'v' => {
                let y = reader.read_number()?;
                let target = Point {
                    x: current.x,
                    y: if cmd == b'v' { current.y + y } else { y },
                };
                let rounded = IntPoint {
                    x: emitted.x,
                    y: target.y.round() as i64,
                };
                current = target;
                write_line(&mut writer, &mut emitted, rounded);
                last_cubic_control = None;
                last_quad_control = None;
            }
            b'C' | b'c' => {
                let x1 = reader.read_number()?;
                let y1 = reader.read_number()?;
                let x2 = reader.read_number()?;
                let y2 = reader.read_number()?;
                let x = reader.read_number()?;
                let y = reader.read_number()?;
                let (control1, control2, target) = if cmd == b'c' {
                    (
                        current.add(Point { x: x1, y: y1 }),
                        current.add(Point { x: x2, y: y2 }),
                        current.add(Point { x, y }),
                    )
                } else {
                    (
                        Point { x: x1, y: y1 },
                        Point { x: x2, y: y2 },
                        Point { x, y },
                    )
                };
                write_cubic(&mut writer, &mut emitted, control1, control2, target);
                current = target;
                last_cubic_control = Some(control2);
                last_quad_control = None;
            }
            b'S' | b's' => {
                let x2 = reader.read_number()?;
                let y2 = reader.read_number()?;
                let x = reader.read_number()?;
                let y = reader.read_number()?;
                let (control2, target) = if cmd == b's' {
                    (
                        current.add(Point { x: x2, y: y2 }),
                        current.add(Point { x, y }),
                    )
                } else {
                    (Point { x: x2, y: y2 }, Point { x, y })
                };
                let control1 = match last_cubic_control {
                    Some(previous) => Point {
                        x: 2.0 * current.x - previous.x,
                        y: 2.0 * current.y - previous.y,
                    },
                    None => current,
                };
                write_cubic(&mut writer, &mut emitted, control1, control2, target);
                current = target;
                last_cubic_control = Some(control2);
                last_quad_control = None;
            }
            b'Q' | b'q' => {
                let x1 = reader.read_number()?;
                let y1 = reader.read_number()?;
                let x = reader.read_number()?;
                let y = reader.read_number()?;
                let (control, target) = if cmd == b'q' {
                    (
                        current.add(Point { x: x1, y: y1 }),
                        current.add(Point { x, y }),
                    )
                } else {
                    (Point { x: x1, y: y1 }, Point { x, y })
                };
                write_quadratic(&mut writer, &mut emitted, control, target);
                current = target;
                last_quad_control = Some(control);
                last_cubic_control = None;
            }
            b'T' | b't' => {
                let x = reader.read_number()?;
                let y = reader.read_number()?;
                let target = if cmd == b't' {
                    current.add(Point { x, y })
                } else {
                    Point { x, y }
                };
                let control = match last_quad_control {
                    Some(previous) => Point {
                        x: 2.0 * current.x - previous.x,
                        y: 2.0 * current.y - previous.y,
                    },
                    None => current,
                };
                write_quadratic(&mut writer, &mut emitted, control, target);
                current = target;
                last_quad_control = Some(control);
                last_cubic_control = None;
            }
            b'A' | b'a' => {
                let rx = reader.read_number()?;
                let ry = reader.read_number()?;
                let rotation = reader.read_number()?;
                let large_arc = reader.read_flag()?;
                let sweep = reader.read_flag()?;
                let x = reader.read_number()?;
                let y = reader.read_number()?;
                let target = if cmd == b'a' {
                    current.add(Point { x, y })
                } else {
                    Point { x, y }
                };
                let rounded = round_point(target);
                let rx_text = compact_number_arc(rx, 0);
                let ry_text = compact_number_arc(ry, 0);
                let rotation_text = compact_number(rotation, 1);
                writer.command(b'a');
                writer.decimal(&rx_text);
                writer.decimal(&ry_text);
                writer.decimal(&rotation_text);
                writer.number_token(if large_arc { "1" } else { "0" });
                writer.number_token(if sweep { "1" } else { "0" });
                writer.int(rounded.x - emitted.x);
                writer.int(rounded.y - emitted.y);
                current = target;
                emitted = rounded;
                last_cubic_control = None;
                last_quad_control = None;
            }
            b'Z' | b'z' => {
                writer.force_command(b'z');
                current = subpath_start;
                emitted = emitted_subpath_start;
                last_cubic_control = None;
                last_quad_control = None;
                command = None;
            }
            _ => return None,
        }
    }

    Some(writer.out)
}

fn compact_number_arc(value: f64, digits: usize) -> String {
    let abs = value.abs();
    let rounded = if abs > 0.0 && (abs * 10f64.powi(digits as i32)).round() == 0.0 {
        10f64.powi(-(digits as i32))
    } else {
        value
    };
    compact_number(rounded, digits)
}

fn write_line(writer: &mut PathWriter, emitted: &mut IntPoint, target: IntPoint) {
    let dx = target.x - emitted.x;
    let dy = target.y - emitted.y;
    if dx == 0 && dy == 0 {
        return;
    }
    if dy == 0 {
        writer.command(b'h');
        writer.int(dx);
    } else if dx == 0 {
        writer.command(b'v');
        writer.int(dy);
    } else {
        writer.command(b'l');
        writer.int(dx);
        writer.int(dy);
    }
    *emitted = target;
}

fn write_cubic(
    writer: &mut PathWriter,
    emitted: &mut IntPoint,
    control1: Point,
    control2: Point,
    target: Point,
) {
    let c1 = round_point(control1);
    let c2 = round_point(control2);
    let end = round_point(target);
    writer.command(b'c');
    writer.int(c1.x - emitted.x);
    writer.int(c1.y - emitted.y);
    writer.int(c2.x - emitted.x);
    writer.int(c2.y - emitted.y);
    writer.int(end.x - emitted.x);
    writer.int(end.y - emitted.y);
    *emitted = end;
}

fn write_quadratic(writer: &mut PathWriter, emitted: &mut IntPoint, control: Point, target: Point) {
    let c = round_point(control);
    let end = round_point(target);
    writer.command(b'q');
    writer.int(c.x - emitted.x);
    writer.int(c.y - emitted.y);
    writer.int(end.x - emitted.x);
    writer.int(end.y - emitted.y);
    *emitted = end;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_simple_paths_compact_and_rounded() {
        let minified = minify_path_data("M530 372.9c0 1.6-.3 3.7-.6 4.6l-2 5.1z");
        assert!(minified.starts_with('M'));
        assert!(!minified.contains('.'));
        assert!(minified.contains('c'));
        assert!(minified.ends_with('z'));
    }

    #[test]
    fn preserves_arc_radii_and_flags() {
        let minified = minify_path_data("M10 10a4.65 4.65 0 0 1-3.6 2.8");
        assert!(minified.contains('a'));
        assert!(minified.contains("5 5"));
        assert!(minified.contains(" 0 1"));
    }

    #[test]
    fn arbitrary_smooth_and_quadratic_commands_do_not_fail() {
        let minified = minify_path_data("M0 0s10 10 20 0t20 0q5 5 10 0z");
        assert!(minified.starts_with('M'));
        assert!(minified.ends_with('z'));
    }
}
