//! The render graph: background, frame shadow, video, clicks, cursor, in one pass on
//! any sRGB colour target. The target can be an off-screen texture (tests,
//! export) or a swapchain image (preview): the graph does not depend on it.
//!
//! Every layer writes premultiplied, linear-light colour and is blended with
//! premultiplied "over": no dark fringe at anti-aliased corners or cursor
//! edges. The target is sRGB, so the GPU blends in linear light and encodes
//! on store; a swapchain without an sRGB format is used through an sRGB view.

use std::sync::{Arc, Weak};

use br_gpu::{GpuContext, wgpu};
use br_project::schema::Background;

use crate::RenderError;
use crate::cursor_art::CursorImage;
use crate::layout::{Layout, Projection};

/// The cursor, placed on the canvas.
#[derive(Debug, Clone)]
pub struct CursorDraw {
    pub image: Arc<CursorImage>,
    /// Canvas position of the hotspot (continuous pixels).
    pub x: f64,
    pub y: f64,
    /// Canvas pixels per image pixel.
    pub scale: f64,
    pub opacity: f32,
    /// How far it moves while the shutter is open (canvas pixels).
    pub motion: [f64; 2],
    /// Turned about its hotspot (radians), like [`Projection::turn`].
    pub tilt: [f64; 2],
    /// Drawn 1:1, put it on whole pixels: sharper, but a moving cursor would
    /// advance in steps.
    pub snap: bool,
}

/// Clicks drawn at the same time at most.
pub const MAX_CLICKS: usize = 4;

/// The ring of a click, in canvas pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClickDraw {
    pub x: f64,
    pub y: f64,
    /// To the middle of the line.
    pub radius: f64,
    pub width: f64,
    pub opacity: f32,
    /// Opacity of the inside, in parts of `opacity`.
    pub fill: f32,
}

/// Where the canvas goes in the render target, in target pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// One frame to draw.
#[derive(Debug)]
pub struct Scene<'a> {
    pub layout: Layout,
    /// Where the video is when the shutter opens and closes, for its motion
    /// blur; `None` without.
    pub shutter: Option<[Layout; 2]>,
    pub background: &'a Background,
    /// The video frame, through a view that decodes sRGB (for example the
    /// `Rgba8UnormSrgb` view of the playback texture): samples are linear.
    pub video: &'a wgpu::TextureView,
    pub cursor: Option<CursorDraw>,
    /// The first [`MAX_CLICKS`] are drawn, under the cursor.
    pub clicks: &'a [ClickDraw],
}

const BACKGROUND_SIZE: u64 = 192;
const FRAME_SIZE: u64 = 208;
const CLICKS_SIZE: u64 = 128;
/// The logo's violet, light enough for dark pictures (sRGB).
const CLICK_COLOR: [f32; 4] = [0.545, 0.42, 1.0, 1.0];
/// Images averaged for the motion blur of a frame, at most.
const MAX_BLUR_SAMPLES: f64 = 24.0;
const SPRITE_SIZE: u64 = 112;
/// Distance the cursor is seen from when it turns, in its own sizes.
const CURSOR_EYE: f64 = 1.35;
const MAX_STOPS: usize = 8;

struct Uniform {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

struct CursorTexture {
    image: Weak<CursorImage>,
    view: wgpu::TextureView,
}

pub struct Compositor {
    target_format: wgpu::TextureFormat,
    background: wgpu::RenderPipeline,
    wallpaper: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    video: wgpu::RenderPipeline,
    clicks: wgpu::RenderPipeline,
    sprite: wgpu::RenderPipeline,
    image_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    background_params: Uniform,
    frame_params: Uniform,
    clicks_params: Uniform,
    sprite_params: Uniform,
    cursor_textures: Vec<CursorTexture>,
    /// The last wallpaper drawn; without a group if it could not be loaded.
    wallpaper_image: Option<(String, Option<wgpu::BindGroup>)>,
}

impl std::fmt::Debug for Compositor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compositor")
            .field("target_format", &self.target_format)
            .finish_non_exhaustive()
    }
}

