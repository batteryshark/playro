//! fe: the game's files are missing (a fresh install before the kRO client folder was copied in): one glass sheet
//! that says what to copy where, instead of a login into a world with no art (a blue void, no sprites, no map).
//! Without them nothing else can be shown, so this is the whole screen until the app is closed.

use crate::glass;
use nostalre_ui::frame::{UiFrame, WidgetId};
use nostalre_ui::rect::Rect;

pub const GAME_FILES_WINDOW_ID: WidgetId = WidgetId(18900);
const QUIT_ID: WidgetId = WidgetId(18901);

/// The sheet's paragraphs; `place` is where the files go, said the way the player finds it
pub fn lines(place: &str) -> [String; 2] {
    [
        "PlayRO plays with Ragnarok Online's own game files (data.grf and the rest of the game folder, about \
         4.5 GB). They are not inside the app."
            .to_string(),
        format!("Copy them into {place}, then open PlayRO again."),
    ]
}

/// The sheet, as tall as its text; true when Quit was pressed (`can_quit`: the host can end the app; a desktop
/// closes its window)
pub fn build(ui: &mut UiFrame, place: &str, can_quit: bool) -> bool {
    build_text(ui, "Game files needed", &lines(place), can_quit)
}

/// ai: the same sheet with the host's own title and paragraphs (Linux names the download, PlayRO-gamedata-g<N>.zip,
/// and where to extract it); the last paragraph, what to do, in bold
pub fn build_text(ui: &mut UiFrame, title: &str, paragraphs: &[String], can_quit: bool) -> bool {
    super::glass_backdrop(ui);
    let l = super::glass_layout(ui, 760.0);
    let (pad, t) = (22.0, l.touch);
    let w = l.sheet.w - 2.0 * pad;
    let lh = glass::line(ui, glass::BODY);
    let gap = (lh * 0.6).floor();
    let last = paragraphs.len().saturating_sub(1);
    // the bold paragraph wrapped by its bold width (it ran past the sheet's edge measured as plain text)
    let paragraphs: Vec<Vec<String>> = paragraphs
        .iter()
        .enumerate()
        .map(|(i, p)| if i == last { glass::wrap_bold(ui, p, w, glass::BODY) } else { glass::wrap(ui, p, w, glass::BODY) })
        .collect();
    let text_h: f32 = paragraphs.iter().map(|p| p.len() as f32 * lh).sum::<f32>() + gap;
    let h = (glass::header_height(ui) + 1.5 + pad + text_h + if can_quit { pad + t } else { 0.0 } + pad)
        .ceil()
        .min(l.sheet.h);
    let sheet = glass::centred(ui.ctx.screen_width / 2.0, ui.ctx.screen_height / 2.0, l.sheet.w, h);
    ui.window_fixed(GAME_FILES_WINDOW_ID, sheet.w, sheet.h, sheet.x, sheet.y);
    let body = glass::sheet(ui, sheet, title);
    let x = body.x + pad;
    let mut y = body.y + pad;
    for (i, paragraph) in paragraphs.iter().enumerate() {
        for line in paragraph {
            let baseline = glass::baseline(ui, y, glass::BODY);
            // the last paragraph says what to do: in bold
            if i == last {
                glass::text_bold(ui, x, baseline, line, glass::INK, glass::BODY);
            } else {
                glass::text(ui, x, baseline, line, glass::INK_SOFT, glass::BODY);
            }
            y += lh;
        }
        y += gap;
    }
    if !can_quit {
        return false;
    }
    let bw = (glass::measure_bold(ui, "Quit", glass::TITLE) + 64.0).max(t * 2.6).ceil();
    let quit = Rect::new(body.x + body.w - pad - bw, body.y + body.h - pad - t, bw, t);
    glass::button(ui, QUIT_ID, quit, "Quit", glass::Kind::Primary) || ui.ctx.key_enter
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_says_where_the_files_go() {
        let [what, place] = lines("Files > On My iPhone > PlayRO > nostalRE");
        assert!(what.contains("data.grf"));
        assert_eq!(place, "Copy them into Files > On My iPhone > PlayRO > nostalRE, then open PlayRO again.");
    }
}
