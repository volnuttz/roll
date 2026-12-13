//! wgpu rendering of the dice tray inside egui's render pass.
//!
//! Each frame the app builds a [`TrayScene`] on the CPU (dice are small, so
//! transforming their vertices on the CPU is cheap) and hands it to egui as a
//! paint callback. The GPU resources live in egui-wgpu's callback resources.

use crate::shared::sim::geometry::{DieModel, Faces, all_label_texts, face_text};
use crate::shared::sim::physics::Placement;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use eframe::wgpu;
use rapier3d::glamx::{Mat4, Vec2, Vec3};
use std::collections::HashMap;

/// Half the visible floor height in world units; the width follows the aspect.
pub const HALF_Y: f32 = 6.0;
const FOV_Y_DEGREES: f32 = 35.0;
/// Must match the sample count egui renders with: `NativeOptions::multisampling`
/// on the desktop. eframe's web painter has no multisampling, so 1 there.
pub const MSAA_SAMPLES: u32 = if cfg!(target_arch = "wasm32") { 1 } else { 4 };
/// Must match `NativeOptions::depth_buffer` (24 bits, no stencil).
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

const CELL: usize = 128;
const ATLAS_COLS: usize = 8;
const ATLAS_MIPS: u32 = 5;

/// The floor area the camera sees, as half extents.
pub fn floor_half_extent(aspect: f32) -> Vec2 {
    Vec2::new(HALF_Y * aspect, HALF_Y)
}

fn view_proj(aspect: f32) -> Mat4 {
    let fov = FOV_Y_DEGREES.to_radians();
    let height = HALF_Y / (fov / 2.0).tan();
    let proj = Mat4::perspective_rh(fov, aspect, 1.0, height + 20.0);
    let view = Mat4::look_at_rh(Vec3::new(0.0, 0.0, height), Vec3::ZERO, Vec3::Y);
    proj * view
}

/// Where a point of the world lands in a tray of `size` points, measured from
/// its top left corner.
pub fn project(size: [f32; 2], world: Vec3) -> [f32; 2] {
    let clip = view_proj(size[0] / size[1].max(1.0)) * world.extend(1.0);
    let w = if clip.w.abs() < f32::EPSILON {
        1.0
    } else {
        clip.w
    };
    [
        f32::midpoint(clip.x / w, 1.0) * size[0],
        (1.0 - clip.y / w) / 2.0 * size[1],
    ]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    tint: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    dice_color: [f32; 4],
    ink_color: [f32; 4],
    tray_color: [f32; 4],
    light_dir: [f32; 4],
    viewport: [f32; 4],
}

// ── Glyph atlas ───────────────────────────────────────────────────────────────

/// Label texts rasterised into a single-channel texture with mipmaps.
pub struct GlyphAtlas {
    width: usize,
    height: usize,
    levels: Vec<Vec<u8>>,
    cells: HashMap<String, [f32; 4]>,
}

impl GlyphAtlas {
    pub fn new(font_bytes: &[u8]) -> Result<Self, ab_glyph::InvalidFont> {
        let font = FontRef::try_from_slice(font_bytes)?;
        let texts = all_label_texts();
        let rows = texts.len().div_ceil(ATLAS_COLS);
        let (width, height) = (ATLAS_COLS * CELL, rows.next_power_of_two() * CELL);
        let mut pixels = vec![0_u8; width * height];
        let mut cells = HashMap::new();
        for (i, text) in texts.iter().enumerate() {
            let (cx, cy) = ((i % ATLAS_COLS) * CELL, (i / ATLAS_COLS) * CELL);
            draw_text(&font, text, &mut pixels, width, cx, cy);
            #[expect(clippy::cast_precision_loss, reason = "atlas pixel sizes")]
            cells.insert(
                text.clone(),
                [
                    cx as f32 / width as f32,
                    cy as f32 / height as f32,
                    (cx + CELL) as f32 / width as f32,
                    (cy + CELL) as f32 / height as f32,
                ],
            );
        }
        let mut levels = vec![pixels];
        let (mut w, mut h) = (width, height);
        for _ in 1..ATLAS_MIPS {
            let prev = levels.last().map_or(&[][..], Vec::as_slice);
            let (nw, nh) = (w / 2, h / 2);
            let mut next = vec![0_u8; nw * nh];
            for y in 0..nh {
                for x in 0..nw {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| u32::from(prev[(y * 2 + dy) * w + x * 2 + dx]))
                        .sum();
                    next[y * nw + x] = u8::try_from(sum / 4).unwrap_or(u8::MAX);
                }
            }
            levels.push(next);
            (w, h) = (nw, nh);
        }
        Ok(Self {
            width,
            height,
            levels,
            cells,
        })
    }

    fn uv(&self, text: &str) -> [f32; 4] {
        self.cells.get(text).copied().unwrap_or([0.0; 4])
    }
}