impl Compositor {
    /// `target_format` must be an sRGB format (see the module docs).
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Result<Self, RenderError> {
        if !target_format.has_srgb_suffix() {
            return Err(RenderError::Unsupported(
                "the render target must be an sRGB format (use an sRGB view of the swapchain)",
            ));
        }
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("br-render uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("br-render image"),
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
            ],
        });
        let uniform = |label, size| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &uniform_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            Uniform { buffer, group }
        };

        let module = |label, source: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let background_module = module(
            "br-render background",
            concat!(include_str!("common.wgsl"), include_str!("background.wgsl")),
        );
        let wallpaper_module = module(
            "br-render wallpaper",
            concat!(include_str!("common.wgsl"), include_str!("wallpaper.wgsl")),
        );
        let frame_module = module(
            "br-render frame",
            concat!(include_str!("common.wgsl"), include_str!("frame.wgsl")),
        );
        let sprite_module = module(
            "br-render sprite",
            concat!(include_str!("common.wgsl"), include_str!("sprite.wgsl")),
        );
        let clicks_module = module(
            "br-render clicks",
            concat!(include_str!("common.wgsl"), include_str!("clicks.wgsl")),
        );
        let layout = |groups: &[&wgpu::BindGroupLayout]| {
            let groups: Vec<Option<&wgpu::BindGroupLayout>> = groups.iter().map(|g| Some(*g)).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("br-render"),
                bind_group_layouts: &groups,
                immediate_size: 0,
            })
        };
        let uniforms_only = layout(&[&uniform_layout]);
        let with_image = layout(&[&uniform_layout, &image_layout]);
        let pipeline = |label, module: &wgpu::ShaderModule, vs, fs, layout: &wgpu::PipelineLayout, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        Ok(Self {
            target_format,
            background: pipeline(
                "br-render background",
                &background_module,
                "vs_full",
                "fs_background",
                &uniforms_only,
                None,
            ),
            wallpaper: pipeline(
                "br-render wallpaper",
                &wallpaper_module,
                "vs_full",
                "fs_wallpaper",
                &with_image,
                None,
            ),
            shadow: pipeline(
                "br-render shadow",
                &frame_module,
                "vs_full",
                "fs_shadow",
                &uniforms_only,
                over,
            ),
            video: pipeline(
                "br-render video",
                &frame_module,
                "vs_full",
                "fs_video",
                &with_image,
                over,
            ),
            clicks: pipeline(
                "br-render clicks",
                &clicks_module,
                "vs_full",
                "fs_clicks",
                &uniforms_only,
                over,
            ),
            sprite: pipeline(
                "br-render cursor",
                &sprite_module,
                "vs_sprite",
                "fs_sprite",
                &with_image,
                over,
            ),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("br-render linear"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                ..Default::default()
            }),
            background_params: uniform("br-render background", BACKGROUND_SIZE),
            frame_params: uniform("br-render frame", FRAME_SIZE),
            clicks_params: uniform("br-render clicks", CLICKS_SIZE),
            sprite_params: uniform("br-render sprite", SPRITE_SIZE),
            image_layout,
            cursor_textures: Vec::new(),
            wallpaper_image: None,
        })
    }

    pub fn target_format(&self) -> wgpu::TextureFormat {
        self.target_format
    }

    /// Draws `scene` into `target` (a view of the compositor's target format,
    /// the size of `scene.layout.canvas`) and submits the work.
    pub fn render(
        &mut self,
        gpu: &GpuContext,
        target: &wgpu::TextureView,
        scene: &Scene<'_>,
    ) -> Result<(), RenderError> {
        let region = Region {
            x: 0,
            y: 0,
            width: scene.layout.canvas.width,
            height: scene.layout.canvas.height,
        };
        self.render_into(gpu, target, region, wgpu::Color::BLACK, scene)
    }

    /// Draws `scene` into `region` of `target`, the rest of the target being
    /// cleared to `clear` (linear light). `region` is the canvas: the size of
    /// `scene.layout.canvas`, inside the target (for example a preview
    /// swapchain, larger than the canvas and over-allocated).
    pub fn render_into(
        &mut self,
        gpu: &GpuContext,
        target: &wgpu::TextureView,
        region: Region,
        clear: wgpu::Color,
        scene: &Scene<'_>,
    ) -> Result<(), RenderError> {
        let device = gpu.device();
        let queue = gpu.queue();
        let layout = &scene.layout;
        let canvas = [layout.canvas.width as f32, layout.canvas.height as f32];
        let origin = [region.x as f32, region.y as f32];

        queue.write_buffer(
            &self.background_params.buffer,
            0,
            &background_bytes(scene.background, canvas, origin),
        );
        queue.write_buffer(&self.frame_params.buffer, 0, &frame_bytes(scene, canvas, origin));
        if !scene.clicks.is_empty() {
            queue.write_buffer(
                &self.clicks_params.buffer,
                0,
                &clicks_bytes(scene.clicks, canvas, origin),
            );
        }
        let video_group = self.image_group(device, scene.video);
        let wallpaper = match scene.background {
            Background::Wallpaper { name } => self.wallpaper_group(gpu, name),
            Background::Solid { .. } | Background::LinearGradient { .. } => None,
        };
        let cursor = match &scene.cursor {
            Some(cursor) => {
                let image = &cursor.image;
                let (w, h) = (
                    f64::from(image.width) * cursor.scale,
                    f64::from(image.height) * cursor.scale,
                );
                let (mut x, mut y) = (
                    cursor.x - image.hotspot[0] * cursor.scale,
                    cursor.y - image.hotspot[1] * cursor.scale,
                );
                if cursor.snap && (cursor.scale - 1.0).abs() < 1e-9 {
                    // The hotspot moves by at most half a pixel.
                    (x, y) = (x.round(), y.round());
                }
                let turned = cursor.tilt != [0.0; 2];
                let turn = Projection::turn(cursor.tilt, (cursor.x, cursor.y), CURSOR_EYE * w.max(h).max(1.0));
                // What the turned image covers.
                let corners = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)]
                    .map(|(x, y)| if turned { turn.apply(x, y) } else { (x, y, 1.0) });
                let low = corners
                    .iter()
                    .fold((f64::MAX, f64::MAX), |a, c| (a.0.min(c.0), a.1.min(c.1)));
                let high = corners
                    .iter()
                    .fold((f64::MIN, f64::MIN), |a, c| (a.0.max(c.0), a.1.max(c.1)));
                let mut values = vec![
                    x as f32,
                    y as f32,
                    w as f32,
                    h as f32,
                    canvas[0],
                    canvas[1],
                    cursor.opacity,
                    blur_samples(cursor.motion[0].hypot(cursor.motion[1])),
                    origin[0],
                    origin[1],
                    cursor.motion[0] as f32,
                    cursor.motion[1] as f32,
                    low.0 as f32,
                    low.1 as f32,
                    (high.0 - low.0) as f32,
                    (high.1 - low.1) as f32,
                ];
                for row in turn.inverse().0 {
                    values.extend(row.map(|v| v as f32));
                    values.push(if turned { 1.0 } else { 0.0 });
                }
                queue.write_buffer(&self.sprite_params.buffer, 0, &floats(&values));
                let view = self.cursor_view(gpu, image);
                Some(self.image_group(device, &view))
            }
            None => None,
        };

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("br-render frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("br-render composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let (x, y, w, h) = (
                region.x as f32,
                region.y as f32,
                region.width as f32,
                region.height as f32,
            );
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            pass.set_scissor_rect(region.x, region.y, region.width, region.height);
            pass.set_bind_group(0, &self.background_params.group, &[]);
            if let Some(group) = &wallpaper {
                pass.set_pipeline(&self.wallpaper);
                pass.set_bind_group(1, group, &[]);
            } else {
                pass.set_pipeline(&self.background);
            }
            pass.draw(0..3, 0..1);
            if layout.shadow_opacity > 0.0 {
                pass.set_pipeline(&self.shadow);
                pass.set_bind_group(0, &self.frame_params.group, &[]);
                pass.draw(0..3, 0..1);
            }
            pass.set_pipeline(&self.video);
            pass.set_bind_group(0, &self.frame_params.group, &[]);
            pass.set_bind_group(1, &video_group, &[]);
            pass.draw(0..3, 0..1);
            if !scene.clicks.is_empty() {
                pass.set_pipeline(&self.clicks);
                pass.set_bind_group(0, &self.clicks_params.group, &[]);
                pass.draw(0..3, 0..1);
            }
            if let Some(group) = &cursor {
                pass.set_pipeline(&self.sprite);
                pass.set_bind_group(0, &self.sprite_params.group, &[]);
                pass.set_bind_group(1, group, &[]);
                pass.draw(0..6, 0..1);
            }
        }
        gpu.submit(encoder.finish());
        gpu.check()?;
        Ok(())
    }

    fn image_group(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("br-render image"),
            layout: &self.image_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// The wallpaper `name` on the GPU, kept until another one is drawn.
    fn wallpaper_group(&mut self, gpu: &GpuContext, name: &str) -> Option<wgpu::BindGroup> {
        if let Some((current, group)) = &self.wallpaper_image
            && current == name
        {
            return group.clone();
        }
        let group = match crate::wallpapers::decode(name) {
            Some(Ok(levels)) => Some(self.upload_wallpaper(gpu, &levels)),
            Some(Err(e)) => {
                tracing::error!("wallpaper {name}: {e}");
                None
            }
            None => {
                tracing::warn!("there is no wallpaper {name:?}; drawing black");
                None
            }
        };
        self.wallpaper_image = Some((name.to_owned(), group.clone()));
        group
    }

    fn upload_wallpaper(&self, gpu: &GpuContext, levels: &[crate::wallpapers::Level]) -> wgpu::BindGroup {
        let extent = |l: &crate::wallpapers::Level| wgpu::Extent3d {
            width: l.width,
            height: l.height,
            depth_or_array_layers: 1,
        };
        let texture = gpu.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("br-render wallpaper"),
            size: levels.first().map(extent).unwrap_or_default(),
            mip_level_count: u32::try_from(levels.len()).unwrap_or(1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (mip_level, level) in (0..).zip(levels) {
            gpu.queue().write_texture(
                wgpu::TexelCopyTextureInfo {
                    mip_level,
                    ..texture.as_image_copy()
                },
                &level.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(level.width * 4),
                    rows_per_image: Some(level.height),
                },
                extent(level),
            );
        }
        self.image_group(
            gpu.device(),
            &texture.create_view(&wgpu::TextureViewDescriptor::default()),
        )
    }

    /// The GPU copy of a cursor image, uploaded once per image.
    fn cursor_view(&mut self, gpu: &GpuContext, image: &Arc<CursorImage>) -> wgpu::TextureView {
        self.cursor_textures.retain(|t| t.image.strong_count() > 0);
        if let Some(t) = self
            .cursor_textures
            .iter()
            .find(|t| std::ptr::eq(t.image.as_ptr(), Arc::as_ptr(image)))
        {
            return t.view.clone();
        }
        let size = wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        };
        let texture = gpu.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("br-render cursor"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Half floats: premultiplied linear values keep their precision in the darks.
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let bytes: Vec<u8> = image
            .pixels
            .iter()
            .flatten()
            .flat_map(|v| f16_bits(*v).to_le_bytes())
            .collect();
        gpu.queue().write_texture(
            texture.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 8),
                rows_per_image: Some(image.height),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.cursor_textures.push(CursorTexture {
            image: Arc::downgrade(image),
            view: view.clone(),
        });
        view
    }
}

fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Images to average for something that moves by `distance` canvas pixels.
fn blur_samples(distance: f64) -> f32 {
    if distance < 0.5 {
        return 1.0;
    }
    (distance / 1.5).ceil().clamp(2.0, MAX_BLUR_SAMPLES) as f32
}

/// The `FrameParams` uniform of `frame.wgsl`.
fn frame_bytes(scene: &Scene<'_>, canvas: [f32; 2], origin: [f32; 2]) -> Vec<u8> {
    let layout = &scene.layout;
    let c = &layout.content;
    let [open, close] = scene.shutter.unwrap_or([*layout; 2]);
    let moved = open
        .corners()
        .iter()
        .zip(close.corners())
        .map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1))
        .fold(0.0, f64::max);
    let samples = blur_samples(moved);
    let [open, close] = if samples > 1.0 { [open, close] } else { [*layout; 2] };
    let mut values = vec![
        c.x as f32,
        c.y as f32,
        c.width as f32,
        c.height as f32,
        canvas[0],
        canvas[1],
        layout.corner_radius as f32,
        layout.shadow_sigma as f32,
        layout.shadow_opacity as f32,
        layout.shadow_offset_y as f32,
        origin[0],
        origin[1],
    ];
    for projection in [
        layout.canvas_to_flat(),
        open.canvas_to_fraction(),
        close.canvas_to_fraction(),
    ] {
        for row in projection.0 {
            values.extend(row.map(|v| v as f32));
            values.push(0.0);
        }
    }
    values.extend([samples, 0.0, 0.0, 0.0]);
    floats(&values)
}

