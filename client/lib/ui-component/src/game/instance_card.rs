//! bw (d57n): the memorial dungeon's card (kRO's small "Memorial Dungeon" window): sx's strip tapped (touch), or the
//! menu's Dungeon tile (a controller), opens it: the dungeon's name, its state as the strip says it, and Destroy,
//! which asks first ("Everything inside is lost"), then sends CZ_MEMORIALDUNGEON_COMMAND 0x02cf (3: destroy).
//! rAthena takes it only off the dungeon's maps (clif_parse_MemorialDungeonCommand), from its owner or the party's
//! leader, so inside the card says to step out first and Destroy is dim. The server's 0x02ce (type 3) then closes
//! it: the strip goes, a toast says "Destroyed".
//!
//! The client feeds [`InstanceCard::view`] each frame; the card closes itself when the dungeon is gone.

use crate::glass;
use crate::glass_sheet;
use crate::pad_glyph::PadGlyph as G;
use crate::{BuildCtx, InGameWindow, Window};
use nostalre_game::event::GameEvent;
use nostalre_ui::frame::{UiFrame, WidgetId};

pub const INSTANCE_CARD_ID: WidgetId = WidgetId(16900);
const CLOSE_ID: WidgetId = WidgetId(16901);
const BACK_ID: WidgetId = WidgetId(16902);
const DESTROY_ID: WidgetId = WidgetId(16903);

/// What the card shows (the client's instance, as the strip says it)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstanceView {
    pub name: String,
    /// The strip's second line ("Ready · enter within 4:12 · 3:59:10 left")
    pub step: String,
    /// The player is on one of its maps
    pub inside: bool,
    /// Made (not still being made): only then can it be destroyed
    pub open: bool,
}

#[derive(Default)]
pub struct InstanceCard {
    open: bool,
    /// The client's instance now (None: none)
    pub view: Option<InstanceView>,
    /// Destroy asked: "are you sure"
    confirming: bool,
    /// Destroy sent: waiting for the server's close
    pub sent: bool,
    /// The press that asked is still down (a controller's A is a click held 120 ms): the question's Destroy, in the
    /// same place, waits for its release
    held_off: bool,
}

impl InstanceCard {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
        self.confirming = false;
        self.sent = false;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.confirming = false;
    }

    fn build_sheet(&mut self, ui: &mut UiFrame) -> Vec<GameEvent> {
        let Some(v) = self.view.clone() else {
            self.close();
            return Vec::new();
        };
        let pad: [(&[G], &str); 1] = [(&[G::A], if self.confirming { "Choose" } else { "Destroy" })];
        let s = glass_sheet::open_hinted(ui, INSTANCE_CARD_ID, "Memorial dungeon", (620.0, 400.0), &pad);
        let c = s.content;
        let x = c.x + 14.0;
        let w = c.w - 28.0;
        let mut y = c.y + 10.0;
        let lh = glass::line(ui, glass::TITLE);
        let name = glass::fit(ui, &v.name, w, glass::TITLE);
        glass::text_bold(ui, x, glass::baseline(ui, y, glass::TITLE), &name, glass::INK, glass::TITLE);
        y += lh + 6.0;
        let step = glass::fit(ui, &v.step, w, glass::BODY);
        glass::text(ui, x, glass::baseline(ui, y, glass::BODY), &step, glass::INK_SOFT, glass::BODY);
        y += glass::line(ui, glass::BODY) + 14.0;
        let can = v.open && !v.inside && !self.sent;
        let (note, ink) = if self.sent {
            ("Destroying…".to_string(), glass::INK_SOFT)
        } else if self.confirming {
            (format!("Destroy {}? Everything inside is lost; you'd have to make it again.", v.name), glass::WARN)
        } else if v.inside {
            ("Step out of the dungeon to destroy it.".to_string(), glass::INK_SOFT)
        } else if !v.open {
            ("Still being made.".to_string(), glass::INK_SOFT)
        } else {
            ("Done with it? Destroy it to make a new one.".to_string(), glass::INK_SOFT)
        };
        let lh9 = glass::line(ui, 0.95);
        for (k, l) in glass::wrap(ui, &note, w, 0.95).iter().take(3).enumerate() {
            glass::text_bold(ui, x, glass::baseline(ui, y + k as f32 * lh9, 0.95), l, ink, 0.95);
        }

        let mut events = Vec::new();
        let labels = if self.confirming {
            [(BACK_ID, "Cancel", false, true), (DESTROY_ID, "Destroy", true, can)]
        } else {
            [(BACK_ID, "Close", false, true), (DESTROY_ID, "Destroy…", true, can)]
        };
        let (tapped, start) = s.actions(ui, &labels);
        if self.held_off && !(ui.ctx.mouse_down || ui.ctx.mouse_clicked || ui.ctx.mouse_pressed) {
            self.held_off = false;
        }
        let tapped = tapped.filter(|_| !self.held_off);
        match tapped {
            Some(0) if self.confirming => self.confirming = false,
            Some(0) => self.close(),
            Some(1) if can && self.confirming => {
                self.confirming = false;
                self.sent = true;
                events.push(GameEvent::RequestInstanceDestroy);
            }
            Some(1) if can => {
                self.confirming = true;
                self.held_off = true;
            }
            _ => {}
        }
        s.hints(ui, start, &pad, "");
        if s.close(ui, CLOSE_ID) {
            self.close();
        }
        events
    }
}

