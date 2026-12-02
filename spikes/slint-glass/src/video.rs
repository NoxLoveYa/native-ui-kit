//! The wgpu side: four plane textures, the NV12 -> RGBA pass, the output texture Slint samples, the colour read-back.
//! wgpu is used only through `slint::wgpu_30::wgpu`.

use nv12_source::{nv12_to_rgb_rows_wgsl, PairFrame, PATCHES};
use slint::wgpu_30::wgpu;

/// Persistent mapped staging ring for `--upload staging`: N buffers (MAP_WRITE | COPY_SRC), each holding the four planes with
/// 256-byte-aligned rows. A slot is mapped (ready) or in flight; when the next slot is not ready the upload falls back to
/// `queue.write_texture` for that frame (`fallbacks` counts it).
struct Staging {
    slots: Vec<StagingSlot>,
    next: usize,
    /// byte offset of each plane inside a slot, and the padded bytes per row of each plane
    offsets: [u64; 4],
    strides: [u32; 4],
    pub fallbacks: u32,
    pub uploads: u32,
}

struct StagingSlot {
    buffer: wgpu::Buffer,
    ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

pub const DEFAULT_RING: usize = 4;

fn align(v: u32, a: u32) -> u32 {
    (v + a - 1) / a * a
}

impl Staging {
    fn new(device: &wgpu::Device, w: u32, h: u32, ring: usize) -> Self {
        let dims = [(w, h, 1u32), (w / 2, h / 2, 2), (w, h, 1), (w / 2, h / 2, 2)];
        let mut offsets = [0u64; 4];
        let mut strides = [0u32; 4];
        let mut total = 0u64;
        for (i, (pw, ph, bpp)) in dims.iter().enumerate() {
            let stride = align(pw * bpp, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
            strides[i] = stride;
            offsets[i] = total;
            total += align((stride * ph) as u32, 512) as u64;
        }
        let slots = (0..ring)
            .map(|_| StagingSlot {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("nv12-staging"),
                    size: total,
                    usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: true,
                }),
                ready: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            })
            .collect();
        Staging { slots, next: 0, offsets, strides, fallbacks: 0, uploads: 0 }
    }
}

