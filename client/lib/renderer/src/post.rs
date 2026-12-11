//! mK: the Looks pass (Settings › Graphics › Looks). While bloom or colour grading is on, the world is drawn into
//! an offscreen frame and resolved to the screen through `shaders/post.wgsl`: the bright parts blurred at a quarter
//! of the size and screened back over (bloom), a mild tone curve, saturation and warmth (grading) and an optional
//! vignette. With both off nothing is allocated and the world draws straight to the screen as before.

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct PostUniform {
    texel: [f32; 2],
    dir: [f32; 2],
    bloom: f32,
    threshold: f32,
    grade: f32,
    vignette: f32,
    saturation: f32,
    contrast: f32,
    warmth: f32,
    _pad: f32,
}

/// What a bloom and a grade level do (0 off, 1 Low, 2 High)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostParams {
    pub bloom: f32,
    pub threshold: f32,
    /// blur passes over the quarter frame (each one across and down)
    pub blur_passes: u32,
    pub grade: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub vignette: f32,
}

pub fn post_params(bloom: u8, grade: u8) -> PostParams {
    let (bloom_amount, threshold, blur_passes) = match bloom {
        0 => (0.0, 1.0, 0),
        1 => (0.35, 0.72, 1),
        _ => (0.6, 0.62, 2),
    };
    let (grade_amount, contrast, saturation, warmth, vignette) = match grade {
        0 => (0.0, 0.0, 1.0, 0.0, 0.0),
        1 => (1.0, 0.25, 1.12, 0.015, 0.0),
        _ => (1.0, 0.35, 1.2, 0.025, 0.35),
    };
    PostParams {
        bloom: bloom_amount,
        threshold,
        blur_passes,
        grade: grade_amount,
        contrast,
        saturation,
        warmth,
        vignette,
    }
}

/// The quarter frame bloom blurs at (at least one pixel)
pub fn bloom_size(width: u32, height: u32) -> (u32, u32) {
    ((width / 4).max(1), (height / 4).max(1))
}

struct Target {
    width: u32,
    height: u32,
    scene: wgpu::Texture,
    scene_view: wgpu::TextureView,
    bright: wgpu::BindGroup,
    blur_across: wgpu::BindGroup,
    blur_down: wgpu::BindGroup,
    composite: wgpu::BindGroup,
    view_a: wgpu::TextureView,
    view_b: wgpu::TextureView,
}

pub struct PostPass {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    bright: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    /// one a pass, since every pass of a frame is in the same submission: bright, across, down, composite
    uniforms: [wgpu::Buffer; 4],
    /// the screen's format: the offscreen frame has it (read and drawn through `format`), so the frosted panel and
    /// HD water can copy out of it as they copy out of the screen
    surface_format: wgpu::TextureFormat,
    format: wgpu::TextureFormat,
    target: Option<Target>,
    bloom: u8,
    grade: u8,
    /// hf: the world draws smaller than the screen
    scaled: bool,
}

