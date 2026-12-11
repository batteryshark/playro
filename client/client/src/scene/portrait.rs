//! iOS HUD (d13): the status card's portrait is the player's own sprite (the top of the body, the head with its
//! hair style and colour, the headgear) facing forward, clipped to the card's round face.
//!
//! Built once per sprite and face: the player's sprite is replaced whenever its look changes (hair, hair colour,
//! headgear, job), so a new `Rc` rebuilds it. Each frame only copies the cached quads into the UI's calls: no sprite
//! composition, no clipping, no allocation of its own (the quads are inline and share the static quad indices; a
//! layer's quads share one texture, so the UI renderer draws each layer in one run).
use nostalre_renderer::ui_renderer::UiVertex;
use nostalre_renderer::{EntitySprite, QUAD_INDICES, UiDrawCall, UiTextureRef, wgpu};
use nostalre_ui::rect::Rect;
use std::borrow::Cow;
use std::rc::Rc;

/// The head's box (hair included) as a share of the face's diameter
const HEAD: f32 = 0.72;
/// The head's centre below the face's centre, as a share of the diameter (negative: above), so the shoulders
/// show under it and a hat has room over it
const HEAD_Y: f32 = -0.07;
/// Sides of the polygon the face is clipped to
const SIDES: usize = 64;

#[derive(Default)]
pub struct PortraitCache {
    sprite: Option<Rc<EntitySprite>>,
    face: Option<[f32; 4]>,
    /// Each layer's sheet once, so the renderer draws a layer's quads in one run
    textures: Vec<wgpu::BindGroup>,
    /// Each quad and its layer's index in `textures`
    quads: Vec<(usize, [UiVertex; 4])>,
}

impl PortraitCache {
    /// Rebuilds the quads when the sprite or the face changed; true when it did
    pub fn update(&mut self, sprite: &Rc<EntitySprite>, face: Rect) -> bool {
        let same_sprite = self.sprite.as_ref().is_some_and(|s| Rc::ptr_eq(s, sprite));
        let key = [face.x, face.y, face.w, face.h];
        if same_sprite && self.face == Some(key) {
            return false;
        }
        self.sprite = Some(Rc::clone(sprite));
        self.face = Some(key);
        self.quads.clear();
        self.textures.clear();
        let d = face.w.min(face.h);
        let c = [face.x + face.w / 2.0, face.y + face.h / 2.0];
        // half a unit in, so no pixel shows past the glass face's own edge
        let r = d / 2.0 - 0.5;
        let anim = nostalre_formats::act::SpriteAnimationState::new(0);
        let batches = sprite.build_portrait_batches(&anim, [c[0], c[1] + HEAD_Y * d], HEAD * d);
        for batch in batches {
            let poly: Vec<UiVertex> = batch.vertices.iter().map(ui_vertex).collect();
            let clipped = clip_to_circle(poly, c, r);
            if clipped.is_empty() {
                continue;
            }
            let t = match self.textures.iter().position(|t| t == batch.texture) {
                Some(t) => t,
                None => {
                    self.textures.push(batch.texture.clone());
                    self.textures.len() - 1
                }
            };
            for quad in quads_of(&clipped) {
                self.quads.push((t, quad));
            }
        }
        true
    }

    /// Forgets the built portrait (not in game)
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Puts the cached quads into `calls` at `at` as UI calls; their textures go to `inline_textures`
    pub fn splice_into<'a>(
        &'a self,
        calls: &mut Vec<UiDrawCall>,
        at: usize,
        inline_textures: &mut Vec<&'a wgpu::BindGroup>,
    ) {
        let base = inline_textures.len();
        inline_textures.extend(self.textures.iter());
        let at = at.min(calls.len());
        calls.splice(
            at..at,
            self.quads.iter().map(|(t, quad)| UiDrawCall {
                vertices: (*quad).into(),
                indices: Cow::Borrowed(QUAD_INDICES),
                texture: UiTextureRef::Inline(base + t),
            }),
        );
    }

    /// ul: the cached quads as UI calls of their own (a window's sprite calls, spliced where the window marked);
    /// their textures go to `inline_textures`
    pub fn calls<'a>(&'a self, inline_textures: &mut Vec<&'a wgpu::BindGroup>) -> Vec<UiDrawCall> {
        let mut calls = Vec::new();
        self.splice_into(&mut calls, 0, inline_textures);
        calls
    }

    pub fn len(&self) -> usize {
        self.quads.len()
    }
}

