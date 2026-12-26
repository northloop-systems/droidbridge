//! Headless managed Activity fixture stages. No arbitrary application launcher.

use ddb_assets::{AccessMode, AssetCatalog, AssetEntry};
use std::io;

pub const PACKAGE: &str = "org.northloop.ddb.fixture";
pub const ACTIVITY: &str = "org.northloop.ddb.fixture.BootActivity";
pub const WIDTH: usize = 32;
pub const HEIGHT: usize = 24;
const MAX_OPS: usize = 32;

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn one_report_field<'a>(text: &'a str, line_prefix: &str) -> io::Result<&'a str> {
    let mut matching = text.lines().filter_map(|line| line.strip_prefix(line_prefix));
    let first = matching.next().ok_or_else(|| invalid("missing fixture manifest field"))?;
    if matching.next().is_some() {
        return Err(invalid("duplicate fixture manifest field"));
    }
    first.split_once('\'').map(|(value, _)| value)
        .ok_or_else(|| invalid("unclosed fixture manifest field"))
}

pub fn fixture_activity(badging: &str) -> io::Result<&'static str> {
    if badging.len() > 16 * 1024
        || one_report_field(badging, "package: name='")? != PACKAGE
        || one_report_field(badging, "launchable-activity: name='")? != ACTIVITY
    {
        return Err(invalid("only the authored DDB fixture Activity is supported"));
    }
    Ok(ACTIVITY)
}

fn rgb(raw: &str) -> io::Result<[u8; 3]> {
    if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("expected one opaque six-digit RGB color"));
    }
    let number = u32::from_str_radix(raw, 16).map_err(io::Error::other)?;
    Ok([(number >> 16) as u8, (number >> 8) as u8, number as u8])
}

pub fn palette(bytes: &[u8]) -> io::Result<String> {
    let entries = [AssetEntry { name: "fixture/palette.rgb", bytes }];
    let catalog = AssetCatalog::new(&entries).map_err(|_| invalid("invalid fixture catalog"))?;
    let mut asset = catalog.open("fixture/palette.rgb", AccessMode::Streaming)
        .map_err(|_| invalid("missing fixture palette"))?;
    let mut value = [0; 6];
    if asset.read(&mut value) != value.len() || asset.remaining() != 0 {
        return Err(invalid("fixture palette must contain exactly six RGB bytes"));
    }
    let text = String::from_utf8(value.to_vec()).map_err(io::Error::other)?;
    rgb(&text)?;
    Ok(text)
}

fn coord(text: &str) -> io::Result<usize> {
    text.parse().map_err(|_| invalid("fixture rectangle coordinate is not a nonnegative integer"))
}

/// Rasterize the small, opaque-only Activity drawing protocol. Protocol completeness
/// prevents rendering a partial frame from a failed launch.
pub fn render(ops: &str) -> io::Result<Vec<u8>> {
    if ops.len() > 4096 {
        return Err(invalid("fixture frame exceeds byte budget"));
    }
    let mut lines = ops.lines();
    if lines.next() != Some("DDB_FRAME 1 32 24") {
        return Err(invalid("invalid or missing fixture frame header"));
    }
    let mut pixels = [[0; 3]; WIDTH * HEIGHT];
    let mut cleared = false;
    for (index, line) in lines.by_ref().enumerate() {
        if index > MAX_OPS {
            return Err(invalid("too many frame operations"));
        }
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        match fields.as_slice() {
            ["CLEAR", color] => {
                pixels.fill(rgb(color)?);
                cleared = true;
            }
            ["RECT", l, t, r, b, color] if cleared => {
                let (l, t, r, b) = (coord(l)?, coord(t)?, coord(r)?, coord(b)?);
                if l >= r || t >= b || r > WIDTH || b > HEIGHT {
                    return Err(invalid("fixture rectangle is outside the canvas"));
                }
                let color = rgb(color)?;
                for y in t..b {
                    pixels[y * WIDTH + l..y * WIDTH + r].fill(color);
                }
            }
            ["END"] if cleared => {
                if lines.next().is_some() {
                    return Err(invalid("unexpected bytes after frame completion"));
                }
                let mut ppm = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
                ppm.extend(pixels.into_iter().flatten());
                return Ok(ppm);
            }
            _ => return Err(invalid("unsupported or out-of-order frame operation")),
        }
    }
    Err(invalid("fixture frame was not completed"))
}
