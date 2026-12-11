struct CameraUniforms {
    view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    proj: mat4x4<f32>,
    eye_pos: vec4<f32>,
};

struct LightUniforms {
    light_dir: vec4<f32>,
    diffuse_color: vec4<f32>,
    ambient_color: vec4<f32>,
    shadow_strength: f32,
};

struct FogUniforms {
    color: vec4<f32>,
    near: f32,
    far: f32,
    enabled: f32,
};

// The map's water, for caustics on the bed under it; strength 0 = none.
struct WaterGlobals {
    level: f32,
    time: f32,
    strength: f32,
    cell_size: f32,
};

struct PointLight {
    position: vec4<f32>,
    color_range: vec4<f32>,
};

struct PointLights {
    count: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
    lights: array<PointLight, 32>,
};

@group(0) @binding(0) var<uniform> camera: CameraUniforms;
@group(0) @binding(1) var<uniform> light: LightUniforms;
@group(0) @binding(2) var<uniform> point_lights: PointLights;
@group(0) @binding(3) var<uniform> fog: FogUniforms;
@group(0) @binding(7) var<uniform> water_globals: WaterGlobals;
@group(1) @binding(0) var ground_texture: texture_2d<f32>;
@group(1) @binding(1) var ground_sampler: sampler;
@group(2) @binding(0) var lightmap_texture: texture_2d<f32>;
@group(2) @binding(1) var lightmap_sampler: sampler;

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn apply_fog(color: vec3<f32>, view_pos: vec3<f32>) -> vec3<f32> {
    if (fog.enabled <= 0.0) {
        return color;
    }
    let fog_amount = clamp(
        (length(view_pos) - fog.near) / (fog.far - fog.near),
        0.0,
        1.0,
    );
    return mix(color, fog.color.rgb, fog_amount);
}

fn caustic_hash(p: vec2<f32>) -> vec2<f32> {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}

// One layer of caustic light: the thin network where two Voronoi cells meet (F2 - F1 small), cell points
// drifting so the network wanders.
fn caustic_layer(p: vec2<f32>, t: f32) -> f32 {
    let ip = floor(p);
    let fp = p - ip;
    var f1 = 8.0;
    var f2 = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let nb = vec2<f32>(f32(x), f32(y));
            let h = caustic_hash(ip + nb);
            let o = 0.5 + 0.4 * sin(t + 6.2831 * h);
            let d = length(nb + o - fp);
            if (d < f1) {
                f2 = f1;
                f1 = d;
            } else if (d < f2) {
                f2 = d;
            }
        }
    }
    return 1.0 - smoothstep(0.0, 0.14, f2 - f1);
}

// Caustics on ground under the water, fading in from the waterline and out with depth.
fn caustics(world: vec3<f32>) -> f32 {
    let depth = (world.y - water_globals.level) / water_globals.cell_size;
    if (water_globals.strength <= 0.0 || depth <= 0.0) {
        return 0.0;
    }
    let p = world.xz / water_globals.cell_size * 0.8;
    let t = water_globals.time * 0.6;
    let a = caustic_layer(p, t);
    let b = caustic_layer(vec2<f32>(p.x * 0.866 - p.y * 0.5, p.x * 0.5 + p.y * 0.866) * 1.3 + 17.0, t * 1.3);
    let fade = smoothstep(0.0, 0.3, depth) * exp(-depth * 0.45);
    return max(a, b) * fade * water_globals.strength;
}

// mK: Looks' torches on the ground. Only the lights a map effect brings (position.w, the flicker's phase, above 0):
// the map's own lights are baked into the ground's lightmap already.
fn torch_light(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    if (looks.lighting <= 0.0) {
        return acc;
    }
    let count = min(point_lights.count, 32u);
    for (var i: u32 = 0u; i < count; i = i + 1u) {
        let l = point_lights.lights[i];
        if (l.position.w <= 0.0) {
            continue;
        }
        let r = l.color_range.a;
        let to_light = l.position.xyz - world;
        let d = length(to_light);
        if (d >= r) {
            continue;
        }
        let n = d / r;
        let fall = (1.0 - n * n) * (1.0 - n * n);
        let lambert = max(dot(to_light / max(d, 1e-4), normal), 0.0) * 0.6 + 0.4;
        acc += l.color_range.rgb * fall * lambert * looks_flicker(l.position.w);
    }
    return acc;
}

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tex_coord: vec2<f32>,
    @location(3) lightmap_coord: vec2<f32>,
    @location(4) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coord: vec2<f32>,
    @location(1) lightmap_coord: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) color: vec4<f32>,
    @location(4) world_position: vec3<f32>,
    @location(5) view_pos: vec3<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(in.position, 1.0);
    out.tex_coord = in.tex_coord;
    out.lightmap_coord = in.lightmap_coord;
    out.normal = in.normal;
    out.color = in.color;
    out.world_position = in.position;
    let view_pos = camera.view * vec4<f32>(in.position, 1.0);
    out.view_pos = view_pos.xyz;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(ground_texture, ground_sampler, in.tex_coord);

    // It seems map makers fill the void around a map with cells whose UVs point at a
    // colour-keyed patch, so a cell that keys out must leave the background.
    if tex_color.a < 0.81 {
        discard;
    }

    let lightmap = textureSample(lightmap_texture, lightmap_sampler, in.lightmap_coord);

    let sunlight = light.diffuse_color.rgb;
    let ambient = light.ambient_color.rgb;

    let normal = normalize(in.normal);
    let n_dot_l = max(dot(normal, normalize(light.light_dir.xyz)), 0.0);
    let shadow = lightmap.a;
    // mK: negative Y is up
    let up = -normal.y;
    let combined_light =
        clamp(sunlight * n_dot_l + ambient * looks_fill(up), vec3<f32>(0.0), vec3<f32>(1.0)) * shadow;

    let albedo = in.color.rgb * linear_to_srgb(tex_color.rgb);
    var color = clamp(
        albedo * combined_light + lightmap.rgb + albedo * torch_light(in.world_position, normal),
        vec3<f32>(0.0),
        vec3<f32>(1.0),
    );

    // sunlight focused by the waves, where the sun reaches the bed
    color += sunlight * n_dot_l * shadow * caustics(in.world_position);
    color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    color *= looks_shadow(in.world_position, up);

    color = apply_fog(color, in.view_pos);

    let alpha = tex_color.a * in.color.a;

    return vec4<f32>(color, alpha);
}
