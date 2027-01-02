//! The files in `tests/saves`: `N.save`, the content that it was made with, packed, in
//! `N.content`, and in `N.txt` what a reader finds in it.

use ff_base::{Section, StateHash, Wire};
use ff_content::Content;
use ff_save::Head;
use ff_server::Game;
use ff_terrain::Map;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const FOLDER: &str = "../../tests/saves";
pub const TODAY: &str = "../../content/data";
/// For the packed content, which borrows the save format. No world has this section.
const FILES: u32 = 3000;
/// The section in which a round names its map.
const DESTINATION: u32 = 31;

/// How people call the sections of the real world.
pub const SECTIONS: [(u32, &str); 61] = [
    (1, "core"),
    (2, "names"),
    (3, "players"),
    (4, "progress"),
    (5, "building"),
    (6, "site"),
    (7, "animals"),
    (8, "carts"),
    (9, "raids"),
    (10, "fights"),
    (11, "parcels"),
    (12, "trips"),
    (14, "round"),
    (15, "gear"),
    (16, "guilds"),
    (17, "finds"),
    (18, "marks"),
    (19, "arrows"),
    (20, "market"),
    (21, "orders"),
    (24, "blueprints"),
    (26, "looks"),
    (27, "caches"),
    (28, "pieces"),
    (29, "wild"),
    (30, "guests"),
    (31, "destination"),
    (32, "calls"),
    (35, "alarm"),
    (40, "wharf"),
    (41, "villages"),
    (42, "reports"),
    (43, "chests"),
    (44, "skills"),
    (45, "homecomings"),
    (46, "commissions"),
    (47, "waking"),
    (48, "woods"),
    (50, "wagons"),
    (55, "deeds"),
    (59, "wounds"),
    (60, "hidden"),
    (62, "noises"),
    (64, "kits"),
    (66, "brews"),
    (69, "signs"),
    (70, "spiders"),
    (71, "seasons"),
    (76, "needs"),
    (77, "callings"),
    (78, "ground"),
    (79, "grown"),
    (80, "aims"),
    (82, "private"),
    (86, "traces"),
    (87, "tracks"),
    (89, "invitations"),
    (90, "land"),
    (92, "keeps"),
    (94, "portions"),
    (100, "people"),
];

pub fn name(id: u32) -> &'static str {
    SECTIONS.iter().find(|(i, _)| *i == id).map_or("unknown", |(_, name)| name)
}

type Files = BTreeMap<String, Vec<u8>>;

/// The content of the repository, as files.
pub fn files_of_today() -> Files {
    let folder = Path::new(TODAY);
    let mut files = Files::from([("format.json".into(), std::fs::read(folder.join("format.json")).unwrap())]);
    for kind in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()) {
        for file in std::fs::read_dir(&kind).unwrap().map(|e| e.unwrap().path()) {
            if file.extension().is_some_and(|e| e == "json") {
                let name = |p: &Path| p.file_name().unwrap().to_str().unwrap().to_string();
                files.insert(format!("{}/{}", name(&kind), name(&file)), std::fs::read(&file).unwrap());
            }
        }
    }
    files
}

/// The files of today, but any team may raid at once.
pub fn with_open_raids(mut files: Files) -> Files {
    let balance = files.get_mut("balance/raids.json").expect("the raid numbers");
    let mut text = String::from_utf8(balance.clone()).unwrap();
    for (was, is) in [
        (r#""raid_first_stage", "value": 3"#, r#""raid_first_stage", "value": 1"#),
        (
            r#""raid_first_played_hours", "value": 30, "unit": "hours", "min": 7"#,
            r#""raid_first_played_hours", "value": 0, "unit": "hours", "min": 0"#,
        ),
    ] {
        assert!(text.contains(was), "{was}");
        text = text.replace(was, is);
    }
    *balance = text.into_bytes();
    files
}

pub fn today() -> Content {
    Content::from_files(&files_of_today()).unwrap()
}

pub fn pack(files: &Files) -> Vec<u8> {
    let texts: BTreeMap<String, String> =
        files.iter().map(|(name, bytes)| (name.clone(), String::from_utf8(bytes.clone()).unwrap())).collect();
    let sections = [Section { id: FILES, instance: 0, version: 1, bytes: texts.to_bytes() }];
    ff_save::encode(&Head::new(0, 0, [0; 32], &sections), &sections)
}

/// One save that was kept.
pub struct Kept {
    pub number: u32,
    pub bytes: Vec<u8>,
    pub text: String,
    pub content: Vec<u8>,
}

pub fn path(number: u32, end: &str) -> PathBuf {
    Path::new(FOLDER).join(format!("{number}.{end}"))
}

/// All of them, the oldest first.
pub fn all() -> Vec<Kept> {
    let files = std::fs::read_dir(FOLDER).unwrap().map(|e| e.unwrap().path());
    let saves = files.filter(|p| p.extension().is_some_and(|e| e == "save"));
    let mut numbers: Vec<u32> = saves.map(|p| p.file_stem().unwrap().to_str().unwrap().parse().unwrap()).collect();
    numbers.sort_unstable();
    let read = |number, end| std::fs::read(path(number, end)).unwrap_or_else(|e| panic!("{number}.{end}: {e}"));
    let one = |number| Kept {
        number,
        bytes: read(number, "save"),
        text: String::from_utf8(read(number, "txt")).unwrap(),
        content: read(number, "content"),
    };
    numbers.into_iter().map(one).collect()
}

impl Kept {
    pub fn decode(&self) -> (Head, Vec<Section>) {
        ff_save::decode(&self.bytes).unwrap_or_else(|e| panic!("{}.save: {e}", self.number))
    }

    /// The versions that stand in the file, by section. `decode` gives today's.
    pub fn versions(&self) -> BTreeMap<u32, u16> {
        let u32_at = |at: usize| u32::from_le_bytes(self.bytes[at..at + 4].try_into().unwrap());
        let entries = (0..u32_at(72) as usize).map(|n| 88 + 40 * n);
        entries.map(|at| (u32_at(at), u32_at(at + 8) as u16)).collect()
    }

    /// The content of the day on which it was made. Never edited, so it can be told whether
    /// a difference comes from the layout or from the content.
    pub fn content(&self) -> Result<Content, String> {
        let (_, sections) = ff_save::decode(&self.content).map_err(|e| e.to_string())?;
        let texts = BTreeMap::<String, String>::from_bytes(&sections[0].bytes).map_err(|e| e.to_string())?;
        Content::from_files(&texts.into_iter().map(|(name, text)| (name, text.into_bytes())).collect())
    }
}

/// A round names the map it is on: the scripts play on the test land with an old machine, or with a road.
pub fn map(content: &Content, sections: &[Section]) -> Map {
    let named = |map: &Map| sections.iter().any(|s| s.id == DESTINATION && s.bytes == StateHash::of(&map.to_pack()).0);
    let known = [crate::play::land(content), crate::play::road(content)].into_iter().find(named);
    known.unwrap_or_else(|| Map::test_map(content))
}

pub fn load(content: &Arc<Content>, sections: Vec<Section>) -> Result<Game, String> {
    let map = map(content, &sections);
    Game::from_sections(content.clone(), Arc::new(map), sections)
}
