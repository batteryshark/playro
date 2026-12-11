//! s111: an item's picture beside its description, as kRO's item window shows it: the item's collection art
//! (`collection/<resource>.bmp`, 75 by 100) or, for a card, its illustration (`cardbmp/<illust>.bmp`, from the card
//! illustration table); the icon when the game has no such picture. The client notes here which pictures loaded
//! (`note`, from its texture preload), so a screen knows whether to fall back before drawing an empty frame.
use std::collections::HashMap;
use std::sync::Mutex;

static LOADED: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

/// The client tried to load `path`: whether it did
pub fn note(path: &str, loaded: bool) {
    if let Ok(mut map) = LOADED.lock() {
        map.get_or_insert_with(HashMap::new).insert(path.to_string(), loaded);
    }
}

/// Whether `path` loaded: `None` while it has not been tried
pub fn loaded(path: &str) -> Option<bool> {
    LOADED.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(path).copied()))
}

/// The pictures an item can have, best first: a card's illustration, the collection art (then the icon)
pub fn candidates(data: &nostalre_game::data_table::DataTable, item: &nostalre_game::item::Item) -> Vec<String> {
    let mut out = Vec::new();
    if item.is_card()
        && let Some(path) = data.card_illustration.as_ref().and_then(|t| t.illustration_path(item.item_id))
    {
        out.push(path);
    }
    if let Some(name) = &item.resource_name {
        out.push(nostalre_resources::ui::collection::named(name));
    }
    out
}

/// The first of `paths` that loaded; while one before it has not been tried yet, nothing (no flash of the icon)
pub fn pick(paths: &[String]) -> Picked<'_> {
    for p in paths {
        match loaded(p) {
            Some(true) => return Picked::Art(p),
            Some(false) => continue,
            None => return Picked::Waiting,
        }
    }
    Picked::Icon
}

#[derive(Debug, PartialEq, Eq)]
pub enum Picked<'a> {
    Art(&'a str),
    Waiting,
    Icon,
}

/// A card's illustration (cardbmp, 306 by 428 or so) rather than collection art (75 by 100)
pub fn is_illustration(path: &str) -> bool {
    path.contains("/cardbmp/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_picture_that_loaded_else_the_icon() {
        let a = "data/texture/x/cardbmp/s111_test_a.bmp".to_string();
        let b = "data/texture/x/collection/s111_test_b.bmp".to_string();
        let paths = vec![a.clone(), b.clone()];
        assert_eq!(pick(&paths), Picked::Waiting);
        note(&a, false);
        assert_eq!(pick(&paths), Picked::Waiting);
        note(&b, true);
        assert_eq!(pick(&paths), Picked::Art(&b));
        note(&b, false);
        assert_eq!(pick(&paths), Picked::Icon);
        assert!(is_illustration(&a) && !is_illustration(&b));
    }
}
