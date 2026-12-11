//! art (rv4 C2): the interface's own painted icons beyond the HUD's set: the home's tiles, the upright tabs, the
//! quick menu's slices and the empty states wear the painted medallions (design/icons, the HUD set's style), and the
//! paper doll's empty cells a faint outline of what goes there. kRO's art stays for items and skills.
//!
//! The files ship beside the HUD's in the bundle's `hud/` (ios/assets/hud) and are served as
//! `data/texture/nostalre/hud/<name>.png`; the client says whether they all loaded ([`set_loaded`]) and every screen
//! falls back to kRO's menu art (or a bare cell) when they did not.
use std::sync::atomic::{AtomicBool, Ordering};

use nostalre_game::inventory::EquipmentLocation;

/// The painted medallions and the slot outlines: the bundle's `hud/<name>.png`
pub const FILES: [&str; 28] = [
    "equipment", "journal", "companions", "cart", "party", "guild", "friends", "mail", "storage", "porter", "rules",
    "dungeon", "bank", "sit", "shortcuts", "actions", "photo", "potion", "slot-head_top", "slot-head_mid",
    "slot-head_low", "slot-armor", "slot-weapon", "slot-shield", "slot-garment", "slot-shoes", "slot-accessory",
    "slot-ammo",
];

/// Each of [`FILES`] as the texture the client serves it as
pub const PATHS: [&str; 28] = [
    "data/texture/nostalre/hud/equipment.png",
    "data/texture/nostalre/hud/journal.png",
    "data/texture/nostalre/hud/companions.png",
    "data/texture/nostalre/hud/cart.png",
    "data/texture/nostalre/hud/party.png",
    "data/texture/nostalre/hud/guild.png",
    "data/texture/nostalre/hud/friends.png",
    "data/texture/nostalre/hud/mail.png",
    "data/texture/nostalre/hud/storage.png",
    "data/texture/nostalre/hud/porter.png",
    "data/texture/nostalre/hud/rules.png",
    "data/texture/nostalre/hud/dungeon.png",
    "data/texture/nostalre/hud/bank.png",
    "data/texture/nostalre/hud/sit.png",
    "data/texture/nostalre/hud/shortcuts.png",
    "data/texture/nostalre/hud/actions.png",
    "data/texture/nostalre/hud/photo.png",
    "data/texture/nostalre/hud/potion.png",
    "data/texture/nostalre/hud/slot-head_top.png",
    "data/texture/nostalre/hud/slot-head_mid.png",
    "data/texture/nostalre/hud/slot-head_low.png",
    "data/texture/nostalre/hud/slot-armor.png",
    "data/texture/nostalre/hud/slot-weapon.png",
    "data/texture/nostalre/hud/slot-shield.png",
    "data/texture/nostalre/hud/slot-garment.png",
    "data/texture/nostalre/hud/slot-shoes.png",
    "data/texture/nostalre/hud/slot-accessory.png",
    "data/texture/nostalre/hud/slot-ammo.png",
];

const DIR: &str = "data/texture/nostalre/hud/";

static LOADED: AtomicBool = AtomicBool::new(false);

/// The client preloaded the painted art (and the HUD's): whether every file loaded
pub fn set_loaded(on: bool) {
    LOADED.store(on, Ordering::Relaxed);
}

/// Whether the painted art is there to draw
pub fn loaded() -> bool {
    LOADED.load(Ordering::Relaxed)
}

/// A painted medallion's texture by its file name (the HUD's set or [`FILES`])
fn path(name: &'static str) -> &'static str {
    match name {
        // the HUD's own set (hud::MOBILE_ART_PATHS)
        "inventory" => "data/texture/nostalre/hud/inventory.png",
        "character" => "data/texture/nostalre/hud/character.png",
        "skills" => "data/texture/nostalre/hud/skills.png",
        "quest" => "data/texture/nostalre/hud/quest.png",
        "map" => "data/texture/nostalre/hud/map.png",
        "settings" => "data/texture/nostalre/hud/settings.png",
        "chat" => "data/texture/nostalre/hud/chat.png",
        "emotes" => "data/texture/nostalre/hud/emotes.png",
        _ => PATHS.iter().zip(FILES).find(|(_, f)| *f == name).map_or("", |(p, _)| p),
    }
}

/// The painted medallion for one of kRO's menu buttons (`…/menu_icon/bt_*.bmp`, the art the home's tiles, the tabs
/// and the empty states named): one table for every screen
pub fn for_menu_icon(kro: &str) -> Option<&'static str> {
    let name = kro.rsplit('/').next()?.strip_suffix(".bmp")?;
    let painted = match name {
        "bt_item" => "inventory",
        "bt_equip" => "equipment",
        "bt_skill" => "skills",
        "bt_status" => "character",
        "bt_quest" => "quest",
        "bt_achievement" => "journal",
        "bt_battle" => "companions",
        "bt_shop" => "cart",
        "bt_party" => "party",
        "bt_guild" => "guild",
        "bt_booking" => "friends",
        "bt_mail" => "mail",
        "bt_keyboard" => "chat",
        "bt_bank" => "storage",
        "bt_navigation" => "porter",
        "bt_map" => "map",
        "bt_option" => "settings",
        "bt_tip" => "rules",
        "bt_adventureguide" => "dungeon",
        "bt_probability" => "bank",
        _ => return None,
    };
    Some(path(painted))
}