/// The `Clicks` uniform of `clicks.wgsl`.
fn clicks_bytes(clicks: &[ClickDraw], canvas: [f32; 2], origin: [f32; 2]) -> Vec<u8> {
    let mut values = vec![canvas[0], canvas[1], origin[0], origin[1]];
    values.extend(CLICK_COLOR);
    let at = |i: usize| clicks.get(i);
    for i in 0..MAX_CLICKS {
        values.extend(at(i).map_or([0.0; 4], |c| [c.x as f32, c.y as f32, c.radius as f32, c.width as f32]));
    }
    values.extend((0..MAX_CLICKS).map(|i| at(i).map_or(0.0, |c| c.opacity)));
    values.extend((0..MAX_CLICKS).map(|i| at(i).map_or(0.0, |c| c.fill)));
    floats(&values)
}

/// The `Background` uniform of `background.wgsl`.
fn background_bytes(background: &Background, canvas: [f32; 2], origin: [f32; 2]) -> Vec<u8> {
    let (stops, angle): (Vec<(br_project::color::Color, f64)>, f64) = match background {
        Background::Solid { color } => (vec![(*color, 0.0)], 0.0),
        // Only its placement is read, or black shows if it cannot be loaded.
        Background::Wallpaper { .. } => (Vec::new(), 0.0),
        Background::LinearGradient { stops, angle_deg } => {
            let mut s: Vec<_> = stops.iter().map(|s| (s.color, s.position.clamp(0.0, 1.0))).collect();
            s.sort_by(|a, b| a.1.total_cmp(&b.1));
            (s, *angle_deg)
        }
    };
    let stops = if stops.is_empty() {
        vec![(br_project::color::Color::rgb(0, 0, 0), 0.0)]
    } else {
        stops
    };
    let count = stops.len().min(MAX_STOPS);
    let radians = angle.to_radians();
    let mut bytes = floats(&[
        canvas[0],
        canvas[1],
        radians.sin() as f32,
        -radians.cos() as f32,
        origin[0],
        origin[1],
    ]);
    for v in [u32::try_from(count).unwrap_or(1), 0] {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    for i in 0..MAX_STOPS {
        let (c, _) = stops[i.min(count - 1)];
        bytes.extend(floats(&[
            f32::from(c.r) / 255.0,
            f32::from(c.g) / 255.0,
            f32::from(c.b) / 255.0,
            1.0,
        ]));
    }
    let positions: Vec<f32> = (0..MAX_STOPS).map(|i| stops[i.min(count - 1)].1 as f32).collect();
    bytes.extend(floats(&positions));
    bytes
}

/// IEEE 754 binary16 bits of `v`, rounded to nearest.
fn f16_bits(v: f32) -> u16 {
    if v.is_nan() {
        return 0x7E00;
    }
    let bits = v.to_bits();
    let sign = u16::try_from((bits >> 16) & 0x8000).unwrap_or(0);
    let exponent = i32::try_from((bits >> 23) & 0xFF).unwrap_or(0) - 127 + 15;
    let mantissa = bits & 0x007F_FFFF;
    if exponent >= 31 {
        return sign | 0x7C00;
    }
    if exponent <= 0 {
        if exponent < -10 {
            return sign;
        }
        // Subnormal: shift the implicit 1 in, round to nearest.
        let m = mantissa | 0x0080_0000;
        let shift = u32::try_from(14 - exponent).unwrap_or(31);
        let half = 1u32 << (shift - 1);
        return sign | u16::try_from((m + half) >> shift).unwrap_or(0);
    }
    let rounded = (u32::try_from(exponent).unwrap_or(0) << 10) + ((mantissa + 0x1000) >> 13);
    sign | u16::try_from(rounded.min(0x7C00)).unwrap_or(0x7C00)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_float_conversion() {
        assert_eq!(f16_bits(0.0), 0);
        assert_eq!(f16_bits(1.0), 0x3C00);
        assert_eq!(f16_bits(0.5), 0x3800);
        assert_eq!(f16_bits(-2.0), 0xC000);
        assert_eq!(f16_bits(65_504.0), 0x7BFF);
        assert_eq!(f16_bits(1e6), 0x7C00);
        // Smallest subnormal.
        assert_eq!(f16_bits(5.960_464_5e-8), 1);
        // Rounds to nearest: 1 + 2^-11 is halfway, 1 + 3 * 2^-12 rounds up.
        assert_eq!(f16_bits(1.0 + 3.0 / 4096.0), 0x3C01);
    }

    #[test]
    fn background_uniform_layout() {
        let bg = Background::Solid {
            color: br_project::color::Color::rgb(255, 0, 0),
        };
        let bytes = background_bytes(&bg, [640.0, 360.0], [0.0, 0.0]);
        assert_eq!(bytes.len() as u64, BACKGROUND_SIZE);
        assert_eq!(&bytes[24..28], &1u32.to_le_bytes());
        assert_eq!(&bytes[32..36], &1.0f32.to_le_bytes());
    }
}