impl PostPass {
    /// `surface_format`: the screen's; the passes draw through its non-sRGB view, as the scene does
    pub fn new(device: &wgpu::Device, surface_format: wgpu::TextureFormat) -> Self {
        let format = surface_format.remove_srgb_suffix();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                texture(0),
                texture(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[&layout],
            immediate_size: 0,
        });
        let pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let uniform = || {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("post"),
                size: std::mem::size_of::<PostUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            bright: pipeline("fs_bright"),
            blur: pipeline("fs_blur"),
            composite: pipeline("fs_composite"),
            layout,
            sampler,
            uniforms: [uniform(), uniform(), uniform(), uniform()],
            surface_format,
            format,
            target: None,
            bloom: 0,
            grade: 0,
            scaled: false,
        }
    }

    /// Bloom and grading levels (0 off, 1 Low, 2 High); both off frees the offscreen frame
    pub fn set_levels(&mut self, bloom: u8, grade: u8) {
        self.bloom = bloom.min(2);
        self.grade = grade.min(2);
        if !self.is_active() {
            self.target = None;
        }
    }

    /// hf: the world draws smaller than the screen (Render resolution): it goes through the offscreen frame, made at
    /// the world's size, and the resolve scales it up (bloom and grading off: a plain bilinear copy)
    pub fn set_scaled(&mut self, scaled: bool) {
        if scaled != self.scaled {
            self.scaled = scaled;
            if !self.is_active() {
                self.target = None;
            }
        }
    }

    pub fn is_active(&self) -> bool {
        self.bloom > 0 || self.grade > 0 || self.scaled
    }

    /// The offscreen frame the world draws into this frame (made or remade for the size), and its texture
    pub fn frame(&mut self, device: &wgpu::Device, width: u32, height: u32) -> (wgpu::TextureView, wgpu::Texture) {
        if self.target.as_ref().is_none_or(|t| t.width != width || t.height != height) {
            self.target = Some(self.make_target(device, width, height));
        }
        let t = self.target.as_ref().expect("made above");
        (t.scene_view.clone(), t.scene.clone())
    }

    fn make_target(&self, device: &wgpu::Device, width: u32, height: u32) -> Target {
        let view_formats = [self.format];
        let texture = |label, w, h, format, extra| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | extra,
                view_formats: if format == self.format { &[] } else { &view_formats },
            })
        };
        // COPY_SRC: HD water and the frosted panel copy the finished world out of it
        let scene = texture("post_scene", width, height, self.surface_format, wgpu::TextureUsages::COPY_SRC);
        let (bw, bh) = bloom_size(width, height);
        let a = texture("post_bloom_a", bw, bh, self.format, wgpu::TextureUsages::empty());
        let b = texture("post_bloom_b", bw, bh, self.format, wgpu::TextureUsages::empty());
        let scene_view =
            scene.create_view(&wgpu::TextureViewDescriptor { format: Some(self.format), ..Default::default() });
        let view_a = a.create_view(&Default::default());
        let view_b = b.create_view(&Default::default());
        let group = |source: &wgpu::TextureView, bloom: &wgpu::TextureView, uniform: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(bloom) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry { binding: 3, resource: uniform.as_entire_binding() },
                ],
            })
        };
        // the unused second texture is never the pass's own target
        Target {
            width,
            height,
            bright: group(&scene_view, &view_b, &self.uniforms[0]),
            blur_across: group(&view_a, &scene_view, &self.uniforms[1]),
            blur_down: group(&view_b, &scene_view, &self.uniforms[2]),
            composite: group(&scene_view, &view_a, &self.uniforms[3]),
            scene,
            scene_view,
            view_a,
            view_b,
        }
    }

    /// The offscreen frame to `output`: bloom, grading and vignette as set
    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder, queue: &wgpu::Queue, output: &wgpu::TextureView) {
        let Some(t) = &self.target else {
            return;
        };
        let p = post_params(self.bloom, self.grade);
        let (bw, bh) = bloom_size(t.width, t.height);
        let base = PostUniform {
            bloom: p.bloom,
            threshold: p.threshold,
            grade: p.grade,
            vignette: p.vignette,
            saturation: p.saturation,
            contrast: p.contrast,
            warmth: p.warmth,
            ..Default::default()
        };
        let quarter = [1.0 / bw as f32, 1.0 / bh as f32];
        let write = |i: usize, u: PostUniform| queue.write_buffer(&self.uniforms[i], 0, bytemuck::bytes_of(&u));
        write(0, PostUniform { texel: [1.0 / t.width as f32, 1.0 / t.height as f32], ..base });
        write(1, PostUniform { texel: quarter, dir: [1.0, 0.0], ..base });
        write(2, PostUniform { texel: quarter, dir: [0.0, 1.0], ..base });
        write(3, base);

        let pass = |encoder: &mut wgpu::CommandEncoder,
                    view: &wgpu::TextureView,
                    pipeline: &wgpu::RenderPipeline,
                    group: &wgpu::BindGroup| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        if p.bloom > 0.0 {
            pass(encoder, &t.view_a, &self.bright, &t.bright);
            for _ in 0..p.blur_passes {
                pass(encoder, &t.view_b, &self.blur, &t.blur_across);
                pass(encoder, &t.view_a, &self.blur, &t.blur_down);
            }
        }
        pass(encoder, output, &self.composite, &t.composite);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_nothing_and_high_is_more_than_low() {
        let off = post_params(0, 0);
        assert_eq!((off.bloom, off.grade, off.vignette, off.blur_passes), (0.0, 0.0, 0.0, 0));
        let (low, high) = (post_params(1, 1), post_params(2, 2));
        assert!(high.bloom > low.bloom && high.threshold < low.threshold);
        assert!(high.saturation > low.saturation && high.contrast > low.contrast);
        assert_eq!(low.vignette, 0.0, "the vignette is High's only");
        assert!(high.vignette > 0.0);
    }

    #[test]
    fn bloom_is_a_quarter_and_never_empty() {
        assert_eq!(bloom_size(2532, 1170), (633, 292));
        assert_eq!(bloom_size(3, 2), (1, 1));
    }

    #[test]
    fn both_off_frees_the_frame() {
        let (device, _) = crate::test_support::device();
        let mut post = PostPass::new(&device, wgpu::TextureFormat::Bgra8UnormSrgb);
        assert!(!post.is_active());
        post.set_levels(1, 0);
        assert!(post.is_active());
        let _ = post.frame(&device, 64, 32);
        assert!(post.target.is_some());
        post.set_levels(0, 0);
        assert!(post.target.is_none());
    }

    /// hf: Render resolution below native goes through the frame (a plain copy up) and frees it when back
    #[test]
    fn a_scaled_world_uses_the_frame_without_effects() {
        let (device, _) = crate::test_support::device();
        let mut post = PostPass::new(&device, wgpu::TextureFormat::Bgra8UnormSrgb);
        post.set_scaled(true);
        assert!(post.is_active());
        let _ = post.frame(&device, 48, 24);
        assert_eq!(post.target.as_ref().map(|t| (t.width, t.height)), Some((48, 24)));
        assert_eq!(post_params(0, 0).blur_passes, 0, "no bloom pass at Looks Off");
        post.set_scaled(false);
        assert!(post.target.is_none());
    }
}