/// The painted medallion a quick-menu slice wears over its word, by its label
pub fn for_slice(label: &str) -> Option<&'static str> {
    let name = match label {
        "Items" => "inventory",
        // d60p: the touch wheel's menu slices
        "Character" => "character",
        "Skills" => "skills",
        "Menu" => "settings",
        "Gear sets" => "equipment",
        "Emotes" => "emotes",
        "Minimap" | "Map" => "map",
        "Quests" | "Quest" | "Go to quest" => "quest",
        "Journal" => "journal",
        "Shortcuts" => "shortcuts",
        "Actions" => "actions",
        "Sit" | "Stand" => "sit",
        "Photo mode" => "photo",
        "Auto-potion" => "potion",
        "Cart" => "cart",
        "Companions" | "Merc: Follow" => "companions",
        "Storage" => "storage",
        "Porter" => "porter",
        "Chat" => "chat",
        _ => return None,
    };
    Some(path(name))
}

/// The faint outline an empty paper-doll cell shows: what goes there
pub fn slot_outline(location: EquipmentLocation) -> Option<&'static str> {
    use EquipmentLocation as L;
    let name = match location {
        L::HeadTop | L::CostumeHeadTop => "slot-head_top",
        L::HeadMid | L::CostumeHeadMid => "slot-head_mid",
        L::HeadLow | L::CostumeHeadLow => "slot-head_low",
        L::Armor | L::ShadowArmor => "slot-armor",
        L::HandRight | L::ShadowWeapon => "slot-weapon",
        L::HandLeft | L::ShadowShield => "slot-shield",
        L::Garment | L::CostumeGarment => "slot-garment",
        L::Shoes | L::ShadowShoes => "slot-shoes",
        L::AccessoryLeft | L::AccessoryRight | L::ShadowAccL | L::ShadowAccR => "slot-accessory",
        L::Ammo => "slot-ammo",
        _ => return None,
    };
    Some(path(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_painted_file_has_its_path() {
        for (f, p) in FILES.iter().zip(PATHS) {
            assert_eq!(p, format!("{DIR}{f}.png"));
        }
        // the HUD's own names resolve to the HUD's set
        for (f, p) in crate::hud::MOBILE_ART_FILES.iter().zip(crate::hud::MOBILE_ART_PATHS) {
            if ["inventory", "character", "skills", "quest", "map", "settings", "chat", "emotes"].contains(f) {
                assert_eq!(path(f), p);
            }
        }
    }

    #[test]
    fn every_menu_icon_has_a_painted_medallion() {
        // the home's tiles and the tabs: every kRO menu button the commands name
        for kro in crate::menu::command_icons() {
            let p = for_menu_icon(kro).unwrap_or_else(|| panic!("{kro} has no painted medallion"));
            assert!(!p.is_empty() && p.starts_with(DIR), "{kro}: {p}");
        }
        // the empty states'
        for kro in [crate::glass_sheet::icons::PARTY, crate::glass_sheet::icons::FRIENDS, crate::glass_sheet::icons::GUILD, crate::glass_sheet::icons::MAIL, crate::glass_sheet::icons::COMPANIONS] {
            assert!(for_menu_icon(kro).is_some(), "{kro}");
        }
        assert_eq!(for_menu_icon("data/texture/유저인터페이스/menu_icon/bt_equip.bmp"), Some("data/texture/nostalre/hud/equipment.png"));
        assert_eq!(for_menu_icon("data/texture/유저인터페이스/item/apple.bmp"), None);
    }

    #[test]
    fn the_quick_menu_root_wears_painted_art_on_every_slice() {
        for label in ["Sit", "Stand", "Emotes", "Shortcuts", "Gear sets", "Items", "Minimap", "Actions", "Quest", "Chat"] {
            assert!(for_slice(label).is_some_and(|p| !p.is_empty()), "{label}");
        }
        for label in ["Map", "Journal", "Quests", "Cart", "Companions", "Storage", "Porter", "Photo mode", "Auto-potion", "Go to quest"] {
            assert!(for_slice(label).is_some_and(|p| !p.is_empty()), "{label}");
        }
        // words stay words (the emotes' commands, the minimap's)
        assert_eq!(for_slice("Zoom in"), None);
    }

    #[test]
    fn every_doll_slot_has_an_outline() {
        use EquipmentLocation as L;
        for l in [
            L::HeadTop, L::HeadMid, L::HeadLow, L::Armor, L::HandRight, L::HandLeft, L::Garment, L::Shoes, L::AccessoryLeft, L::AccessoryRight, L::Ammo,
            L::CostumeHeadTop, L::CostumeHeadMid, L::CostumeHeadLow, L::CostumeGarment, L::ShadowArmor, L::ShadowWeapon, L::ShadowShield, L::ShadowShoes,
            L::ShadowAccL, L::ShadowAccR,
        ] {
            let p = slot_outline(l).unwrap_or_else(|| panic!("{l:?}"));
            assert!(PATHS.contains(&p), "{l:?}: {p}");
        }
    }

    #[test]
    fn the_shipped_files_are_in_the_repo_assets() {
        // ios/assets/hud beside the client (the parent repo's checkout): every file this module names
        // (upstream/client or a worktree under build/: the first ancestor with ios/assets/hud)
        let Some(dir) = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().map(|a| a.join("ios/assets/hud")).find(|d| d.is_dir()) else {
            return; // a client checkout without the parent repo around it
        };
        for f in FILES {
            assert!(dir.join(format!("{f}.png")).is_file(), "{f}.png missing from {}", dir.display());
        }
    }
}
