//! The program as a person or a script uses it.

mod common;

use common::*;
use ff_api::TeamId;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;

fn call(words: &[&str]) -> Output {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    let mut call = Command::new(env!("CARGO_BIN_EXE_ff-server"));
    call.args(words);
    if !words.is_empty() && words[0] != "hash" {
        call.arg("--content").arg(content);
    }
    call.output().unwrap()
}

fn code(words: &[&str]) -> i32 {
    call(words).status.code().unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

/// All files whose name ends like this, sorted.
fn files(folder: &Path, end: &str) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path());
    let mut all: Vec<_> = all.filter(|f| f.to_str().unwrap().ends_with(end)).collect();
    all.sort();
    all
}

#[test]
fn run_then_check_hash_and_replay() {
    let folder = Folder::new("program");
    let (world, metrics) = (folder.0.join("world"), folder.0.join("metrics"));
    std::fs::create_dir(&world).unwrap();
    let (w, m) = (world.to_str().unwrap(), metrics.to_str().unwrap());
    let run = ["run", "--world", w, "--speed", "max", "--hash-every", "5", "--save-every", "1000"];
    assert_eq!(code(&run), 1, "there is no world yet");
    let done = call(&[&run[..], &["--new", "3", "--ticks", "500", "--metrics", m]].concat());
    assert!(done.status.success(), "{}", text(&done.stderr));
    let ready = text(&done.stdout).strip_prefix("ready 127.0.0.1:").unwrap().trim();
    assert_eq!(ready.split_once('#').unwrap().1.len(), 64);
    let lines = std::fs::read_to_string(&metrics).unwrap();
    assert_eq!(lines.lines().count(), 25);
    assert!(lines.starts_with("{\"step\":60,\"players\":0,"));

    let (saves, logs) = (files(&world, ".save"), files(&world, ".log"));
    assert!(saves.len() == 2 && !logs.is_empty(), "{saves:?} {logs:?}");
    let (first, last, log) = (saves[0].to_str().unwrap(), saves[1].to_str().unwrap(), logs[0].to_str().unwrap());
    let good = call(&["check", last]);
    assert!(text(&good.stdout).contains("step 1500"), "{}", text(&good.stdout));
    let replay = call(&["replay", first, log]);
    assert!(text(&replay.stdout).contains("every hash matches"), "{}", text(&replay.stderr));
    let (a, b) = (call(&["hash", first]), call(&["hash", last]));
    assert!(a.status.success() && a.stdout != b.stdout && a.stdout == call(&["hash", first]).stdout);

    // The same world goes on. It saves the same step again, and that replaces this file.
    let mut bytes = std::fs::read(last).unwrap();
    assert_eq!(code(&[&run[..], &["--ticks", "10"]].concat()), 0);
    assert_eq!(code(&[&run[..], &["--ticks", "10", "--new", "3"]].concat()), 1, "never over an old world");

    let broken = folder.0.join("broken.save");
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&broken, bytes).unwrap();
    assert_eq!(code(&["check", broken.to_str().unwrap()]), 3);
    for wrong in [&["run"][..], &["dance"], &["run", "--world"], &["run", "--world", w, "--speed", "9"], &["hash"]] {
        assert_eq!(code(wrong), 2, "{wrong:?}");
    }
    for place in ["", "here", "a.example:0", "a.example:7000, b.example:7000", "a.example:7000#x:1"] {
        assert_eq!(code(&["run", "--world", w, "--ticks", "1", "--found-at", place]), 2, "{place:?}");
    }
}

