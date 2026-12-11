//! gd on Linux: where the AppImage finds the kRO game files (docs/modern/ai.md, gd.md). They are the shared download
//! `PlayRO-gamedata-g<N>.zip` (one PlayRO/ folder), so an app update is only the new AppImage. Looked for, the newest
//! version winning (the first of equals):
//! - `NOSTALRE_GAME` (alone: nothing else is looked at)
//! - the folder remembered in `<support>/game-path.txt` (`PlayRO.AppImage --game-dir <folder>` writes it)
//! - around the AppImage's own folder (data_version.rs `beside`): its `PlayRO/` (the zip extracted next to it), the
//!   folder itself, `PlayRO-data/`, the same one folder up, `PlayRO-gamedata-*/PlayRO` one or two folders up
//! - `~/PlayRO`, `~/Games/PlayRO`, and the Deck build's own `~/nostalre/game` (deck/README.md: the native Deck host's install
//!   from before the AppImage, no DATA-VERSION, so g1)
//!
//! None, or too old: no native message box on Linux (and none in the Deck's Game Mode), so the game's own window says
//! it (nostalre_client::set_game_files_notice: the "Game files needed" sheet, with Quit) and names the zip and the
//! folder to extract it into.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Dirs;
use crate::data_version;

const REMEMBERED: &str = "game-path.txt";

fn remembered(support: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(support.join(REMEMBERED)).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| PathBuf::from(line))
}

/// `--game-dir <folder>`: the folder (or the PlayRO folder in it) remembered for the next launches; false when it
/// holds no game files
pub fn remember(support: &Path, dir: &Path) -> bool {
    let dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    match data_version::best(&data_version::picked(&dir)) {
        Some((game, v)) => {
            let _ = fs::create_dir_all(support);
            match fs::write(support.join(REMEMBERED), format!("{}\n", game.display())) {
                Ok(()) => {
                    println!("PlayRO: game files g{v} in {} remembered", game.display());
                    true
                }
                Err(e) => {
                    eprintln!("PlayRO: could not write {}: {e}", support.join(REMEMBERED).display());
                    false
                }
            }
        }
        None => {
            eprintln!("PlayRO: {} has no game files (data.grf)", dir.display());
            false
        }
    }
}

/// The folder the player sees the AppImage in (where the game-data zip goes): $APPIMAGE's folder, else (an extracted
/// AppImage, a plain install) the folder that holds the program's usr/
pub fn app_folder(install_root: &Path) -> PathBuf {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| install_root.parent().map(Path::to_path_buf).unwrap_or_else(|| install_root.to_path_buf()))
}

/// Every place the game files may be, in order
pub fn candidates(support: &Path, app_folder: &Path, home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = remembered(support) {
        out.extend(data_version::picked(&dir));
    }
    out.extend(data_version::beside(app_folder));
    for extra in [home.join("PlayRO"), home.join("Games/PlayRO"), home.join("nostalre/game"), support.join("game")] {
        if !out.contains(&extra) {
            out.push(extra);
        }
    }
    out
}

