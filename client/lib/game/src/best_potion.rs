//! mH-4: "use best potion": the healing item that fits what is missing. Of the usable items carried that restore HP
//! (or SP), the smallest whose average heal covers what is missing (nothing wasted), else, when none covers it, the
//! strongest. Percent heals (Yggdrasil Berry and Seed, and the like) are kept back while an ordinary heal is
//! carried. The heal of an item is read from its script in the server's item database (`itemheal rand(45,65),0;`
//! 55 HP; `percentheal 25,0;` a quarter of the Max HP); the classic potions are known before the database loads.
//! The use itself is the ordinary RequestUseItem (the server's item delay applies).
//!
//! The parsing is pI-1's Quick Heal (removed in pI-4 with its button), widened to SP.
use crate::item::{InventoryTab, Item};

/// HP or SP
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pool {
    Hp,
    Sp,
}

/// The classic potions and herbs (rAthena's item_db_usable.yml), for when the server's item database is not read
/// yet (it loads on a thread) or has no such item
const KNOWN: [(u32, &str); 16] = [
    (501, "itemheal rand(45,65),0;"),          // Red Potion
    (502, "itemheal rand(105,145),0;"),        // Orange Potion
    (503, "itemheal rand(175,235),0;"),        // Yellow Potion
    (504, "itemheal rand(325,405),0;"),        // White Potion
    (505, "itemheal 0,rand(40,60);"),          // Blue Potion
    (507, "itemheal rand(18,28),0;"),          // Red Herb
    (508, "itemheal rand(38,58),0;"),          // Yellow Herb
    (509, "itemheal rand(75,115),0;"),         // White Herb
    (510, "itemheal 0,rand(16,24);"),          // Blue Herb
    (512, "itemheal rand(16,22),0;"),          // Apple
    (513, "itemheal rand(13,21),0;"),          // Banana
    (514, "itemheal rand(10,15),rand(3,8);"),  // Grape
    (518, "itemheal rand(70,100),rand(20,40);"), // Honey
    (519, "itemheal rand(27,37),0;"),          // Milk
    (607, "percentheal 100,100;"),             // Yggdrasil Berry
    (608, "percentheal 50,50;"),               // Yggdrasil Seed
];

pub fn known_script(item_id: u32) -> Option<&'static str> {
    KNOWN.iter().find(|(id, _)| *id == item_id).map(|(_, s)| *s)
}

/// What one use restores by its script, on average: (HP, SP, whether it is a percent heal), for a character of
/// `max` (Max HP, Max SP). The first `itemheal` or `percentheal` that restores anything; None when none does
pub fn expected(script: &str, max: (u32, u32)) -> Option<(f32, f32, bool)> {
    let flat = script.replace(['{', '}'], ";");
    for stmt in flat.split(';') {
        let mut s = stmt.trim();
        // `if (...) itemheal ...`: the command after the condition
        if let Some(rest) = s.strip_prefix("if") {
            let Some(after) = skip_parens(rest.trim_start()) else { continue };
            s = after.trim();
        } else if let Some(rest) = s.strip_prefix("else") {
            s = rest.trim();
        }
        let (cmd, rest) = match s.find([' ', '(']) {
            Some(i) => (&s[..i], s[i..].trim()),
            None => (s, ""),
        };
        let args = args(rest);
        let arg = |n: usize| args.get(n).copied().unwrap_or("0");
        let (hp, sp, percent) = match cmd {
            "itemheal" => (amount(arg(0)).unwrap_or(0.0), amount(arg(1)).unwrap_or(0.0), false),
            "percentheal" => {
                let p = |n: usize| arg(n).trim().parse::<f32>().unwrap_or(0.0) / 100.0;
                (p(0) * max.0 as f32, p(1) * max.1 as f32, true)
            }
            _ => continue,
        };
        if hp > 0.0 || sp > 0.0 {
            return Some((hp, sp, percent));
        }
    }
    None
}

/// The arguments up to the statement's end, split at top-level commas, their parentheses kept
fn args(rest: &str) -> Vec<&str> {
    let rest = rest.strip_prefix('(').unwrap_or(rest);
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => {
                out.push(&rest[start..i]);
                return out;
            }
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&rest[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&rest[start..]);
    out
}

/// `rand(45,65)` → 55; `400` → 400
fn amount(arg: &str) -> Option<f32> {
    let a = arg.trim();
    if let Some(inner) = a.strip_prefix("rand(").and_then(|r| r.strip_suffix(')')) {
        let (x, y) = inner.split_once(',')?;
        let (x, y): (f32, f32) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
        return Some((x + y) / 2.0);
    }
    a.parse().ok()
}

fn skip_parens(s: &str) -> Option<&str> {
    let mut depth = 0i32;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[i + 1..]);
                }
            }
            _ if depth == 0 => return None,
            _ => {}
        }
    }
    None
}