/// Neither tokens nor the server's key may get into anything that could be shown around.
#[cfg(unix)]
#[test]
fn secrets_stay_secret() {
    use std::os::unix::fs::PermissionsExt;
    let mut s = Stage::new("secrets", FAST);
    let ada = s.join("Ada", 0);
    s.conjure(ada, &["plank"]);
    s.server.take().unwrap().stop().unwrap();
    let mut seen = 0;
    for file in files(&s.folder.0, "") {
        let bytes = std::fs::read(&file).unwrap();
        let has = |word: &str| bytes.windows(word.len()).any(|w| w == word.as_bytes());
        assert!(!has("the token of"), "{file:?}");
        seen += u32::from(has("Ada") || file.ends_with("identity"));
        if file.ends_with("identity") {
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
    assert!(seen >= 2, "the test looks at the right files");
    assert_eq!(std::fs::metadata(&s.folder.0).unwrap().permissions().mode() & 0o777, 0o700);
}

/// A damaged log stops the start; the operator goes back, or sees what a choice costs.
#[test]
fn a_damaged_world_can_be_opened_by_going_back() {
    let folder = Folder::new("back");
    let world = folder.0.join("world");
    let run = ["run", "--world", world.to_str().unwrap(), "--speed", "max", "--save-every", "1000000"];
    assert_eq!(code(&[&run[..], &["--new", "3", "--ticks", "400"]].concat()), 0);
    // As if the server had been killed before its last save.
    let saves = files(&world, ".save");
    std::fs::remove_file(&saves[1]).unwrap();
    let log = &files(&world, ".log")[0];
    let mut bytes = std::fs::read(log).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(log, bytes).unwrap();

    let refused = call(&[&run[..], &["--ticks", "10"]].concat());
    assert!(!refused.status.success() && text(&refused.stderr).contains("damaged"), "{}", text(&refused.stderr));
    assert_eq!(code(&[&run[..], &["--recover-to", "yesterday"]].concat()), 2);
    let done = call(&[&run[..], &["--ticks", "10", "--recover-to", "damage"]].concat());
    let said = text(&done.stderr);
    assert!(done.status.success() && said.contains("dropped: 0000000001.log"), "{said}");
    assert!(said.contains("the world goes on from step "), "{said}");
    // Both logs are out of the way, the damaged one and the one of the last save. The save of before the damage stays, to go back further.
    assert_eq!((files(&world, ".log.dropped").len(), files(&world, ".save.dropped").len()), (2, 0));
    assert_eq!(files(&world, ".older").len(), 1);
    assert_eq!(code(&[&run[..], &["--ticks", "10"]].concat()), 0);
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for file in std::fs::read_dir(from).unwrap().map(|f| f.unwrap()) {
        let there = to.join(file.file_name());
        if file.file_type().unwrap().is_dir() {
            copy_all(&file.path(), &there);
        } else {
            std::fs::copy(file.path(), there).unwrap();
        }
    }
}

/// A server of its own that stays on: settings and invitation are files, a crash costs nothing, and a copy is made.
#[test]
fn a_kept_server_comes_back() {
    let folder = Folder::new("kept");
    let own = |name: &str| folder.0.join(name);
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    std::fs::create_dir_all(own("maps")).unwrap();
    copy_all(&data, &own("content/data"));
    let content = ff_content::Content::load(&own("content/data")).unwrap();
    std::fs::write(own("maps/world.ffmap"), ff_terrain::Map::test_map(&content).to_pack()).unwrap();
    let port = std::net::UdpSocket::bind("0.0.0.0:0").unwrap().local_addr().unwrap().port();
    std::fs::write(own("settings.txt"), format!("name = Kept\nport = {port}\nfound-at = localhost:{port}\n")).unwrap();

    // Ends with the test, also when that fails.
    struct Running(std::process::Child);
    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let start = || {
        let _ = std::fs::remove_file(own("invitation.txt"));
        let mut call = Command::new(env!("CARGO_BIN_EXE_ff-server"));
        let running = Running(call.arg("keep").arg(&folder.0).stdout(std::process::Stdio::null()).spawn().unwrap());
        for _ in 0..600 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            // Written whole or not at all.
            if let Ok(words) = std::fs::read_to_string(own("invitation.txt")) {
                let line = words.lines().map(str::trim).find(|l| l.starts_with("localhost:")).unwrap();
                return (running, line.replace("localhost", "127.0.0.1"));
            }
        }
        panic!("it never opened");
    };
    let copies = || std::fs::read_dir(own("copies")).map_or(0, Iterator::count);
    let (running, line) = start();
    assert_eq!(copies(), 0, "nothing to copy yet");
    drop(running);
    let (running, again) = start();
    assert_eq!(line, again, "friends come in with the same line");
    assert_eq!(copies(), 1);
    let map = Arc::new(ff_terrain::Map::test_map(&content));
    let content = Arc::new(content);
    let mut client =
        ff_client_core::Client::connect(content, map, &line, "Ada", TeamId(0), "a token that is long enough").unwrap();
    for _ in 0..600 {
        client.update(16_667);
        std::thread::sleep(FAST);
        if client.state() == &ff_client_core::State::Playing {
            break;
        }
    }
    assert_eq!(client.state(), &ff_client_core::State::Playing);
    // The owner sends Ada out by a file, which is taken.
    std::fs::write(own("send_out.txt"), "Nobody\nAda\n").unwrap();
    for _ in 0..600 {
        client.update(16_667);
        std::thread::sleep(FAST);
        if client.state() != &ff_client_core::State::Playing {
            break;
        }
    }
    assert!(client.end().is_some(), "{:?}", client.state());
    assert!(!own("send_out.txt").exists());
    for _ in 0..100 {
        if own("sent_out.txt").exists() {
            break;
        }
        std::thread::sleep(FAST);
    }
    let done = std::fs::read_to_string(own("sent_out.txt")).unwrap();
    assert!(done.contains("nobody called Nobody") && done.contains("Ada is sent out. Only with the code"), "{done}");
    drop(running);

    // It needs its owner, and says so with a code of its own.
    std::fs::write(own("settings.txt"), "port = many").unwrap();
    let ended = Command::new(env!("CARGO_BIN_EXE_ff-server")).arg("keep").arg(&folder.0).output().unwrap();
    assert_eq!(ended.status.code(), Some(4), "{}", text(&ended.stderr));
    assert!(std::fs::read_to_string(own("problem.txt")).unwrap().contains("port can't be many"));
    // A name that nobody knows yet, as after a power cut, is no reason to give up.
    let lobby = format!("lobby = nowhere.invalid:1#{}\n", line.split_once('#').unwrap().1);
    std::fs::write(own("settings.txt"), lobby).unwrap();
    let mut waits = Running(Command::new(env!("CARGO_BIN_EXE_ff-server")).arg("keep").arg(&folder.0).spawn().unwrap());
    let told = || std::fs::read_to_string(own("problem.txt")).unwrap_or_default().contains("starts again");
    let start = std::time::Instant::now();
    while !told() {
        assert!(start.elapsed().as_secs() < 30, "it doesn't say that it waits");
        std::thread::sleep(FAST);
    }
    assert!(waits.0.try_wait().unwrap().is_none());
}

/// A kept server of a private home: nobody founds it without an invitation, which is written by a file.
#[test]
fn a_kept_private_home_is_founded_by_invitation() {
    let folder = Folder::new("kept-private");
    let own = |name: &str| folder.0.join(name);
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    std::fs::create_dir_all(own("maps")).unwrap();
    copy_all(&data, &own("content/data"));
    let content = Arc::new(ff_content::Content::load(&own("content/data")).unwrap());
    let map = Arc::new(ff_terrain::Map::test_map(&content));
    std::fs::write(own("maps/world.ffmap"), map.to_pack()).unwrap();
    let port = std::net::UdpSocket::bind("0.0.0.0:0").unwrap().local_addr().unwrap().port();
    let settings = format!("port = {port}\nfound-at = localhost:{port}\nprivate = yes\ncopies = 0\n");
    std::fs::write(own("settings.txt"), settings).unwrap();
    let mut call = Command::new(env!("CARGO_BIN_EXE_ff-server"));
    let child = call.arg("keep").arg(&folder.0).stdout(std::process::Stdio::null()).spawn().unwrap();
    struct Running(std::process::Child);
    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let _running = Running(child);
    let wait_for = |name: &str| {
        for _ in 0..600 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if let Ok(words) = std::fs::read_to_string(own(name)) {
                return words;
            }
        }
        panic!("no {name}");
    };
    let line_in = |words: &str| {
        words.lines().map(str::trim).find(|l| l.starts_with("localhost:")).unwrap().replace("localhost", "127.0.0.1")
    };
    let open = wait_for("invitation.txt");
    assert!(open.contains("invite.txt"), "{open}");
    let come = |line: &str| {
        let (address, code) = line.split_once('/').unwrap_or((line, ""));
        let token = "a token that is long enough";
        let (content, map) = (content.clone(), map.clone());
        let mut client =
            ff_client_core::Client::connect_with_code(content, map, address, "Ada", TeamId(u16::MAX), token, code)
                .unwrap();
        for _ in 0..600 {
            client.update(16_667);
            std::thread::sleep(FAST);
            if client.state() != &ff_client_core::State::Connecting {
                break;
            }
        }
        client.state().clone()
    };
    let early = come(&line_in(&open));
    assert!(early != ff_client_core::State::Playing, "nobody is invited yet: {early:?}");
    std::fs::write(own("invite.txt"), "Ada\n").unwrap();
    let invited = wait_for("invited.txt");
    assert!(come(&line_in(&open)) != ff_client_core::State::Playing, "the address alone opens nothing");
    assert_eq!(come(&line_in(&invited)), ff_client_core::State::Playing);
}
