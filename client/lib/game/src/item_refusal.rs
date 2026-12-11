//! qs: why the server refused to take an item into the Kafra storage or the cart, or to drop it. rAthena answers a
//! refusal with a bare line in the player's chat (msg_conf 263 "This item cannot be dropped.", 264 "This item cannot be
//! stored.", 294 "This bounded item cannot be stored there.") and the item simply stays: a playtester (d57k) took it for a
//! storage that never works. The client remembers its last such request ([`ItemMove`]), and a refusal line soon after
//! it becomes a toast that names the item and says why, and, on a PlayRO server whose rule is off, which Server Rules
//! row allows it (the rules `solo_item_storage`, `solo_item_drop`; mods `solo-item-storage`, `solo-item-drop`).
use std::time::{Duration, Instant};

/// How long after the request a refusal line still belongs to it
pub const WINDOW: Duration = Duration::from_secs(3);

/// What the player asked the server to do with an item
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    /// Into the Kafra (or guild) storage, from the bag or the cart
    Store,
    /// Into the cart, from the bag or the storage
    Cart,
    /// Onto the ground
    Drop,
}

/// The last request: what, which item (its name), when
#[derive(Debug, Clone)]
pub struct ItemMove {
    pub kind: MoveKind,
    pub name: String,
    /// The guild's storage (its rule stays rAthena's)
    pub guild: bool,
    pub at: Instant,
}

/// The refusal a server line is (msg_conf 263, 264, 294), if it is one
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// 264: the item db's NoStorage / NoCart (the line is the same for both)
    NotStorable,
    /// 294: a character-bound item
    Bound,
    /// 263: NoDrop (or a bound or rental item)
    NotDroppable,
}

pub fn refusal_of(line: &str) -> Option<Refusal> {
    match line.trim() {
        "This item cannot be stored." => Some(Refusal::NotStorable),
        "This bounded item cannot be stored there." => Some(Refusal::Bound),
        "This item cannot be dropped." => Some(Refusal::NotDroppable),
        _ => None,
    }
}

/// What the server can do about it: the rule's mod is there and on, there but off, or not there at all
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleState {
    /// No such mod (a stock server, an older PlayRO one)
    Absent,
    /// The mod is there and its rule is off: the Server Rules row would allow it
    Off,
    /// On: the refusal has another cause (a guild's storage, a rental, a status)
    On,
}

/// What the client says about a refusal: a short toast (title, detail), a second one with the Server Rules row that
/// allows it (while that rule is off), and the whole sentence for the chat
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explained {
    pub title: String,
    pub detail: String,
    pub hint: Option<String>,
    pub chat: String,
}

/// The words for a refusal of the last request; None when the line is not about it (too late, or a drop line after a
/// storage request)
pub fn explain(refusal: Refusal, last: &ItemMove, now: Instant, rule: RuleState) -> Option<Explained> {
    if now.saturating_duration_since(last.at) > WINDOW {
        return None;
    }
    let name = &last.name;
    let (title, rule_row, place) = match (refusal, last.kind) {
        (Refusal::NotDroppable, MoveKind::Drop) => ("Can't drop", "Drop any item", "dropped"),
        (Refusal::NotStorable | Refusal::Bound, MoveKind::Store) => ("Can't store", "Store any item", "stored"),
        (Refusal::NotStorable | Refusal::Bound, MoveKind::Cart) => ("Can't cart", "Store any item", "put in the cart"),
        _ => return None,
    };
    let (why, sentence) = match refusal {
        Refusal::Bound => ("bound item".to_string(), format!("{name} is bound to this character and can't be {place} here.")),
        _ if last.guild => (
            "not for a guild".to_string(),
            format!("{name} can't go into a guild's storage (a quest or starter item)."),
        ),
        _ => (
            "quest item".to_string(),
            format!("{name} is a quest or starter item: the server won't let it be {place}."),
        ),
    };
    let hint = (rule == RuleState::Off && !last.guild).then(|| format!("Quality of life > {rule_row}"));
    let chat = match &hint {
        Some(_) => format!("{sentence} Game rules > Quality of life > {rule_row} allows it."),
        None => sentence,
    };
    Some(Explained { title: title.to_string(), detail: format!("{name} · {why}"), hint, chat })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last(kind: MoveKind, guild: bool) -> ItemMove {
        ItemMove { kind, name: "Blue Potion".into(), guild, at: Instant::now() }
    }

    #[test]
    fn the_servers_refusal_lines_are_known() {
        assert_eq!(refusal_of("This item cannot be stored."), Some(Refusal::NotStorable));
        assert_eq!(refusal_of("This bounded item cannot be stored there."), Some(Refusal::Bound));
        assert_eq!(refusal_of("This item cannot be dropped."), Some(Refusal::NotDroppable));
        assert_eq!(refusal_of("Stored."), None);
    }

    #[test]
    fn a_storage_refusal_names_the_item_and_the_rule_that_allows_it() {
        let l = last(MoveKind::Store, false);
        let e = explain(Refusal::NotStorable, &l, l.at, RuleState::Off).unwrap();
        assert_eq!((e.title.as_str(), e.detail.as_str()), ("Can't store", "Blue Potion · quest item"));
        assert_eq!(e.hint.as_deref(), Some("Quality of life > Store any item"));
        assert!(e.chat.ends_with("Game rules > Quality of life > Store any item allows it."), "{}", e.chat);
        // a stock server: no rule to point at
        let e = explain(Refusal::NotStorable, &l, l.at, RuleState::Absent).unwrap();
        assert!(e.hint.is_none() && !e.chat.contains("Game rules"), "{}", e.chat);
        // a guild's storage keeps the stock rule whatever the switch
        let g = last(MoveKind::Store, true);
        let e = explain(Refusal::NotStorable, &g, g.at, RuleState::Off).unwrap();
        assert_eq!(e.chat, "Blue Potion can't go into a guild's storage (a quest or starter item).");
        assert!(e.hint.is_none());
    }

    #[test]
    fn a_drop_refusal_and_a_cart_one() {
        let l = last(MoveKind::Drop, false);
        let e = explain(Refusal::NotDroppable, &l, l.at, RuleState::Off).unwrap();
        assert_eq!(e.title, "Can't drop");
        assert_eq!(e.hint.as_deref(), Some("Quality of life > Drop any item"));
        let c = last(MoveKind::Cart, false);
        assert_eq!(explain(Refusal::NotStorable, &c, c.at, RuleState::Absent).unwrap().title, "Can't cart");
        let e = explain(Refusal::Bound, &c, c.at, RuleState::On).unwrap();
        assert_eq!(e.detail, "Blue Potion · bound item");
        assert_eq!(e.chat, "Blue Potion is bound to this character and can't be put in the cart here.");
    }

    #[test]
    fn a_line_too_late_or_about_something_else_is_left_alone() {
        let l = last(MoveKind::Store, false);
        assert!(explain(Refusal::NotStorable, &l, l.at + WINDOW + Duration::from_millis(1), RuleState::Off).is_none());
        assert!(explain(Refusal::NotDroppable, &l, l.at, RuleState::Off).is_none());
    }
}