/// Draw `text` centred in a cell, thickened a little so thin fonts read on dice.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "pixel coordinates inside a small glyph cell"
)]
fn draw_text(
    font: &FontRef<'_>,
    text: &str,
    pixels: &mut [u8],
    stride: usize,
    cx: usize,
    cy: usize,
) {
    const R: i32 = 3;
    let layout = |size: f32| {
        let scaled = font.as_scaled(PxScale::from(size));
        let mut x = 0.0;
        let mut prev = None;
        let mut glyphs = Vec::new();
        for ch in text.chars() {
            let id = font.glyph_id(ch);
            if let Some(p) = prev {
                x += scaled.kern(p, id);
            }
            glyphs.push(id.with_scale_and_position(size, point(x, scaled.ascent())));
            x += scaled.h_advance(id);
            prev = Some(id);
        }
        glyphs
    };
    let bounds = |glyphs: &[ab_glyph::Glyph]| {
        glyphs
            .iter()
            .filter_map(|g| font.outline_glyph(g.clone()))
            .map(|o| o.px_bounds())
            .fold(None, |acc: Option<ab_glyph::Rect>, r| {
                Some(match acc {
                    None => r,
                    Some(a) => ab_glyph::Rect {
                        min: point(a.min.x.min(r.min.x), a.min.y.min(r.min.y)),
                        max: point(a.max.x.max(r.max.x), a.max.y.max(r.max.y)),
                    },
                })
            })
    };
    let cell = CELL as f32;
    let probe = layout(100.0);
    let Some(b) = bounds(&probe) else { return };
    let fit = (cell * 0.66 / b.width()).min(cell * 0.56 / b.height());
    let glyphs = layout(100.0 * fit);
    let Some(b) = bounds(&glyphs) else { return };
    let ox = (cell - b.width()) / 2.0 - b.min.x;
    let oy = (cell - b.height()) / 2.0 - b.min.y;

    let mut cover = vec![0.0_f32; CELL * CELL];
    for g in glyphs {
        if let Some(outline) = font.outline_glyph(g) {
            let gb = outline.px_bounds();
            outline.draw(|x, y, c| {
                let px = (gb.min.x + ox) as i32 + x as i32;
                let py = (gb.min.y + oy) as i32 + y as i32;
                if (0..CELL as i32).contains(&px) && (0..CELL as i32).contains(&py) {
                    let i = py as usize * CELL + px as usize;
                    cover[i] = cover[i].max(c);
                }
            });
        }
    }
    // Thicken strokes: maximum over a small disc.
    for y in 0..CELL {
        for x in 0..CELL {
            let mut best = 0.0_f32;
            for dy in -R..=R {
                for dx in -R..=R {
                    if dx * dx + dy * dy > R * R {
                        continue;
                    }
                    let (sx, sy) = (x as i32 + dx, y as i32 + dy);
                    if (0..CELL as i32).contains(&sx) && (0..CELL as i32).contains(&sy) {
                        best = best.max(cover[sy as usize * CELL + sx as usize]);
                    }
                }
            }
            pixels[(cy + y) * stride + cx + x] = (best.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
}

// ── Scene ─────────────────────────────────────────────────────────────────────

/// One die to draw this frame.
pub struct DieDraw<'a> {
    pub model: &'a DieModel,
    pub values: &'a [u32],
    pub placement: Placement,
    pub scale: f32,
    /// 1.0 normally; lower for dice that do not count.
    pub tint: f32,
    /// How the numbers are printed (the tens die of a d100 differs).
    pub faces: Faces,
}

/// Colours of the tray, in sRGB 0..1.
#[derive(Clone, Copy)]
pub struct Palette {
    pub tray: [f32; 3],
    pub dice: [f32; 3],
    pub ink: [f32; 3],
}

/// Everything needed to draw the tray once.
pub struct TrayScene {
    vertices: Vec<Vertex>,
    felt: std::ops::Range<u32>,
    shadows: std::ops::Range<u32>,
    bodies: std::ops::Range<u32>,
    labels: std::ops::Range<u32>,
    size_points: [f32; 2],
    palette: Palette,
    corner_radius_points: f32,
}

impl TrayScene {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "vertex counts of a few dice fit in u32"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "one pass that builds every vertex buffer"
    )]
    pub fn new(
        dice: &[DieDraw<'_>],
        atlas: &GlyphAtlas,
        size_points: [f32; 2],
        palette: Palette,
        corner_radius_points: f32,
    ) -> Self {
        let mut vertices = Vec::new();
        let quad = |v: &mut Vec<Vertex>,
                    corners: [Vec3; 4],
                    normal: Vec3,
                    uvs: [[f32; 2]; 4],
                    tint: f32| {
            for i in [0, 1, 2, 0, 2, 3] {
                v.push(Vertex {
                    position: corners[i].to_array(),
                    normal: normal.to_array(),
                    uv: uvs[i],
                    tint,
                });
            }
        };

        // Felt covers the whole viewport.
        let start = 0;
        quad(
            &mut vertices,
            [
                Vec3::new(-1.0, -1.0, 0.0),
                Vec3::new(1.0, -1.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0),
                Vec3::new(-1.0, 1.0, 0.0),
            ],
            Vec3::Z,
            [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            1.0,
        );
        let felt = start..vertices.len() as u32;

        let start = vertices.len() as u32;
        for d in dice {
            let p = d.placement.position;
            let lift = (p.z / (d.scale * 6.0)).clamp(0.0, 1.0);
            let r = d.scale * (1.35 + lift * 0.8);
            let strength = (1.0 - lift).max(0.2) * d.tint.max(0.6);
            let c = Vec3::new(p.x, p.y, 0.002);
            quad(
                &mut vertices,
                [
                    c + Vec3::new(-r, -r, 0.0),
                    c + Vec3::new(r, -r, 0.0),
                    c + Vec3::new(r, r, 0.0),
                    c + Vec3::new(-r, r, 0.0),
                ],
                Vec3::Z,
                [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
                strength,
            );
        }
        let shadows = start..vertices.len() as u32;

        let start = vertices.len() as u32;
        for d in dice {
            let to_world = |v: Vec3| d.placement.rotation * (v * d.scale) + d.placement.position;
            for (face, n) in d.model.faces.iter().zip(&d.model.face_normals) {
                let normal = (d.placement.rotation * *n).to_array();
                for i in 1..face.len() - 1 {
                    for idx in [face[0], face[i], face[i + 1]] {
                        vertices.push(Vertex {
                            position: to_world(d.model.vertices[idx]).to_array(),
                            normal,
                            uv: [0.0; 2],
                            tint: d.tint,
                        });
                    }
                }
            }
        }
        let bodies = start..vertices.len() as u32;

        let start = vertices.len() as u32;
        for d in dice {
            for label in &d.model.labels {
                let value = d.values.get(label.owner).copied().unwrap_or(0);
                let [u0, v0, u1, v1] = atlas.uv(&face_text(d.model.sides, value, d.faces));
                let up = label.up * label.half_size;
                let right = label.up.cross(label.normal) * label.half_size;
                let c = label.center + label.normal * 0.01;
                let corners = [
                    c - right - up,
                    c + right - up,
                    c + right + up,
                    c - right + up,
                ]
                .map(|v| d.placement.rotation * (v * d.scale) + d.placement.position);
                let normal = d.placement.rotation * label.normal;
                quad(
                    &mut vertices,
                    corners,
                    normal,
                    [[u0, v1], [u1, v1], [u1, v0], [u0, v0]],
                    d.tint,
                );
            }
        }
        let labels = start..vertices.len() as u32;

        Self {
            vertices,
            felt,
            shadows,
            bodies,
            labels,
            size_points,
            palette,
            corner_radius_points,
        }
    }
}

// ── GPU resources ─────────────────────────────────────────────────────────────

struct TrayGpu {
    felt: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    body: wgpu::RenderPipeline,
    label: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    capacity: usize,
    srgb_target: bool,
}

/// Create pipelines and upload the glyph atlas. Call once at start-up.
#[expect(
    clippy::too_many_lines,
    reason = "wgpu pipeline setup is long and linear"
)]
pub fn install(render_state: &RenderState, atlas: &GlyphAtlas) {
    let device = &render_state.device;
    let queue = &render_state.queue;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("roll dice shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
    });

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("roll glyph atlas"),
        size: wgpu::Extent3d {
            width: u32::try_from(atlas.width).unwrap_or(1),
            height: u32::try_from(atlas.height).unwrap_or(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: ATLAS_MIPS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let (mut w, mut h) = (atlas.width, atlas.height);
    for (level, data) in atlas.levels.iter().enumerate() {
        let (w32, h32) = (u32::try_from(w).unwrap_or(1), u32::try_from(h).unwrap_or(1));
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: u32::try_from(level).unwrap_or(0),
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w32),
                rows_per_image: Some(h32),
            },
            wgpu::Extent3d {
                width: w32,
                height: h32,
                depth_or_array_layers: 1,
            },
        );
        (w, h) = (w / 2, h / 2);
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("roll glyph sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    });

    let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("roll uniforms"),
        size: std::mem::size_of::<Uniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("roll bind group layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("roll bind group"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("roll pipeline layout"),
        bind_group_layouts: &[&layout],
        push_constant_ranges: &[],
    });

    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32],
    };
    let format = render_state.target_format;
    let pipeline = |label: &str, vs: &str, fs: &str, blend: bool, depth_write: bool, compare| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(vs),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: std::slice::from_ref(&vertex_layout),
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: depth_write,
                depth_compare: compare,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fs),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        })
    };
    let resources = TrayGpu {
        felt: pipeline(
            "roll felt",
            "vs_screen",
            "fs_felt",
            true,
            false,
            wgpu::CompareFunction::Always,
        ),
        shadow: pipeline(
            "roll shadow",
            "vs_world",
            "fs_shadow",
            true,
            false,
            wgpu::CompareFunction::Always,
        ),
        body: pipeline(
            "roll body",
            "vs_world",
            "fs_body",
            false,
            true,
            wgpu::CompareFunction::Less,
        ),
        label: pipeline(
            "roll label",
            "vs_world",
            "fs_label",
            true,
            false,
            wgpu::CompareFunction::LessEqual,
        ),
        vertices: vertex_buffer(device, 4096),
        capacity: 4096,
        uniforms,
        bind_group,
        srgb_target: format.is_srgb(),
    };
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(resources);
}