pub struct Gpu {
    /// `--poll`: `device.poll(Poll)` before every upload.
    pub poll: bool,
    staging: Option<std::cell::RefCell<Staging>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    /// y0, uv0, y1, uv1
    planes: [wgpu::Texture; 4],
    bind_group: wgpu::BindGroup,
    pub output: wgpu::Texture,
    output_view: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub struct SplitState {
    pub pair: bool,
    pub pos: f32,
    pub horizontal: bool,
}

impl SplitState {
    fn uniform(&self) -> [f32; 4] {
        [self.pair as u32 as f32, self.pos, self.horizontal as u32 as f32, 0.0]
    }
}

fn plane(device: &wgpu::Device, label: &str, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn color_target(device: &wgpu::Device, w: u32, h: u32, copy_src: bool) -> wgpu::Texture {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    if copy_src {
        usage |= wgpu::TextureUsages::COPY_SRC;
    }
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("nv12-output"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage,
        view_formats: &[],
    })
}

impl Gpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32, staging: Option<usize>) -> Self {
        let rows = nv12_to_rgb_rows_wgsl();
        let src = include_str!("nv12.wgsl")
            .replace("{{ROW0}}", &rows[0])
            .replace("{{ROW1}}", &rows[1])
            .replace("{{ROW2}}", &rows[2]);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("nv12"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Owned(src)),
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nv12-bgl"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                tex_entry(2),
                tex_entry(3),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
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
            label: Some("nv12-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("nv12"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nv12-samp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("nv12-params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (r8, rg8) = (wgpu::TextureFormat::R8Unorm, wgpu::TextureFormat::Rg8Unorm);
        let planes = [
            plane(device, "y0", width, height, r8),
            plane(device, "uv0", width / 2, height / 2, rg8),
            plane(device, "y1", width, height, r8),
            plane(device, "uv1", width / 2, height / 2, rg8),
        ];
        let views: Vec<wgpu::TextureView> = planes.iter().map(|t| t.create_view(&Default::default())).collect();
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("nv12-bg"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[2]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&views[3]) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 5, resource: uniform.as_entire_binding() },
            ],
        });
        // COPY_SRC: the lens compositor copies `clean` -> `shown`, and the dump command reads it back
        let output = color_target(device, width, height, true);
        let output_view = output.create_view(&Default::default());
        Gpu {
            poll: false,
            staging: staging.map(|n| std::cell::RefCell::new(Staging::new(device, width, height, n))),
            device: device.clone(),
            queue: queue.clone(),
            pipeline,
            uniform,
            planes,
            bind_group,
            output,
            output_view,
            width,
            height,
        }
    }

    fn write_plane(&self, i: usize, data: &[u8], w: u32, h: u32) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.planes[i],
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * if i % 2 == 0 { 1 } else { 2 }), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    /// Uploads the pictures of a pair frame. With `pair` both go up (before -> planes 0/1, after -> planes 2/3);
    /// otherwise only "after" goes up, into planes 0/1 (what the engine's output stage would send).
    pub fn upload(&self, f: &PairFrame, pair: bool) {
        if self.poll {
            let _ = self.device.poll(wgpu::PollType::Poll);
        }
        if self.staging.is_some() && self.upload_staged(f, pair) {
            return;
        }
        let (w, h) = (self.width, self.height);
        if pair {
            self.write_plane(0, &f.before.y, w, h);
            self.write_plane(1, &f.before.uv, w / 2, h / 2);
            self.write_plane(2, &f.after.y, w, h);
            self.write_plane(3, &f.after.uv, w / 2, h / 2);
        } else {
            self.write_plane(0, &f.after.y, w, h);
            self.write_plane(1, &f.after.uv, w / 2, h / 2);
        }
    }

    /// `--upload staging`: memcpy the planes into the next mapped slot, unmap, `copy_buffer_to_texture` x4, submit, then map the
    /// slot again (the callback marks it ready once the GPU is done with it). Returns false when no slot was ready (caller falls
    /// back to `write_texture`).
    fn upload_staged(&self, f: &PairFrame, pair: bool) -> bool {
        use std::sync::atomic::Ordering;
        let (w, h) = (self.width, self.height);
        let mut st = self.staging.as_ref().expect("staging").borrow_mut();
        let _ = self.device.poll(wgpu::PollType::Poll);
        let idx = st.next;
        if !st.slots[idx].ready.load(Ordering::Acquire) {
            st.fallbacks += 1;
            return false;
        }
        st.next = (idx + 1) % st.slots.len();
        st.uploads += 1;
        let srcs: Vec<(usize, &[u8], u32, u32, u32)> = if pair {
            vec![
                (0, &f.before.y[..], w, h, 1),
                (1, &f.before.uv[..], w / 2, h / 2, 2),
                (2, &f.after.y[..], w, h, 1),
                (3, &f.after.uv[..], w / 2, h / 2, 2),
            ]
        } else {
            vec![(0, &f.after.y[..], w, h, 1), (1, &f.after.uv[..], w / 2, h / 2, 2)]
        };
        let (offsets, strides) = (st.offsets, st.strides);
        let slot = &st.slots[idx];
        {
            let mut view = slot.buffer.slice(..).get_mapped_range_mut().expect("mapped range");
            for (i, data, pw, ph, bpp) in &srcs {
                let (stride, row, off) = (strides[*i] as usize, (pw * bpp) as usize, offsets[*i] as usize);
                for r in 0..*ph as usize {
                    view.slice(off + r * stride..off + r * stride + row).copy_from_slice(&data[r * row..(r + 1) * row]);
                }
            }
        }
        slot.buffer.unmap();
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("nv12-copy") });
        for (i, _, pw, ph, _) in &srcs {
            enc.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: &slot.buffer,
                    layout: wgpu::TexelCopyBufferLayout { offset: offsets[*i], bytes_per_row: Some(strides[*i]), rows_per_image: Some(*ph) },
                },
                wgpu::TexelCopyTextureInfo { texture: &self.planes[*i], mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::Extent3d { width: *pw, height: *ph, depth_or_array_layers: 1 },
            );
        }
        self.queue.submit(Some(enc.finish()));
        slot.ready.store(false, Ordering::Release);
        let ready = slot.ready.clone();
        slot.buffer.slice(..).map_async(wgpu::MapMode::Write, move |r| {
            if r.is_ok() {
                ready.store(true, Ordering::Release);
            }
        });
        true
    }

    /// `(uploads through the staging ring, fallbacks to write_texture)`.
    pub fn staging_counts(&self) -> Option<(u32, u32)> {
        self.staging.as_ref().map(|s| {
            let s = s.borrow();
            (s.uploads, s.fallbacks)
        })
    }

    fn encode(&self, target: &wgpu::TextureView, state: SplitState) -> wgpu::CommandBuffer {
        self.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&state.uniform()));
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("nv12-enc") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("nv12-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.finish()
    }

    /// Draws the pass into the output texture and submits.
    pub fn draw(&self, state: SplitState) {
        let cb = self.encode(&self.output_view, state);
        self.queue.submit(Some(cb));
    }

    /// Renders one configuration into a scratch texture and reads the four patches back (mean of 16x16 around each centre).
    fn read_patches(&self, state: SplitState, layout: &nv12_source::Layout) -> Vec<[f64; 3]> {
        let (w, h) = (self.width, self.height);
        let scratch = color_target(&self.device, w, h, true);
        let view = scratch.create_view(&Default::default());
        let bpr = (w * 4 + 255) / 256 * 256;
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (bpr * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let cb = self.encode(&view, state);
        let mut copy = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback-enc") });
        copy.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &scratch, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([cb, copy.finish()]);
        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("map callback").expect("map");
        let data = slice.get_mapped_range().expect("mapped range");
        let mut out = Vec::new();
        for i in 0..PATCHES.len() {
            let (cx, cy) = layout.patch_center(i);
            let mut sum = [0.0f64; 3];
            let mut n = 0.0;
            for y in cy - 8..cy + 8 {
                for x in cx - 8..cx + 8 {
                    let o = y * bpr as usize + x * 4;
                    for c in 0..3 {
                        sum[c] += data[o + c] as f64;
                    }
                    n += 1.0;
                }
            }
            out.push([sum[0] / n, sum[1] / n, sum[2] / n]);
        }
        drop(data);
        staging.unmap();
        out
    }

    /// The colour check: prints the four patches read back from the output pass against the references. Returns true when all
    /// channels are within +-2.
    pub fn colour_check(&self, compare: bool, layout: &nv12_source::Layout) -> bool {
        let mut ok = true;
        let runs: Vec<(&str, SplitState)> = if compare {
            vec![
                ("before", SplitState { pair: true, pos: 1.0, horizontal: false }),
                ("after", SplitState { pair: true, pos: 0.0, horizontal: false }),
            ]
        } else {
            vec![("after", SplitState { pair: false, pos: 0.0, horizontal: false })]
        };
        for (name, st) in runs {
            let got = self.read_patches(st, layout);
            for (p, g) in PATCHES.iter().zip(got.iter()) {
                let want = if name == "before" { p.reference_before() } else { p.reference_after() };
                let d = max_delta(g, &want);
                if d > 2.0 {
                    ok = false;
                }
                println!(
                    "colour {name:6} {:5}: got ({:6.1},{:6.1},{:6.1}) ref ({:3},{:3},{:3}) max|d|={d:.1}{}",
                    p.name, g[0], g[1], g[2], want[0], want[1], want[2],
                    if d <= 2.0 { "" } else { "  FAIL" }
                );
            }
        }
        println!("colour check: {}", if ok { "PASS (all within +-2)" } else { "FAIL" });
        ok
    }
}

