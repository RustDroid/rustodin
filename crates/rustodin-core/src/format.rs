//! Small formatting helpers shared by the interface, the CLI and the reports.

use std::fmt::Write as _;
use std::time::Duration;

/// `6.4 GB`, using 1024-based units like the file managers Odin users know.
#[must_use]
pub fn bytes(count: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = count as f64;
    let mut unit = 0;
    // One decimal would turn 1023.95 KB into 1024.0 KB.
    while value >= 1023.95 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{count} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// `04:07`, or `1:04:07` past the hour.
#[must_use]
pub fn clock(duration: Duration) -> String {
    let total = duration.as_secs();
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Lowercase hexadecimal.
#[must_use]
pub fn hex(data: &[u8]) -> String {
    data.iter()
        .fold(String::with_capacity(data.len() * 2), |mut out, byte| {
            // Writing to a String cannot fail.
            let _ = write!(out, "{byte:02x}");
            out
        })
}

/// Reads a fixed-size, NUL-padded ASCII field. Control characters are dropped
/// so that a hostile file cannot smuggle terminal escapes into the log.
#[must_use]
pub fn c_string(field: &[u8]) -> String {
    let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    field[..end]
        .iter()
        .map(|b| {
            if (0x20..0x7f).contains(b) {
                *b as char
            } else {
                '\u{fffd}'
            }
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(1024 * 1024 - 1), "1.0 MB");
        assert_eq!(bytes(7 * 1024 * 1024 * 1024), "7.0 GB");
        assert_eq!(bytes(u64::MAX), "16777216.0 TB");
    }

    #[test]
    fn clock_adds_hours_only_when_needed() {
        assert_eq!(clock(Duration::from_secs(247)), "04:07");
        assert_eq!(clock(Duration::from_secs(3847)), "1:04:07");
    }

    #[test]
    fn hex_and_c_strings() {
        assert_eq!(hex(&[0x00, 0xff, 0x1a]), "00ff1a");
        assert_eq!(c_string(b"BOOT\0garbage"), "BOOT");
        assert_eq!(c_string(b"\x1b[31mX\0"), "\u{fffd}[31mX");
    }
}
