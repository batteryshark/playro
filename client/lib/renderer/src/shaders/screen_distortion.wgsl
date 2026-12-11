struct Ripple {
    base_phase: f32,
    span_phase: f32,
    amplitude: f32,
    // mJ: 0 none, 1 protanopia, 2 deuteranopia, 3 tritanopia
    colour_filter: f32,
};

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;
@group(0) @binding(2) var<uniform> ripple: Ripple;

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

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let phase = ripple.base_phase + ripple.span_phase * (1.0 - in.uv.y);
    let shift = sin(phase) * ripple.amplitude;
    let uv = vec2<f32>(clamp(in.uv.x - shift, 0.0, 1.0), in.uv.y);
    let c = textureSample(scene, scene_sampler, uv);
    if ripple.colour_filter < 0.5 {
        return c;
    }
    return vec4<f32>(daltonize(c.rgb, ripple.colour_filter), c.a);
}

// mJ: daltonization (Fidaner et al.): the colours a kind of colour blindness cannot tell apart are simulated in LMS
// space, and the lost difference is moved into channels that kind still sees
fn daltonize(linear: vec3<f32>, kind: f32) -> vec3<f32> {
    let rgb = pow(max(linear, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    let l = 17.8824 * rgb.r + 43.5161 * rgb.g + 4.11935 * rgb.b;
    let m = 3.45565 * rgb.r + 27.1554 * rgb.g + 3.86714 * rgb.b;
    let s = 0.0299566 * rgb.r + 0.184309 * rgb.g + 1.46709 * rgb.b;
    var sl = l;
    var sm = m;
    var ss = s;
    if kind < 1.5 {
        sl = 2.02344 * m - 2.52581 * s;
    } else if kind < 2.5 {
        sm = 0.494207 * l + 1.24827 * s;
    } else {
        ss = -0.395913 * l + 0.801109 * m;
    }
    let sim = vec3<f32>(
        0.0809444479 * sl - 0.130504409 * sm + 0.116721066 * ss,
        -0.0102485335 * sl + 0.0540193266 * sm - 0.113614708 * ss,
        -0.000365296938 * sl - 0.00412161469 * sm + 0.693511405 * ss,
    );
    let err = rgb - sim;
    let shifted = vec3<f32>(0.0, 0.7 * err.r + err.g, 0.7 * err.r + err.b);
    let out = clamp(rgb + shifted, vec3<f32>(0.0), vec3<f32>(1.0));
    return pow(out, vec3<f32>(2.2));
}
