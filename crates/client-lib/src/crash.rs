//! What goes wrong inside the library. A panic is kept from the engine by `calm`, so nobody would
//! hear of it: it is noted in `errors.txt` in the player's folder, handed to the engine for its log,
//! and given to the player as a report to copy.

use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Then the file begins anew, and the one before stays.
const MOST_BYTES: u64 = 64 * 1024;
/// So much of the end of the file goes into a report.
const REPORT_BYTES: usize = 6 * 1024;
/// Lines that wait for the engine.
const MOST_NEW: usize = 20;
const LONGEST: usize = 600;

static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);
static NEW: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Notes every panic from now on, in this folder. The hook that was there still runs.
pub fn keep_in(folder: &Path) {
    static HOOK: Once = Once::new();
    *FOLDER.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder.to_path_buf());
    HOOK.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            note(&told(info));
            before(info);
        }));
    });
}

fn told(info: &PanicHookInfo) -> String {
    let what = info.payload();
    let what = what.downcast_ref::<&str>().copied().or_else(|| what.downcast_ref::<String>().map(String::as_str));
    let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
    let thread = std::thread::current().name().unwrap_or("unnamed").to_owned();
    format!("{at} ({thread}): {}", what.unwrap_or("no words"))
}

/// Without the folders of this computer: they often hold the name of its owner.
fn private(text: &str, folder: Option<&Path>) -> String {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    let mut text = text.replace(['\n', '\r'], " ");
    for (path, word) in [(folder, "<player folder>"), (home.as_deref(), "<home>")] {
        let path = path.map(|p| p.display().to_string()).unwrap_or_default();
        if path.len() > 3 {
            text = text.replace(&path, word);
        }
    }
    text.chars().take(LONGEST).collect()
}

fn note(what: &str) {
    // A panic while one of these is held must not stop the game here.
    let Ok(folder) = FOLDER.try_lock() else { return };
    let line = private(what, folder.as_deref());
    if let Ok(mut new) = NEW.try_lock() {
        if new.len() < MOST_NEW {
            new.push(line.clone());
        }
    }
    let Some(folder) = folder.as_deref() else { return };
    let file = folder.join("errors.txt");
    if std::fs::metadata(&file).is_ok_and(|m| m.len() >= MOST_BYTES) {
        let _ = std::fs::rename(&file, folder.join("errors.old.txt"));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut f| writeln!(f, "{now} {} {line}", env!("CARGO_PKG_VERSION")));
}

/// The next line for the engine's log.
pub fn take() -> Option<String> {
    let mut new = NEW.lock().unwrap_or_else(PoisonError::into_inner);
    (!new.is_empty()).then(|| new.remove(0))
}

/// What a player copies and sends: the system and the end of the file.
pub fn report() -> String {
    let folder = FOLDER.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let noted = folder.and_then(|f| std::fs::read(f.join("errors.txt")).ok()).unwrap_or_default();
    let noted = String::from_utf8_lossy(&noted[noted.len().saturating_sub(REPORT_BYTES)..]).into_owned();
    let noted = if noted.is_empty() { "no errors noted\n".into() } else { noted };
    format!(
        "Factory fighter error report, {} {}, protocol {}\n{noted}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        ff_protocol::PROTOCOL
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_noted_and_reported() {
        let folder = std::env::temp_dir().join(format!("ff-crash-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        keep_in(&folder);
        let inside = format!("cannot open {}/book", folder.display());
        assert!(std::panic::catch_unwind(|| panic!("{inside}")).is_err());
        let report = report();
        assert!(report.contains("cannot open <player folder>/book"), "{report}");
        assert!(report.contains("crash.rs:"), "{report}");
        let lines: Vec<String> = std::iter::from_fn(take).collect();
        assert!(lines.iter().any(|l| l.contains("cannot open")), "{lines:?}");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