/// A path as the player reads it: ~/... under the home folder
pub fn shown(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// What the window says when the game files are missing or too old: (title, paragraphs; the last one in bold)
pub fn notice(found: Option<(&Path, u32)>, needed: u32, app_folder: &Path, home: &Path) -> (String, Vec<String>) {
    let zip = data_version::zip_name(needed);
    let place = shown(app_folder, home);
    match found {
        Some((dir, v)) => {
            let mut paragraphs: Vec<String> = data_version::too_old(v, needed)
                .unwrap_or_default()
                .split("\n\n")
                .map(str::to_string)
                .collect();
            paragraphs.push(format!(
                "Extract it in {} (it replaces the PlayRO folder there: {}), then start PlayRO again.",
                shown(dir.parent().unwrap_or(dir), home),
                shown(dir, home)
            ));
            ("Game files too old".to_string(), paragraphs)
        }
        None => (
            "Game files needed".to_string(),
            vec![
                format!(
                    "PlayRO needs its game files: {zip} (about 4.8 GB), the second download beside the AppImage. You \
                     download it once; app updates do not need it again."
                ),
                format!(
                    "Extract it in {place}, the folder the AppImage is in (it makes {place}/PlayRO), then start PlayRO \
                     again."
                ),
            ],
        ),
    }
}

/// Sets `dirs.game` to the game files: true when they are there and new enough. False: the window shows the notice
/// (main.rs leaves grf_paths empty and starts no servers); the server test only logs it.
pub fn resolve(dirs: &mut Dirs, home: &Path) -> bool {
    let needed = data_version::needed();
    if let Some(game) = std::env::var_os("NOSTALRE_GAME") {
        dirs.game = PathBuf::from(game);
        let v = data_version::of(&dirs.game);
        tracing::info!("game files: {} (NOSTALRE_GAME; data g{v}, needs g{needed})", dirs.game.display());
        return data_version::has_game(&dirs.game);
    }
    let folder = app_folder(&dirs.install_root);
    let found = data_version::best(&candidates(&dirs.support, &folder, home));
    match &found {
        Some((dir, v)) if *v >= needed => {
            tracing::info!("game files: {} (data g{v}, needs g{needed}: ok)", dir.display());
            dirs.game = dir.clone();
            return true;
        }
        Some((dir, v)) => {
            tracing::error!(
                "game files: {} is data g{v}, too old (needs g{needed}: {})",
                dir.display(),
                data_version::zip_name(needed)
            );
            dirs.game = dir.clone();
        }
        None => tracing::error!(
            "game files: none found around {} or in ~/PlayRO, ~/Games/PlayRO, ~/nostalre/game (needs {})",
            folder.display(),
            data_version::zip_name(needed)
        ),
    }
    let (title, paragraphs) = notice(found.as_ref().map(|(d, v)| (d.as_path(), *v)), needed, &folder, home);
    tracing::error!("{title}: {}", paragraphs.join(" / "));
    nostalre_client::set_game_files_notice(&title, paragraphs);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(dir: &Path, version: Option<&str>) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("data.grf"), b"Master of Magic").unwrap();
        if let Some(v) = version {
            fs::write(dir.join(data_version::FILE), v).unwrap();
        }
    }

    #[test]
    fn found_beside_the_appimage_in_home_and_in_the_old_deck_install() {
        let root = std::env::temp_dir().join(format!("playro-linux-gf-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let home = root.join("home");
        let support = home.join(".local/share/nostalRE");
        let games = home.join("Games");
        fs::create_dir_all(&games).unwrap();
        // nothing anywhere
        assert!(data_version::best(&candidates(&support, &games, &home)).is_none());
        // the Deck build's own game folder (no DATA-VERSION: g1)
        game(&home.join("nostalre/game"), None);
        assert_eq!(data_version::best(&candidates(&support, &games, &home)), Some((home.join("nostalre/game"), 1)));
        // the zip extracted next to the AppImage: ~/Games/PlayRO (newer: it wins)
        game(&games.join("PlayRO"), Some("g2\n"));
        assert_eq!(data_version::best(&candidates(&support, &games, &home)), Some((games.join("PlayRO"), 2)));
        // a remembered folder comes first among equals
        game(&root.join("elsewhere/PlayRO"), Some("g2\n"));
        assert!(remember(&support, &root.join("elsewhere")));
        let (dir, v) = data_version::best(&candidates(&support, &games, &home)).unwrap();
        assert_eq!(v, 2);
        assert!(dir.ends_with("elsewhere/PlayRO"), "{}", dir.display());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_notice_names_the_zip_and_the_folder() {
        let home = Path::new("/home/deck");
        let (title, p) = notice(None, 1, Path::new("/home/deck/Games"), home);
        assert_eq!(title, "Game files needed");
        assert!(p[0].contains("PlayRO-gamedata-g1.zip"), "{p:?}");
        assert!(p[1].contains("~/Games/PlayRO"), "{p:?}");
        let (title, p) = notice(Some((Path::new("/home/deck/Games/PlayRO"), 1)), 2, Path::new("/home/deck/Games"), home);
        assert_eq!(title, "Game files too old");
        assert!(p.iter().any(|l| l.contains("PlayRO-gamedata-g2.zip")), "{p:?}");
        assert!(p.last().unwrap().contains("Extract it in ~/Games"), "{p:?}");
    }
}