fn vertex_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("roll vertices"),
        size: (capacity * std::mem::size_of::<Vertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn to_linear(c: [f32; 3], srgb_target: bool) -> [f32; 4] {
    let f = |x: f32| {
        if !srgb_target {
            x
        } else if x <= 0.040_45 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    [f(c[0]), f(c[1]), f(c[2]), 1.0]
}

impl CallbackTrait for TrayScene {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = resources.get_mut::<TrayGpu>() else {
            return Vec::new();
        };
        if self.vertices.len() > gpu.capacity {
            gpu.capacity = self.vertices.len().next_power_of_two();
            gpu.vertices = vertex_buffer(device, gpu.capacity);
        }
        queue.write_buffer(&gpu.vertices, 0, bytemuck::cast_slice(&self.vertices));
        let light = Vec3::new(-0.45, 0.55, 1.0).normalize();
        let uniforms = Uniforms {
            view_proj: view_proj(self.size_points[0] / self.size_points[1].max(1.0))
                .to_cols_array_2d(),
            dice_color: to_linear(self.palette.dice, gpu.srgb_target),
            ink_color: to_linear(self.palette.ink, gpu.srgb_target),
            tray_color: to_linear(self.palette.tray, gpu.srgb_target),
            light_dir: [light.x, light.y, light.z, 0.0],
            viewport: [
                self.size_points[0] * screen.pixels_per_point,
                self.size_points[1] * screen.pixels_per_point,
                self.corner_radius_points * screen.pixels_per_point,
                0.0,
            ],
        };
        queue.write_buffer(&gpu.uniforms, 0, bytemuck::bytes_of(&uniforms));
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(gpu) = resources.get::<TrayGpu>() else {
            return;
        };
        pass.set_bind_group(0, &gpu.bind_group, &[]);
        pass.set_vertex_buffer(0, gpu.vertices.slice(..));
        for (pipeline, range) in [
            (&gpu.felt, &self.felt),
            (&gpu.shadow, &self.shadows),
            (&gpu.body, &self.bodies),
            (&gpu.label, &self.labels),
        ] {
            if !range.is_empty() {
                pass.set_pipeline(pipeline);
                pass.draw(range.clone(), 0..1);
            }
        }
    }
}

/// Wrap a scene as an egui shape covering `rect`.
pub fn paint_callback(rect: egui::Rect, scene: TrayScene) -> egui::Shape {
    egui::Shape::Callback(egui_wgpu::Callback::new_paint_callback(rect, scene))
}

use eframe::egui;