fn max_delta(got: &[f64; 3], want: &[u8; 3]) -> f64 {
    (0..3).map(|c| (got[c] - want[c] as f64).abs()).fold(0.0, f64::max)
}


/// Pattern texture for `--scene lens-test`: Rgba8Unorm, uploaded once, usable as `clean` (TEXTURE_BINDING | COPY_SRC).
pub fn pattern_texture(device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32, rgba: &[u8]) -> wgpu::Texture {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lens-test-clean"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    tex
}

/// Reads a COPY_SRC Rgba8Unorm texture back and writes `RGBA <w> <h>\n` + tight pixels (glass-check turns it into a PNG).
pub fn dump_texture(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture, path: &str) -> Result<(u32, u32), String> {
    let (w, h) = (tex.width(), tex.height());
    let bpr = (w * 4 + 255) / 256 * 256;
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("dump"),
        size: (bpr * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dump-enc") });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &staging, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit(Some(enc.finish()));
    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    rx.recv().map_err(|e| e.to_string())?.map_err(|e| format!("{e:?}"))?;
    let data = slice.get_mapped_range().map_err(|e| format!("{e:?}"))?;
    let mut out = format!("RGBA {w} {h}\n").into_bytes();
    for y in 0..h as usize {
        out.extend_from_slice(&data[y * bpr as usize..y * bpr as usize + (w * 4) as usize]);
    }
    drop(data);
    staging.unmap();
    std::fs::write(path, out).map_err(|e| e.to_string())?;
    Ok((w, h))
}
