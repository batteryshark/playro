// mK: Settings › Graphics › Looks as the world's shaders read it (global_uniforms::LooksUniform). Put ahead of
// terrain.wgsl, model.wgsl and model_animated.wgsl (lib.rs TERRAIN_SHADER, MODEL_SHADER, MODEL_ANIMATED_SHADER).

struct Looks {
    // 0 classic, 1 torches light the ground and walls and flicker, 2 also a sky/ground fill
    lighting: f32,
    time: f32,
    // 0 the classic shadow sprites (nothing here), 1 soft blobs on the ground, 2 cast away from the sun
    shadows: f32,
    shadow_strength: f32,
    // the way a shadow is cast over the ground (x, z), how far (radii), unused
    sun_ground: vec4<f32>,
    blob_count: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
    // x, y, z (the feet), radius
    blobs: array<vec4<f32>, 32>,
};

@group(0) @binding(8) var<uniform> looks: Looks;

// A torch's flicker: a light whose position.w is above 0 carries its phase there; the map's own lights (0) are steady
fn looks_flicker(phase: f32) -> f32 {
    if (phase <= 0.0) {
        return 1.0;
    }
    let t = looks.time * 7.0 + phase * 17.0;
    return 0.86 + 0.09 * sin(t) + 0.05 * sin(t * 2.7 + 1.3);
}

// The light left on an upward face (`up` 1) under the actors' soft shadows: 1 none. A blob only shades ground near
// its own height (not the ground under a bridge it stands on, nor a roof over it).
fn looks_shadow(world: vec3<f32>, up: f32) -> f32 {
    if (looks.shadows <= 0.0 || looks.blob_count == 0u || up < 0.3) {
        return 1.0;
    }
    let count = min(looks.blob_count, 32u);
    let stretched = looks.shadows > 1.5;
    let s = looks.sun_ground.xy;
    let reach = looks.sun_ground.z;
    var lit = 1.0;
    for (var i: u32 = 0u; i < count; i = i + 1u) {
        let b = looks.blobs[i];
        if (abs(world.y - b.y) > b.w * 1.5) {
            continue;
        }
        var d = (world.xz - b.xz) / b.w;
        if (stretched) {
            // stretched along the sun's way over the ground and pushed out along it; the feet stay in the shade
            let along = dot(d, s);
            let across = dot(d, vec2<f32>(-s.y, s.x));
            let a = select(along / (1.0 + reach), along, along < 0.0);
            d = vec2<f32>(a, across * 0.9);
        }
        let r2 = dot(d, d);
        if (r2 >= 1.0) {
            continue;
        }
        let shade = 1.0 - smoothstep(0.12, 1.0, r2);
        lit *= 1.0 - looks.shadow_strength * shade;
    }
    return mix(1.0, lit, smoothstep(0.3, 0.7, up));
}

// High lighting's sky/ground fill: faces turned up a little brighter, faces turned down darker (`up` -1 to 1)
fn looks_fill(up: f32) -> f32 {
    if (looks.lighting < 1.5) {
        return 1.0;
    }
    return 0.86 + 0.2 * (up * 0.5 + 0.5);
}
