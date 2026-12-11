//! mK: Settings › Graphics › Looks on the client's side: the renderer's levels, `/looks`, the actors' soft shadows
//! and the light around them.

use crate::App;
use nostalre_game::display::{LOOKS_PRESETS, Looks};

/// The levels as the renderer takes them
pub(crate) fn renderer_looks(l: Looks) -> nostalre_renderer::Looks {
    nostalre_renderer::Looks {
        lighting: l.lighting.min(2),
        bloom: l.bloom.min(2),
        grade: l.grade.min(2),
        shadows: l.shadows.min(2),
        sprite_edges: l.sprite_edges.min(1),
    }
}

/// `/looks off|low|high` or `/looks <lighting|bloom|grade|shadows|edges> <level>` from `now`; None: not understood
pub(crate) fn parse_looks(args: &str, now: Looks) -> Option<Looks> {
    let mut words = args.split_whitespace();
    let first = words.next()?.to_ascii_lowercase();
    let preset = |name: &str| ["off", "low", "high"].iter().position(|p| *p == name);
    if let Some(i) = preset(&first) {
        return words.next().is_none().then_some(LOOKS_PRESETS[i]);
    }
    let level_word = words.next()?.to_ascii_lowercase();
    let level = preset(&level_word).map(|i| i as u8).or_else(|| level_word.parse::<u8>().ok())?;
    if words.next().is_some() {
        return None;
    }
    let mut looks = now;
    match first.as_str() {
        "lighting" | "light" => looks.lighting = level.min(2),
        "bloom" => looks.bloom = level.min(2),
        "grade" | "grading" | "colour" | "color" => looks.grade = level.min(2),
        "shadows" | "shadow" => looks.shadows = level.min(2),
        "edges" | "sprites" => looks.sprite_edges = level.min(1),
        _ => return None,
    }
    Some(looks)
}

/// The chat's line for a change
pub(crate) fn describe(l: Looks) -> String {
    const LEVEL: [&str; 3] = ["off", "low", "high"];
    let level = |v: u8| LEVEL[(v as usize).min(2)];
    let preset = match l.preset() {
        Some(i) => ["Off", "Low", "High"][i as usize],
        None => "Custom",
    };
    format!(
        "Looks: {preset} (lighting {}, bloom {}, grading {}, shadows {}, sprite edges {})",
        level(l.lighting),
        level(l.bloom),
        level(l.grade),
        level(l.shadows),
        if l.sprite_edges > 0 { "smooth" } else { "pixel" },
    )
}

/// A soft shadow's radius in world units for an actor of `shadow_size` (shadow.rs): about the classic sprite's
/// (a ground cell is 5 units)
pub(crate) fn blob_radius(shadow_size: f32) -> f32 {
    5.5 * shadow_size
}

impl App {
    /// The ground under an actor standing at `cell` (GAT coordinates, as `movement.position()`), in world units
    pub(crate) fn actor_world(&self, cell: (f32, f32)) -> Option<glam::Vec3> {
        let (gat, coords) = (self.game.session.gat.as_ref()?, self.game.session.map_coords.as_ref()?);
        let (wx, _, wz) = coords.cell_to_world(cell.0 + 0.5, cell.1 + 0.5);
        Some(glam::Vec3::new(wx, gat.get_height(cell.0 + 0.5, cell.1 + 0.5), wz))
    }

    /// Looks' soft shadows are on (the classic shadow sprite gives way to them)
    pub(crate) fn soft_shadows(&self) -> bool {
        self.config.looks.shadows > 0
    }

    /// Looks' lighting: the light the map's lights and torches cast on an actor at `cell`, over its ground light
    pub(crate) fn actor_point_light(&self, cell: (f32, f32), elapsed: f32) -> [f32; 3] {
        if self.config.looks.lighting == 0 {
            return [0.0; 3];
        }
        match (&self.renderer, self.actor_world(cell)) {
            (Some(renderer), Some(world)) => {
                let l = renderer.point_light_at(world, elapsed);
                // a sprite has no normal to take it with: half of it, and never past full white
                [l[0] * 0.5, l[1] * 0.5, l[2] * 0.5]
            }
            _ => [0.0; 3],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_single_looks_parse() {
        let now = LOOKS_PRESETS[1];
        assert_eq!(parse_looks("high", now), Some(LOOKS_PRESETS[2]));
        assert_eq!(parse_looks("OFF", now), Some(LOOKS_PRESETS[0]));
        let bloom = parse_looks("bloom 2", now).unwrap();
        assert_eq!((bloom.bloom, bloom.lighting), (2, now.lighting));
        assert_eq!(parse_looks("shadows high", now).unwrap().shadows, 2);
        assert_eq!(parse_looks("edges 5", now).unwrap().sprite_edges, 1);
        assert_eq!(parse_looks("", now), None);
        assert_eq!(parse_looks("sparkle 1", now), None);
        assert_eq!(parse_looks("high please", now), None);
    }

    #[test]
    fn a_custom_mix_says_so() {
        let mut l = LOOKS_PRESETS[2];
        assert!(describe(l).starts_with("Looks: High"));
        l.bloom = 0;
        assert!(describe(l).starts_with("Looks: Custom"));
    }

    #[test]
    fn the_renderer_never_gets_past_high() {
        let r = renderer_looks(Looks { lighting: 9, bloom: 9, grade: 9, shadows: 9, sprite_edges: 9 });
        assert_eq!((r.lighting, r.bloom, r.grade, r.shadows, r.sprite_edges), (2, 2, 2, 2, 1));
    }
}