impl Window for InstanceCard {
    fn has_grf_textures(&self) -> bool {
        false
    }

    fn set_has_grf_textures(&mut self, _value: bool) {}

    fn grf_texture_paths() -> Vec<&'static str> {
        Vec::new()
    }
}

impl InGameWindow for InstanceCard {
    fn wants_escape(&self, _ctx: &BuildCtx) -> bool {
        self.is_open()
    }

    /// Escape (B): out of the question, else the card closes
    fn on_escape(&mut self, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if self.confirming {
            self.confirming = false;
        } else {
            self.close();
        }
        Vec::new()
    }

    fn build(&mut self, ui: &mut UiFrame, _ctx: &mut BuildCtx) -> Vec<GameEvent> {
        if !self.is_open() {
            return Vec::new();
        }
        self.build_sheet(ui)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nostalre_ui::context::UiContext;
    use nostalre_ui::state::StateCache;
    use nostalre_ui::test_support::test_frame;

    fn frame(card: &mut InstanceCard, w: f32, h: f32) -> Vec<GameEvent> {
        let mut state = StateCache::new();
        let mut ctx = UiContext::new(w, h);
        let mut ui = test_frame(&mut ctx, &mut state);
        card.build_sheet(&mut ui)
    }

    fn tower(inside: bool) -> InstanceView {
        InstanceView { name: "Endless Tower".into(), step: "Ready · 3:59:10 left".into(), inside, open: true }
    }

    #[test]
    fn destroy_asks_first_and_only_outside() {
        for (w, h) in [(1280.0, 720.0), (430.0, 900.0)] {
            let mut card = InstanceCard::default();
            card.view = Some(tower(false));
            card.open();
            assert!(frame(&mut card, w, h).is_empty());
            assert!(card.is_open());
            // gone: the card closes itself
            card.view = None;
            frame(&mut card, w, h);
            assert!(!card.is_open());
        }
    }

    #[test]
    fn escape_backs_out_of_the_question() {
        let mut card = InstanceCard::default();
        card.view = Some(tower(false));
        card.open();
        card.confirming = true;
        let mut character = nostalre_game::character::Character::new();
        let data = nostalre_game::data_table::DataTable::new();
        card.on_escape(&mut crate::BuildCtx::test(&mut character, &data));
        assert!(card.is_open() && !card.confirming);
        card.on_escape(&mut crate::BuildCtx::test(&mut character, &data));
        assert!(!card.is_open());
    }
}
