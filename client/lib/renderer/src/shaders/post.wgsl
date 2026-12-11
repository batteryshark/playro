// mK: the Looks pass. The world is drawn into an offscreen frame; this resolves it to the screen with a light
// bloom (bright parts blurred at a quarter of the size and laid back over), a mild tone curve and saturation, and
// an optional vignette. Everything is in the gamma space the scene is drawn in.

struct Post {
    // 1 / the source's size (the pass's input), for the taps
    texel: vec2<f32>,
    // the blur's direction (texels): (1, 0) across, (0, 1) down
    dir: vec2<f32>,
    bloom: f32,
    threshold: f32,
    // 0 none, 1 the tone curve and saturation at full
    grade: f32,
    vignette: f32,
    saturation: f32,
    contrast: f32,
    warmth: f32,
    _pad: f32,
};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bloom_tex: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@group(0) @binding(3) var<uniform> post: Post;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let corner = corners[index];
    var out: VertexOutput;
    out.clip_position = vec4<f32>(corner, 0.0, 1.0);
    out.uv = vec2<f32>((corner.x + 1.0) * 0.5, (1.0 - corner.y) * 0.5);
    return out;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

// The full frame to a quarter: four bilinear taps cover the 4x4 block; only what is above the threshold (soft knee)
@fragment
fn fs_bright(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = post.texel;
    var c = textureSample(source, lin, in.uv + vec2<f32>(-t.x, -t.y)).rgb;
    c += textureSample(source, lin, in.uv + vec2<f32>(t.x, -t.y)).rgb;
    c += textureSample(source, lin, in.uv + vec2<f32>(-t.x, t.y)).rgb;
    c += textureSample(source, lin, in.uv + vec2<f32>(t.x, t.y)).rgb;
    c *= 0.25;
    let l = luma(c);
    let knee = 0.15;
    let soft = clamp(l - post.threshold + knee, 0.0, 2.0 * knee);
    let w = max(soft * soft / (4.0 * knee + 1e-4), l - post.threshold) / max(l, 1e-4);
    return vec4<f32>(c * max(w, 0.0), 1.0);
}

// A 9-tap gaussian along `dir` (five bilinear fetches)
@fragment
fn fs_blur(in: VertexOutput) -> @location(0) vec4<f32> {
    let step = post.dir * post.texel;
    var c = textureSample(source, lin, in.uv).rgb * 0.2270270270;
    c += textureSample(source, lin, in.uv + step * 1.3846153846).rgb * 0.3162162162;
    c += textureSample(source, lin, in.uv - step * 1.3846153846).rgb * 0.3162162162;
    c += textureSample(source, lin, in.uv + step * 3.2307692308).rgb * 0.0702702703;
    c += textureSample(source, lin, in.uv - step * 3.2307692308).rgb * 0.0702702703;
    return vec4<f32>(c, 1.0);
}

@fragment
fn fs_composite(in: VertexOutput) -> @location(0) vec4<f32> {
    var c = textureSample(source, lin, in.uv).rgb;
    if (post.bloom > 0.0) {
        let b = textureSample(bloom_tex, lin, in.uv).rgb * post.bloom;
        // screen blend: highlights glow without blowing out to white
        c = 1.0 - (1.0 - c) * (1.0 - b);
    }
    if (post.grade > 0.0) {
        // a gentle S-curve about the middle grey, a touch more colour, a hair warmer
        let s = c * c * (3.0 - 2.0 * c);
        var g = mix(c, s, post.contrast);
        let l = luma(g);
        g = mix(vec3<f32>(l), g, post.saturation);
        g *= vec3<f32>(1.0 + post.warmth, 1.0, 1.0 - post.warmth);
        c = mix(c, clamp(g, vec3<f32>(0.0), vec3<f32>(1.0)), post.grade);
    }
    if (post.vignette > 0.0) {
        let d = in.uv - 0.5;
        let v = 1.0 - smoothstep(0.35, 0.85, length(d * vec2<f32>(1.0, 0.8)));
        c *= mix(1.0, v, post.vignette);
    }
    return vec4<f32>(c, 1.0);
}
