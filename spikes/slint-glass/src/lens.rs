//! The lens pass (design doc 1.6), `nuk-glass` style: `clean` -> `shown`.
//! Encoder order (requirement 3, code check for G3b-iv): (1) blit clean -> shown, (2) per lens: blur its footprint from the
//! clean texture into the scratch (x into A at half resolution, y into B), (3) per lens: the lens pass reads ONLY the blurred
//! scratch B and draws on `shown`. wgpu is used only through `slint::wgpu_30::wgpu`.

use slint::wgpu_30::wgpu;

pub const MAX_LENSES: usize = 8;

/// One lens as the shader sees it (all vec4, 192 bytes). Lengths are texture pixels.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LensU {
    pub rect: [f32; 4],
    pub shape: [f32; 4],
    pub misc: [f32; 4],
    pub tint: [f32; 4],
    pub sheen: [f32; 4],
    pub spec2: [f32; 4],
    pub rim_in: [f32; 4],
    pub rim_mid: [f32; 4],
    pub rim_end: [f32; 4],
    pub rim_out: [f32; 4],
    pub spec_col: [f32; 4],
    pub foot: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GlobalsU {
    tex: [f32; 4],
    info: [u32; 4],
    lenses: [LensU; MAX_LENSES],
}

/// Stage shown on `shown`: 0 final, 1 clean (no lens pass), 2 blur (scratch, not displaced), 3 lens (displaced scratch only).
pub const STAGE_FINAL: u32 = 0;
pub const STAGE_CLEAN: u32 = 1;
pub const STAGE_BLUR: u32 = 2;
pub const STAGE_LENS: u32 = 3;

pub fn stage_from_name(s: &str) -> Option<u32> {
    match s {
        "final" => Some(STAGE_FINAL),
        "clean" => Some(STAGE_CLEAN),
        "blur" => Some(STAGE_BLUR),
        "lens" => Some(STAGE_LENS),
        _ => None,
    }
}

/// GPU time of one lens encode (timestamp queries), microseconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct GpuSample {
    pub blit_us: f64,
    pub lenses_us: f64,
    pub lens_count: u32,
}

const MAX_PASSES: usize = 1 + 3 * MAX_LENSES;
const SLOTS: usize = 3;

struct Slot {
    buf: wgpu::Buffer,
    ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    busy: bool,
    passes: usize,
    lens_count: u32,
}

pub struct LensCompositor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub shown: wgpu::Texture,
    shown_view: wgpu::TextureView,
    scratch_a_view: wgpu::TextureView,
    scratch_b_view: wgpu::TextureView,
    bg_clean: wgpu::BindGroup,
    bg_a: wgpu::BindGroup,
    bg_b: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    p_blit: wgpu::RenderPipeline,
    p_blur_h: wgpu::RenderPipeline,
    p_blur_v: wgpu::RenderPipeline,
    p_lens: wgpu::RenderPipeline,
    pub width: u32,
    pub height: u32,
    // GPU timing
    qs: Option<wgpu::QuerySet>,
    resolve: Option<wgpu::Buffer>,
    slots: Vec<Slot>,
    next_slot: usize,
    period_ns: f64,
    pub samples: Vec<GpuSample>,
    pub max_margin: f32,
}


fn begin_pass<'e>(
    enc: &'e mut wgpu::CommandEncoder,
    label: &'static str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    tsw: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'e> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store }, depth_slice: None })],
        depth_stencil_attachment: None,
        timestamp_writes: tsw,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
fn rt_texture(device: &wgpu::Device, label: &str, w: u32, h: u32, copy_src: bool) -> wgpu::Texture {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    if copy_src {
        usage |= wgpu::TextureUsages::COPY_SRC;
    }
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage,
        view_formats: &[],
    })
}