/// What the best potion would be for `pool`, `missing` points short: of the carried usable items `heal_of` gives
/// a heal for (the pool's average, whether it is a percent heal), the smallest that covers `missing`, else the
/// strongest; percent heals only while no ordinary heal is carried. A tie goes to the bigger stack
pub fn pick<'a>(items: &'a [Item], missing: u32, heal_of: impl Fn(u32) -> Option<(f32, bool)>) -> Option<(&'a Item, f32)> {
    let heals: Vec<(&Item, f32, bool)> = items
        .iter()
        .filter(|i| i.count > 0 && i.tab() == InventoryTab::Usable && !i.is_equipped())
        .filter_map(|i| heal_of(i.item_id).filter(|(a, _)| *a > 0.0).map(|(a, p)| (i, a, p)))
        .collect();
    let ordinary = heals.iter().any(|h| !h.2);
    let pool: Vec<&(&Item, f32, bool)> = heals.iter().filter(|h| !ordinary || !h.2).collect();
    let need = missing as f32;
    let covering = pool
        .iter()
        .filter(|h| h.1 >= need)
        .min_by(|a, b| a.1.total_cmp(&b.1).then(b.0.count.cmp(&a.0.count)));
    let best = covering.or_else(|| pool.iter().max_by(|a, b| a.1.total_cmp(&b.1).then(a.0.count.cmp(&b.0.count))));
    best.map(|h| (h.0, h.1))
}

/// An item's heal for `pool` from the server's item database as loaded now (else the classic potions'):
/// (the average, whether it is a percent heal)
pub fn heal_of_db(item_id: u32, pool: Pool, max: (u32, u32)) -> Option<(f32, bool)> {
    let script = crate::item_db::ItemDb::get().and_then(|db| db.item(item_id)).map(|e| e.script.clone());
    let (hp, sp, percent) = match script {
        Some(s) => expected(&s, max)?,
        None => expected(known_script(item_id)?, max)?,
    };
    Some((if pool == Pool::Hp { hp } else { sp }, percent))
}

/// The best potion for `pool` for a character: (the item, its average heal, the points missing); None when nothing
/// carried restores that pool
pub fn for_character(c: &crate::character::Character, pool: Pool) -> Option<(&Item, f32, u32)> {
    let (cur, max) = match pool {
        Pool::Hp => (c.hp, c.max_hp),
        Pool::Sp => (c.sp, c.max_sp),
    };
    let missing = max.saturating_sub(cur);
    let maxes = (c.max_hp, c.max_sp);
    pick(c.inventory.all_items(), missing, |id| heal_of_db(id, pool, maxes)).map(|(i, a)| (i, a, missing))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::ItemType;

    fn item(index: u16, item_id: u32, count: i16) -> Item {
        Item {
            grade: 0,
            options: Default::default(),
            index,
            item_id,
            item_type: ItemType::Healing,
            count,
            is_identified: true,
            is_damaged: false,
            refining_level: 0,
            slot: [0; 4],
            location: 0,
            wear_state: 0,
            name: String::new(),
            resource_name: None,
        }
    }

    fn known(pool: Pool) -> impl Fn(u32) -> Option<(f32, bool)> {
        move |id| {
            let (hp, sp, p) = expected(known_script(id)?, (1000, 200))?;
            Some((if pool == Pool::Hp { hp } else { sp }, p))
        }
    }

    #[test]
    fn scripts_give_hp_and_sp() {
        assert_eq!(expected("itemheal rand(45,65),0;", (100, 100)), Some((55.0, 0.0, false)));
        assert_eq!(expected("itemheal 0,rand(40,60);", (100, 100)), Some((0.0, 50.0, false)));
        assert_eq!(expected("percentheal 50,50;", (1000, 200)), Some((500.0, 100.0, true)));
        assert_eq!(expected("if (Class == Job_Novice) itemheal 100,0; else itemheal 10,0;", (1, 1)), Some((100.0, 0.0, false)));
        assert_eq!(expected("sc_start SC_INCSTR,60000,5;", (1, 1)), None);
    }

    #[test]
    fn the_smallest_that_covers_else_the_strongest() {
        let bag = vec![item(2, 501, 10), item(3, 503, 5), item(4, 504, 2), item(5, 607, 1), item(6, 505, 3)];
        let hp = known(Pool::Hp);
        // 40 missing: a Red Potion (55) covers it
        assert_eq!(pick(&bag, 40, &hp).map(|(i, _)| i.item_id), Some(501));
        // 150 missing: the Yellow (205), not the White (365)
        assert_eq!(pick(&bag, 150, &hp).map(|(i, _)| i.item_id), Some(503));
        // 900 missing: nothing ordinary covers it: the strongest ordinary one, the Berry kept back
        assert_eq!(pick(&bag, 900, &hp).map(|(i, _)| i.item_id), Some(504));
        // only the Berry: it is used
        assert_eq!(pick(&[item(5, 607, 1)], 900, &hp).map(|(i, _)| i.item_id), Some(607));
        // SP: the Blue Potion
        assert_eq!(pick(&bag, 30, known(Pool::Sp)).map(|(i, _)| i.item_id), Some(505));
        // nothing that heals SP
        assert!(pick(&bag[..4], 30, known(Pool::Sp)).is_some_and(|(i, _)| i.item_id == 607));
        assert!(pick(&bag[..3], 30, known(Pool::Sp)).is_none());
    }
}
