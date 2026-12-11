//! d38c (TODO 23): a frosted backdrop behind one HUD rect (the top target panel). The finished scene under the rect
//! is copied out, blurred at a quarter of its size (a 9-tap pass down, a 9-tap pass back up with bilinear filtering)
//! and drawn back into the frame under the UI, masked to the panel's rounded corners and its fade. The panel's own
//! translucent tint then draws over it, so it looks as before, only the ground's detail no longer crawls through.
//! Cost: one rect copy and two passes over a quarter-size texture; nothing when no panel is up.

/// Where to frost, in physical pixels, with the panel's corner radius (pixels) and fade (0-1)
#[derive(Debug, Clone, Copy)]
pub struct BackdropBlur {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub alpha: f32,
}

/// The downsample factor
const DOWN: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    /// The source's texel size (1/w, 1/h)
    texel: [f32; 2],
    /// The rect's size in pixels (the mask)
    size: [f32; 2],
    radius: f32,
    alpha: f32,
    spread: f32,
    _pad: f32,
}

const SHADER: &str = r#"
struct Params { texel: vec2<f32>, size: vec2<f32>, radius: f32, alpha: f32, spread: f32, pad: f32 };
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> p: Params;

struct Out { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    // one triangle over the viewport
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: Out;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

fn blur9(uv: vec2<f32>) -> vec3<f32> {
    let d = p.texel * p.spread;
    var c = textureSample(src, samp, uv).rgb * 0.25;
    c += textureSample(src, samp, uv + vec2<f32>(d.x, 0.0)).rgb * 0.125;
    c += textureSample(src, samp, uv - vec2<f32>(d.x, 0.0)).rgb * 0.125;
    c += textureSample(src, samp, uv + vec2<f32>(0.0, d.y)).rgb * 0.125;
    c += textureSample(src, samp, uv - vec2<f32>(0.0, d.y)).rgb * 0.125;
    c += textureSample(src, samp, uv + d).rgb * 0.0625;
    c += textureSample(src, samp, uv - d).rgb * 0.0625;
    c += textureSample(src, samp, uv + vec2<f32>(d.x, -d.y)).rgb * 0.0625;
    c += textureSample(src, samp, uv + vec2<f32>(-d.x, d.y)).rgb * 0.0625;
    return c;
}

@fragment fn fs_down(i: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(blur9(i.uv), 1.0);
}

@fragment fn fs_up(i: Out) -> @location(0) vec4<f32> {
    // the rounded rect's mask (1 inside, a pixel of anti-aliasing at the edge)
    let px = i.uv * p.size;
    let half = p.size * 0.5;
    let q = abs(px - half) - (half - vec2<f32>(p.radius));
    let dist = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - p.radius;
    let mask = clamp(0.5 - dist, 0.0, 1.0);
    return vec4<f32>(blur9(i.uv), mask * p.alpha);
}
"#;

pub struct Backdrop {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    params_down: wgpu::Buffer,
    params_up: wgpu::Buffer,
    /// The copied rect (the surface's format) and its quarter-size blur, kept while the size holds
    textures: Option<(u32, u32, wgpu::Texture, wgpu::TextureView, wgpu::Texture, wgpu::TextureView)>,
    surface_format: wgpu::TextureFormat,
    scene_format: wgpu::TextureFormat,
}

impl Backdrop {
    pub fn new(device: &wgpu::Device, surface_format: wgpu::TextureFormat, scene_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop blur"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop blur"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop blur"),
            bind_group_layouts: &[&layout],
            immediate_size: 0,
        });
        let pipeline = |entry: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("backdrop blur"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: scene_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let down = pipeline("fs_down", None);
        let up = pipeline("fs_up", Some(wgpu::BlendState::ALPHA_BLENDING));
        let params = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: std::mem::size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("backdrop blur"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        Self {
            layout,
            sampler,
            down,
            up,
            params_down: params("backdrop down"),
            params_up: params("backdrop up"),
            textures: None,
            surface_format,
            scene_format,
        }
    }

    /// Frosts `blur` in the frame: `scene` is the finished frame's texture (COPY_SRC), `target` the view the UI draws
    /// into next
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::Texture,
        target: &wgpu::TextureView,
        blur: BackdropBlur,
        scene_scale: f32,
    ) {
        // hf: `scene` may be the world at Render resolution's smaller size (`scene_scale` of the screen): the rect is
        // read from it at that scale and drawn back at the screen's
        let k = if scene_scale > 0.0 { scene_scale.min(1.0) } else { 1.0 };
        let (fw, fh) = (scene.width(), scene.height());
        let (tw, th) = ((fw as f32 / k).round() as u32, (fh as f32 / k).round() as u32);
        let x0 = blur.x.max(0.0).floor() as u32;
        let y0 = blur.y.max(0.0).floor() as u32;
        let x1 = ((blur.x + blur.w).ceil() as u32).min(tw);
        let y1 = ((blur.y + blur.h).ceil() as u32).min(th);
        if x1 <= x0 + DOWN || y1 <= y0 + DOWN || blur.alpha <= 0.0 || scene.format() != self.surface_format {
            return;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        // the rect in the scene's pixels
        let (cx0, cy0) = (((x0 as f32 * k).floor() as u32).min(fw - 1), ((y0 as f32 * k).floor() as u32).min(fh - 1));
        let cw = ((w as f32 * k).round() as u32).clamp(1, fw - cx0);
        let ch = ((h as f32 * k).round() as u32).clamp(1, fh - cy0);
        let (sw, sh) = ((cw / DOWN).max(1), (ch / DOWN).max(1));
        if self.textures.as_ref().is_none_or(|t| t.0 != cw || t.1 != ch) {
            let view_formats: &[wgpu::TextureFormat] =
                if self.scene_format != self.surface_format { &[self.scene_format] } else { &[] };
            let copy = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("backdrop copy"),
                size: wgpu::Extent3d { width: cw, height: ch, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.surface_format,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats,
            });
            // read through the scene's (non-sRGB) format: the frame's values as they are, as the UI writes them
            let copy_view = copy.create_view(&wgpu::TextureViewDescriptor {
                format: Some(self.scene_format),
                ..Default::default()
            });
            let small = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("backdrop small"),
                size: wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.scene_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let small_view = small.create_view(&Default::default());
            self.textures = Some((cw, ch, copy, copy_view, small, small_view));
        }
        let Some((_, _, copy, copy_view, _, small_view)) = &self.textures else { return };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: scene,
                mip_level: 0,
                origin: wgpu::Origin3d { x: cx0, y: cy0, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: copy,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d { width: cw, height: ch, depth_or_array_layers: 1 },
        );
        // down: the copy (full size) to a quarter, spread over the four texels each small one covers
        let down = Params {
            texel: [1.0 / cw as f32, 1.0 / ch as f32],
            size: [w as f32, h as f32],
            radius: blur.radius,
            alpha: 1.0,
            spread: DOWN as f32 * 0.75,
            _pad: 0.0,
        };
        // up: the quarter back to full size, a wide tap each way, masked and faded
        let up = Params {
            texel: [1.0 / sw as f32, 1.0 / sh as f32],
            size: [w as f32, h as f32],
            radius: blur.radius,
            alpha: blur.alpha,
            spread: 1.5,
            _pad: 0.0,
        };
        queue.write_buffer(&self.params_down, 0, bytemuck::bytes_of(&down));
        queue.write_buffer(&self.params_up, 0, bytemuck::bytes_of(&up));
        let bind = |view: &wgpu::TextureView, params: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("backdrop blur"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: params.as_entire_binding() },
                ],
            })
        };
        let down_bind = bind(copy_view, &self.params_down);
        let up_bind = bind(small_view, &self.params_up);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop down"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: small_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.down);
            pass.set_bind_group(0, &down_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop up"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(x0 as f32, y0 as f32, w as f32, h as f32, 0.0, 1.0);
            pass.set_scissor_rect(x0, y0, w, h);
            pass.set_pipeline(&self.up);
            pass.set_bind_group(0, &up_bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