impl LensCompositor {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, clean: &wgpu::Texture) -> Self {
        let (w, h) = (clean.width(), clean.height());
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lens"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!("lens.wgsl"))),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lens-bgl"),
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
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lens-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let mk = |label: &str, vs: &str, fs: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vs), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let p_blit = mk("lens-blit", "vs_full", "fs_blit", None);
        let p_blur_h = mk("lens-blur-h", "vs_full", "fs_blur_h", None);
        let p_blur_v = mk("lens-blur-v", "vs_full", "fs_blur_v", None);
        let p_lens = mk("lens", "vs_quad", "fs_lens", Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));

        let shown = rt_texture(device, "lens-shown", w, h, true);
        let shown_view = shown.create_view(&Default::default());
        let a = rt_texture(device, "lens-scratch-a", w / 2, h / 2, false);
        let b = rt_texture(device, "lens-scratch-b", w / 2, h / 2, false);
        let (a_view, b_view) = (a.create_view(&Default::default()), b.create_view(&Default::default()));
        let clean_view = clean.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lens-samp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lens-globals"),
            size: std::mem::size_of::<GlobalsU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = |view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lens-bg"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
                ],
            })
        };
        let (bg_clean, bg_a, bg_b) = (bg(&clean_view), bg(&a_view), bg(&b_view));

        let timestamps = device.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let (qs, resolve, slots) = if timestamps {
            let qs = device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("lens-ts"), ty: wgpu::QueryType::Timestamp, count: (MAX_PASSES * 2) as u32 });
            let resolve = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lens-ts-resolve"),
                size: (MAX_PASSES * 2 * 8) as u64,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let slots = (0..SLOTS)
                .map(|_| Slot {
                    buf: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("lens-ts-read"),
                        size: (MAX_PASSES * 2 * 8) as u64,
                        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    ready: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                    busy: false,
                    passes: 0,
                    lens_count: 0,
                })
                .collect();
            (Some(qs), Some(resolve), slots)
        } else {
            (None, None, Vec::new())
        };
        LensCompositor {
            device: device.clone(),
            queue: queue.clone(),
            shown,
            shown_view,
            scratch_a_view: a_view,
            scratch_b_view: b_view,
            bg_clean,
            bg_a,
            bg_b,
            uniform,
            p_blit,
            p_blur_h,
            p_blur_v,
            p_lens,
            width: w,
            height: h,
            qs,
            resolve,
            slots,
            next_slot: 0,
            period_ns: queue.get_timestamp_period() as f64,
            samples: Vec::new(),
            max_margin: 0.0,
        }
    }

    pub fn has_timestamps(&self) -> bool {
        self.qs.is_some()
    }

    /// Collects finished timestamp read-backs from earlier frames.
    fn harvest(&mut self) {
        if self.slots.is_empty() {
            return;
        }
        let _ = self.device.poll(wgpu::PollType::Poll);
        for s in self.slots.iter_mut() {
            if s.busy && s.ready.load(std::sync::atomic::Ordering::Acquire) {
                {
                    let view = s.buf.slice(..(s.passes * 2 * 8) as u64).get_mapped_range().expect("mapped range");
                    let q: Vec<u64> = view.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
                    let dur = |i: usize| q[2 * i + 1].saturating_sub(q[2 * i]) as f64 * self.period_ns / 1000.0;
                    let blit_us = dur(0);
                    let lenses_us: f64 = (1..s.passes).map(dur).sum();
                    self.samples.push(GpuSample { blit_us, lenses_us, lens_count: s.lens_count });
                }
                s.buf.unmap();
                s.busy = false;
                s.ready.store(false, std::sync::atomic::Ordering::Release);
            }
        }
    }

    /// Footprint of a lens: its rect plus bevel depth, 3 sigma of blur and the shadow, in texture px, clamped to the texture.
    pub fn footprint(&self, rect: [f32; 4], depth: f32, sigma: f32, shadow: f32) -> [f32; 4] {
        let m = depth + 3.0 * sigma + shadow + 8.0;
        let x0 = (rect[0] - m).floor().max(0.0);
        let y0 = (rect[1] - m).floor().max(0.0);
        let x1 = (rect[0] + rect[2] + m).ceil().min(self.width as f32);
        let y1 = (rect[1] + rect[3] + m).ceil().min(self.height as f32);
        [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)]
    }

    /// Records and submits: copy clean -> shown, blur each footprint into the scratch, draw the lenses (unless `stage` is clean).
    pub fn encode_and_submit(&mut self, lenses: &[LensU], stage: u32) {
        self.harvest();
        let n = lenses.len().min(MAX_LENSES);
        let mut g = GlobalsU {
            tex: [self.width as f32, self.height as f32, 1.0 / self.width as f32, 1.0 / self.height as f32],
            info: [n as u32, 0, 0, 0],
            lenses: [LensU::default(); MAX_LENSES],
        };
        g.lenses[..n].copy_from_slice(&lenses[..n]);
        self.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&g));

        let run_lenses = stage != STAGE_CLEAN && n > 0;
        let passes = if run_lenses { 1 + 3 * n } else { 1 };
        let slot_idx = if self.qs.is_some() { Some(self.next_slot) } else { None };
        let use_ts = slot_idx.map(|i| !self.slots[i].busy).unwrap_or(false);
        if use_ts {
            self.next_slot = (self.next_slot + 1) % SLOTS;
        }
        let ts = |i: usize| -> Option<wgpu::RenderPassTimestampWrites<'_>> {
            if use_ts {
                self.qs.as_ref().map(|qs| wgpu::RenderPassTimestampWrites {
                    query_set: qs,
                    beginning_of_pass_write_index: Some((2 * i) as u32),
                    end_of_pass_write_index: Some((2 * i + 1) as u32),
                })
            } else {
                None
            }
        };
        let (w, h) = (self.width, self.height);
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("lens-enc") });
        let mut pass_no = 0usize;
        // (1) copy clean -> shown
        {
            let mut p = begin_pass(&mut enc, "lens-blit", &self.shown_view, wgpu::LoadOp::Clear(wgpu::Color::BLACK), ts(pass_no));
            pass_no += 1;
            p.set_pipeline(&self.p_blit);
            p.set_bind_group(0, &self.bg_clean, &[]);
            p.draw(0..3, 0..1);
        }
        if run_lenses {
            // (2) blur each footprint from the CLEAN texture into the scratch
            for i in 0..n {
                let f = lenses[i].foot;
                let sx = (f[0] / 2.0).floor().max(0.0) as u32;
                let sy = (f[1] / 2.0).floor().max(0.0) as u32;
                let ex = ((f[0] + f[2]) / 2.0).ceil().min((w / 2) as f32) as u32;
                let ey = ((f[1] + f[3]) / 2.0).ceil().min((h / 2) as f32) as u32;
                let (sw, sh) = (ex.saturating_sub(sx).max(1), ey.saturating_sub(sy).max(1));
                {
                    let mut p = begin_pass(&mut enc, "lens-blur-h", &self.scratch_a_view, wgpu::LoadOp::Load, ts(pass_no));
                    pass_no += 1;
                    p.set_pipeline(&self.p_blur_h);
                    p.set_bind_group(0, &self.bg_clean, &[]);
                    p.set_scissor_rect(sx, sy, sw, sh);
                    p.draw(0..3, i as u32..i as u32 + 1);
                }
                {
                    let mut p = begin_pass(&mut enc, "lens-blur-v", &self.scratch_b_view, wgpu::LoadOp::Load, ts(pass_no));
                    pass_no += 1;
                    p.set_pipeline(&self.p_blur_v);
                    p.set_bind_group(0, &self.bg_a, &[]);
                    p.set_scissor_rect(sx, sy, sw, sh);
                    p.draw(0..3, i as u32..i as u32 + 1);
                }
                // (3) the lens pass reads ONLY the blurred scratch B
                {
                    let mut p = begin_pass(&mut enc, "lens", &self.shown_view, wgpu::LoadOp::Load, ts(pass_no));
                    pass_no += 1;
                    p.set_pipeline(&self.p_lens);
                    p.set_bind_group(0, &self.bg_b, &[]);
                    p.draw(0..6, i as u32..i as u32 + 1);
                }
            }
        }
        debug_assert_eq!(pass_no, passes);
        if use_ts {
            let i = slot_idx.unwrap();
            let (qs, resolve) = (self.qs.as_ref().unwrap(), self.resolve.as_ref().unwrap());
            enc.resolve_query_set(qs, 0..(passes * 2) as u32, resolve, 0);
            enc.copy_buffer_to_buffer(resolve, 0, &self.slots[i].buf, 0, (passes * 2 * 8) as u64);
        }
        self.queue.submit(Some(enc.finish()));
        if use_ts {
            let s = &mut self.slots[slot_idx.unwrap()];
            s.busy = true;
            s.passes = passes;
            s.lens_count = if run_lenses { n as u32 } else { 0 };
            s.ready.store(false, std::sync::atomic::Ordering::Release);
            let ready = s.ready.clone();
            s.buf.slice(..(passes * 2 * 8) as u64).map_async(wgpu::MapMode::Read, move |r| {
                if r.is_ok() {
                    ready.store(true, std::sync::atomic::Ordering::Release);
                }
            });
        }
    }

    /// Moves the collected GPU samples out (the app stores them as it goes; `RenderingTeardown` can come after the summary print).
    pub fn take_samples(&mut self) -> Vec<GpuSample> {
        std::mem::take(&mut self.samples)
    }

    /// Waits for in-flight timestamp read-backs (end of run).
    pub fn finish_samples(&mut self) {
        for _ in 0..20 {
            self.harvest();
            if self.slots.iter().all(|s| !s.busy) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Bytes of GPU memory this compositor holds (shown + two half-res scratches), for the memory row.
    pub fn gpu_bytes(&self) -> u64 {
        let full = self.width as u64 * self.height as u64 * 4;
        full + 2 * (full / 4)
    }
}

#[cfg(test)]
mod tests {
    /// G3b-iv, the code check: the encoder runs copy -> blur (x, y) -> lens, and the lens pass binds only the blurred scratch.
    #[test]
    fn encoder_order_is_copy_blur_lens() {
        let src = include_str!("lens.rs");
        let at = |pat: &str| src.find(pat).unwrap_or_else(|| panic!("missing {pat}"));
        let blit = at("begin_pass(&mut enc, \"lens-blit\"");
        let bh = at("begin_pass(&mut enc, \"lens-blur-h\"");
        let bv = at("begin_pass(&mut enc, \"lens-blur-v\"");
        let lens = at("begin_pass(&mut enc, \"lens\",");
        assert!(blit < bh && bh < bv && bv < lens, "order copy, blur-h, blur-v, lens");
        // the lens pass body (up to its draw call) must bind the blurred scratch B, never the clean texture
        let body = &src[lens..lens + src[lens..].find("p.draw(0..6").unwrap()];
        assert!(body.contains("bg_b") && !body.contains("bg_clean") && !body.contains("bg_a"), "{body}");
        // the blur-h pass reads the clean texture and writes the half-res scratch A
        let body_h = &src[bh..bv];
        assert!(body_h.contains("bg_clean") && body_h.contains("scratch_a_view"));
    }
}
