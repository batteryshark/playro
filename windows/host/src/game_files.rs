//! gd: where the Windows app finds the kRO game files (docs/modern/gd.md). They are a separate, shared download,
//! `PlayRO-gamedata-g<N>.zip` (a PlayRO\ folder), so an app update is only the small app zip. Looked for (data_version.rs
//! `beside`): `NOSTALRE_GAME`; the folder the player picked once (`%APPDATA%\nostalRE\game-path.txt`); the install's
//! `game\` (an old all-in-one install); beside PlayRO.exe (both zips extracted into one folder); `PlayRO-data` /
//! `PlayRO` in or beside the install; `PlayRO-gamedata-*\PlayRO` one or two folders up (Explorer's "Extract all").
//! The newest version found wins. None, or too old: the "Game files needed" box names the zip and offers a folder
//! picker; the folder picked is remembered.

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

/// Every place the game files may be, in order (the first of equal versions wins)
fn candidates(dirs: &Dirs) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = remembered(&dirs.support) {
        out.extend(data_version::picked(&dir));
    }
    out.extend(data_version::beside(&dirs.install));
    out.push(dirs.support.join("game"));
    out
}

/// Sets `dirs.game` to the game files (true), or tells the player what to download and lets them pick a folder;
/// false: none found and the player quit. The server test (no window, no hand for a dialog) only logs.
pub fn resolve(dirs: &mut Dirs, server_test: bool) -> bool {
    let needed = data_version::needed();
    if let Some(game) = std::env::var_os("NOSTALRE_GAME") {
        dirs.game = PathBuf::from(game);
        let v = data_version::of(&dirs.game);
        tracing::info!("game files: {} (NOSTALRE_GAME; data g{v}, needs g{needed})", dirs.game.display());
        return data_version::has_game(&dirs.game);
    }
    loop {
        let found = data_version::best(&candidates(dirs));
        let text = match &found {
            Some((dir, v)) if *v >= needed => {
                tracing::info!("game files: {} (data g{v}, needs g{needed}: ok)", dir.display());
                dirs.game = dir.clone();
                return true;
            }
            Some((dir, v)) => {
                tracing::error!("game files: {} is data g{v}, too old (needs g{needed}: {})", dir.display(), data_version::zip_name(needed));
                format!(
                    "{}\n\nIn the folder you extract it to, PlayRO finds it by itself next time. If you extracted it \
                     somewhere else: OK chooses that folder (PlayRO remembers it). Cancel quits.\n\nFound: {}",
                    data_version::too_old(*v, needed).unwrap_or_default(),
                    dir.display()
                )
            }
            None => {
                tracing::error!("game files: none found around {} (needs {})", dirs.install.display(), data_version::zip_name(needed));
                format!(
                    "PlayRO needs its game files: {} (about 4.8 GB), the second download beside the app. You \
                     download it once; app updates do not need it again.\n\n\
                     Extract it into the same folder you extracted the app into (for example C:\\Games: both make \
                     C:\\Games\\PlayRO), then start PlayRO.exe again.\n\n\
                     If you extracted it somewhere else: OK chooses that folder (PlayRO remembers it). Cancel quits.",
                    data_version::zip_name(needed)
                )
            }
        };
        if server_test {
            tracing::error!("(the Game files needed box is not shown in the server test) {text}");
            if let Some((dir, _)) = found {
                dirs.game = dir;
            }
            return false;
        }
        if !ask(&text) {
            return false;
        }
        let Some(dir) = pick_folder() else { continue };
        match data_version::best(&data_version::picked(&dir)) {
            Some((game, v)) => {
                tracing::info!("game files picked: {} (data g{v})", game.display());
                let _ = fs::create_dir_all(&dirs.support);
                if let Err(e) = fs::write(dirs.support.join(REMEMBERED), format!("{}\n", game.display())) {
                    tracing::error!("remembering the game folder: {e}");
                }
            }
            None => {
                tracing::warn!("game files picked: {} has no data.grf", dir.display());
                crate::alert(&format!(
                    "{} has no game files (data.grf).\n\nChoose the PlayRO folder you extracted {} into.",
                    dir.display(),
                    data_version::zip_name(needed)
                ));
            }
        }
    }
}

/// "Game files needed": OK (choose a folder) or Cancel (quit)
fn ask(text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDOK, MB_ICONWARNING, MB_OKCANCEL, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("PlayRO: Game files needed"));
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OKCANCEL | MB_ICONWARNING) == IDOK }
}

/// Windows' own folder dialog (PowerShell, no console window, as the Import dialog)
fn pick_folder() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
                  $d.Description = 'The PlayRO folder from PlayRO-gamedata (the one with data.grf)'; \
                  $d.ShowNewFolderButton = $false; \
                  if ($d.ShowDialog() -eq 'OK') { [Console]::OutputEncoding = [Text.Encoding]::UTF8; $d.SelectedPath }";
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !path.is_empty()).then(|| PathBuf::from(path))
}
