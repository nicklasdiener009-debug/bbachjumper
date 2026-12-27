//! What players report about others: `reports.txt` in the world's folder, for whoever runs it.

use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// No more is kept, so that nobody can fill the disk.
const MOST_BYTES: u64 = 64 * 1024;

/// `said`: the last lines of chat of the reported player.
pub fn add<'a>(folder: &Path, by: &str, of: &str, said: impl Iterator<Item = &'a str>) -> std::io::Result<()> {
    let file = folder.join("reports.txt");
    if std::fs::metadata(&file).is_ok_and(|m| m.len() >= MOST_BYTES) {
        return Err(std::io::Error::other("reports.txt is full"));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut text = format!("{}  {by} reports {of}\n", when(now));
    for line in said {
        text += &format!("    {of} said: {line}\n");
    }
    std::fs::OpenOptions::new().create(true).append(true).open(file)?.write_all(text.as_bytes())
}

/// Seconds since 1970 as a date and time of day, UTC.
fn when(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Years that begin on the first of March, so that the leap day is the last one.
    let day = days + 719_468;
    let (era, of_era) = (day / 146_097, day % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = era * 400 + year + u64::from(month <= 2);
    format!("{year}-{month:02}-{date:02} {:02}:{:02} UTC", rest / 3600, rest / 60 % 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates_are_right() {
        assert_eq!(super::when(0), "1970-01-01 00:00 UTC");
        assert_eq!(super::when(1_709_210_096), "2024-02-29 12:34 UTC");
        assert_eq!(super::when(1_798_329_600), "2026-12-27 00:00 UTC");
    }
}