fn ui_vertex(v: &nostalre_renderer::SpriteVertex) -> UiVertex {
    UiVertex {
        position: [v.position[0], v.position[1]],
        tex_coord: v.tex_coord,
        color: v.color,
    }
}

fn lerp(a: &UiVertex, b: &UiVertex, t: f32) -> UiVertex {
    let l = |x: f32, y: f32| x + (y - x) * t;
    UiVertex {
        position: [l(a.position[0], b.position[0]), l(a.position[1], b.position[1])],
        tex_coord: [l(a.tex_coord[0], b.tex_coord[0]), l(a.tex_coord[1], b.tex_coord[1])],
        color: std::array::from_fn(|i| l(a.color[i], b.color[i])),
    }
}

/// A convex polygon (a sprite's quad) cut to the regular `SIDES`-gon inscribed in the circle at `c`, radius `r`
/// (Sutherland–Hodgman; the texture coordinates and colours follow linearly, exact for an affine quad)
fn clip_to_circle(mut poly: Vec<UiVertex>, c: [f32; 2], r: f32) -> Vec<UiVertex> {
    let corner = |k: usize| {
        let a = k as f32 * std::f32::consts::TAU / SIDES as f32;
        [c[0] + r * a.cos(), c[1] + r * a.sin()]
    };
    // nothing to draw of a flat quad
    let area: f32 = (0..poly.len())
        .map(|i| {
            let (p, q) = (poly[i].position, poly[(i + 1) % poly.len()].position);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum();
    if area == 0.0 {
        return Vec::new();
    }
    for k in 0..SIDES {
        if poly.is_empty() {
            break;
        }
        let (a, b) = (corner(k), corner(k + 1));
        // > 0: on the circle's side of the edge a→b (the corners go the same way round as the angle)
        let side = |p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        let mut out = Vec::with_capacity(poly.len() + 2);
        for i in 0..poly.len() {
            let cur = &poly[i];
            let next = &poly[(i + 1) % poly.len()];
            let (sc, sn) = (side(cur.position), side(next.position));
            if sc >= 0.0 {
                out.push(*cur);
            }
            if (sc >= 0.0) != (sn >= 0.0) {
                out.push(lerp(cur, next, sc / (sc - sn)));
            }
        }
        poly = out;
    }
    if poly.len() < 3 { Vec::new() } else { poly }
}

/// A convex polygon as quads fanned from its first corner (a last triangle repeats its corner)
fn quads_of(poly: &[UiVertex]) -> Vec<[UiVertex; 4]> {
    let mut out = Vec::new();
    let mut i = 1;
    while i + 1 < poly.len() {
        if i + 2 < poly.len() {
            out.push([poly[0], poly[i], poly[i + 1], poly[i + 2]]);
            i += 2;
        } else {
            out.push([poly[0], poly[i], poly[i + 1], poly[i + 1]]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32) -> UiVertex {
        UiVertex {
            position: [x, y],
            tex_coord: [x / 100.0, y / 100.0],
            color: [1.0; 4],
        }
    }

    #[test]
    fn a_quad_inside_the_circle_stays_whole() {
        let quad = vec![v(-5.0, -5.0), v(5.0, -5.0), v(5.0, 5.0), v(-5.0, 5.0)];
        let out = clip_to_circle(quad, [0.0, 0.0], 50.0);
        assert_eq!(out.len(), 4);
        assert_eq!(quads_of(&out).len(), 1);
    }

    #[test]
    fn a_large_quad_is_cut_to_the_circle_and_keeps_its_texture_mapping() {
        let quad = vec![v(-100.0, -100.0), v(100.0, -100.0), v(100.0, 100.0), v(-100.0, 100.0)];
        let out = clip_to_circle(quad, [0.0, 0.0], 50.0);
        assert!(out.len() >= SIDES);
        for p in &out {
            let d = (p.position[0].powi(2) + p.position[1].powi(2)).sqrt();
            assert!((d - 50.0).abs() < 0.01, "{d}");
            assert!((p.tex_coord[0] - p.position[0] / 100.0).abs() < 1e-4);
        }
        assert!(quads_of(&out).len() >= (SIDES - 1) / 2);
    }

    #[test]
    fn a_quad_outside_the_circle_is_dropped() {
        let quad = vec![v(60.0, 60.0), v(70.0, 60.0), v(70.0, 70.0), v(60.0, 70.0)];
        assert!(clip_to_circle(quad, [0.0, 0.0], 50.0).is_empty());
    }
}
