//! gd: the game-data package's version (docs/modern/gd.md). Windows and Android get the kRO game files as one shared
//! download, `PlayRO-gamedata-g<N>.zip` (a PlayRO/ folder: data.grf, official_data.grf, DATA.INI, BGM/, System/,
//! data/ and `DATA-VERSION`), made once per change of the files (ios/scripts/build/gamedata.py; the versions are in
//! ios/scripts/build/gamedata-versions.json). Each app only takes a new app download; this module checks the data it
//! finds is at least the version it needs and names the zip when it is not.

use std::path::{Path, PathBuf};

/// The game-data version this app needs at least. Raise it only when the app needs files an older package lacks
/// (gamedata.py refuses to ship an app whose NEEDED is newer than the package it ships with).
pub const NEEDED: u32 = 1;

/// The file inside the package: its first line is the version (`g1`)
pub const FILE: &str = "DATA-VERSION";

/// The version needed: NEEDED, or NOSTALRE_DATA_NEEDED (tests: the "too old" path without an old package)
pub fn needed() -> u32 {
    std::env::var("NOSTALRE_DATA_NEEDED").ok().and_then(|v| parse(&v)).unwrap_or(NEEDED)
}

/// The download a friend needs for version `v`
pub fn zip_name(v: u32) -> String {
    format!("PlayRO-gamedata-g{v}.zip")
}

/// `g3`, `G3` or `3` (the first word of the first line)
pub fn parse(text: &str) -> Option<u32> {
    let word = text.lines().next()?.split_whitespace().next()?;
    word.trim_start_matches(['g', 'G']).parse().ok()
}

/// The version of the game files in `dir`: its DATA-VERSION. Files without one (before gd: a d58q Windows install's
/// game\, an extracted PlayRO-<build>-android-gamedata.zip) are g1: the same files g1 packs.
pub fn of(dir: &Path) -> u32 {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|t| parse(&t)).unwrap_or(1)
}

/// None when `found` is new enough, else what to tell the player
pub fn too_old(found: u32, needed: u32) -> Option<String> {
    (found < needed).then(|| {
        format!(
            "PlayRO's game files are too old for this version of the app (they are g{found}, it needs g{needed}).\n\n\
             Download {} (the game data, about 4.8 GB) and extract it in place of the old game files.",
            zip_name(needed)
        )
    })
}

/// data.grf is there (not empty)
pub fn has_game(dir: &Path) -> bool {
    std::fs::metadata(dir.join("data.grf")).is_ok_and(|m| m.len() > 0)
}

/// Where a desktop app (Windows) looks for the game files around its own folder `install`, in order:
/// - `install\game` (an all-in-one install from before gd, d58q and older: the app zip unzipped over it keeps it)
/// - `install` itself (both zips extracted into the same folder: their PlayRO\ folders merge)
/// - `install\PlayRO-data`, `install\PlayRO`, and the same beside `install`
/// - `PlayRO-gamedata-*\PlayRO` (and `PlayRO-gamedata-*`) one and two folders up: Explorer's "Extract all" puts each
///   zip in a folder named after it, so the app is ...\PlayRO-d58s-windows\PlayRO and the data
///   ...\PlayRO-gamedata-g1\PlayRO (newest name first)
pub fn beside(install: &Path) -> Vec<PathBuf> {
    let mut out = vec![install.join("game"), install.to_path_buf()];
    for name in ["PlayRO-data", "PlayRO"] {
        out.push(install.join(name));
    }
    let parent = install.parent();
    if let Some(parent) = parent {
        for name in ["PlayRO-data", "PlayRO"] {
            out.push(parent.join(name));
        }
    }
    for base in [parent, parent.and_then(Path::parent)].into_iter().flatten() {
        let Ok(entries) = std::fs::read_dir(base) else { continue };
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("playro-gamedata-"))
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        found.sort();
        for dir in found.into_iter().rev() {
            out.push(dir.join("PlayRO"));
            out.push(dir);
        }
    }
    out.dedup();
    out
}

/// The folder a player picked (the PlayRO folder itself, the folder the zip was extracted into, or an old install)
pub fn picked(dir: &Path) -> Vec<PathBuf> {
    vec![dir.to_path_buf(), dir.join("PlayRO"), dir.join("game"), dir.join("PlayRO-data")]
}

/// Of `candidates`, the folder with the game files and the newest version (the first of equals), and its version
pub fn best(candidates: &[PathBuf]) -> Option<(PathBuf, u32)> {
    let mut best: Option<(PathBuf, u32)> = None;
    for dir in candidates.iter().filter(|d| has_game(d)) {
        let v = of(dir);
        if best.as_ref().is_none_or(|(_, b)| v > *b) {
            best = Some((dir.clone(), v));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse() {
        assert_eq!(parse("g1\nPlayRO game data\n"), Some(1));
        assert_eq!(parse("G12"), Some(12));
        assert_eq!(parse("  3  extra"), Some(3));
        assert_eq!(parse(""), None);
        assert_eq!(parse("gx"), None);
        assert_eq!(zip_name(2), "PlayRO-gamedata-g2.zip");
    }

    #[test]
    fn too_old_names_the_zip() {
        assert!(too_old(1, 1).is_none());
        assert!(too_old(2, 1).is_none());
        let text = too_old(1, 2).unwrap();
        assert!(text.contains("PlayRO-gamedata-g2.zip") && text.contains("g1"), "{text}");
    }

    #[test]
    fn a_folder_without_the_file_is_g1() {
        let dir = std::env::temp_dir().join(format!("playro-dv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(of(&dir), 1);
        std::fs::write(dir.join(FILE), "g4\n").unwrap();
        assert_eq!(of(&dir), 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn game(dir: &Path, version: Option<&str>) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("data.grf"), b"Master of Magic").unwrap();
        if let Some(v) = version {
            std::fs::write(dir.join(FILE), v).unwrap();
        }
    }

    #[test]
    fn the_app_finds_its_data() {
        let root = std::env::temp_dir().join(format!("playro-dv-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Explorer's default: each zip in a folder named after it, in Downloads
        let install = root.join("PlayRO-d58s-windows").join("PlayRO");
        std::fs::create_dir_all(&install).unwrap();
        assert_eq!(best(&beside(&install)), None);
        game(&root.join("PlayRO-gamedata-g1").join("PlayRO"), Some("g1\n"));
        assert_eq!(best(&beside(&install)), Some((root.join("PlayRO-gamedata-g1").join("PlayRO"), 1)));
        // a newer package beside it wins
        game(&root.join("PlayRO-gamedata-g2").join("PlayRO"), Some("g2\n"));
        assert_eq!(best(&beside(&install)).map(|b| b.1), Some(2));
        // both zips extracted into one folder: the data is beside the exe (equal versions: the nearer one)
        game(&install, Some("g2"));
        assert_eq!(best(&beside(&install)), Some((install.clone(), 2)));
        // a d58q install: install\game without DATA-VERSION is g1
        let old = root.join("c").join("Games").join("PlayRO");
        game(&old.join("game"), None);
        assert_eq!(best(&beside(&old)), Some((old.join("game"), 1)));
        // a picked folder: the one the zip was extracted into
        assert_eq!(best(&picked(&root.join("PlayRO-gamedata-g1"))).map(|b| b.1), Some(1));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
