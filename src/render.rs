use crate::{
    art,
    scene::{Scene, Vertex, PANELS, SEGMENTS},
};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, window::Window};

#[path = "mipmap.rs"]
mod mipmap;

struct LiveTexture {
    image: wgpu::Texture,
    binding: wgpu::BindGroup,
    levels: Vec<mipmap::Level>,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    downsample: wgpu::RenderPipeline,
    settings: wgpu::Buffer,
    settings_group: wgpu::BindGroup,
    art: Vec<wgpu::BindGroup>,
    hud_image: wgpu::Texture,
    fonts: art::Fonts,
    last_hud: Option<art::Hud>,
    sampler: wgpu::Sampler,
    live: Vec<Option<LiveTexture>>,
    stills: Vec<Option<wgpu::BindGroup>>,
    cards: Vec<Option<wgpu::BindGroup>>,
    pub gpu: (u32, u32),
    vertices: std::cell::RefCell<wgpu::Buffer>,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let mut options = wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..Default::default()
        };
        options.backend_options.dx12.presentation_system =
            wgpu::wgt::Dx12SwapchainKind::DxgiFromVisual;
        let instance = wgpu::Instance::new(&options);
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let power_preference = if cfg!(feature = "diagnostics")
            && std::env::args_os().any(|a| a == "--high-performance")
        {
            wgpu::PowerPreference::HighPerformance
        } else {
            wgpu::PowerPreference::LowPower
        };
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .map_err(|e| format!("DX12: {e}"))?;
        let info = adapter.get_info();
        let gpu = (info.vendor, info.device);
        let caps = surface.get_capabilities(&adapter);
        let alpha = wgpu::CompositeAlphaMode::PreMultiplied;
        if !caps.alpha_modes.contains(&alpha) {
            return Err("DirectComposition no admite transparencia en este adaptador.".into());
        }
        let format = [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ]
        .into_iter()
        .find(|f| caps.formats.contains(f))
        .ok_or("Formato de color DX12 incompatible")?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("Superficie incompatible")?;
        config.alpha_mode = alpha;
        config.format = format;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(|e| e.to_string())?;
        surface.configure(&device, &config);
        #[cfg(feature = "diagnostics")]
        println!(
            "Adaptador {} · {format:?} · {alpha:?}",
            adapter.get_info().name
        );
        let shader = device.create_shader_module(wgpu::include_wgsl!("holo.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Paneles cilíndricos"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Float32x2, 3 => Float32],
                }],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let settings = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Opacidad, nitidez y cristal"),
            contents: bytemuck::cast_slice(&crate::controls::Appearance::default().uniform()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let settings_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(1),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: settings.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut art = Vec::new();
        let mut hud_image = None;
        let (pixmaps, fonts) = art::textures()?;
        for pixmap in pixmaps {
            let image = device.create_texture_with_data(
                &queue,
                &wgpu::TextureDescriptor {
                    label: Some("Demostración local"),
                    size: wgpu::Extent3d {
                        width: pixmap.width(),
                        height: pixmap.height(),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                pixmap.data(),
            );
            art.push(Self::bind(&device, &pipeline, &sampler, &image));
            if hud_image.is_none() {
                hud_image = Some(image);
            }
        }
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: ((8 + PANELS * (SEGMENTS + 1) * 2) * size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            surface,
            downsample: mipmap::pipeline(&device),
            device,
            queue,
            config,
            pipeline,
            settings,
            settings_group,
            art,
            hud_image: hud_image.ok_or("Faltan los controles")?,
            fonts,
            last_hud: None,
            sampler,
            gpu,
            vertices: std::cell::RefCell::new(vertices),
            cards: Vec::new(),
            stills: Vec::new(),
            live: Default::default(),
        })
    }

    fn bind(
        device: &wgpu::Device,
        pipeline: &wgpu::RenderPipeline,
        sampler: &wgpu::Sampler,
        image: &wgpu::Texture,
    ) -> wgpu::BindGroup {
        let view = image.create_view(&Default::default());
        Self::bind_view(device, pipeline, sampler, &view)
    }

    fn bind_view(
        device: &wgpu::Device,
        pipeline: &wgpu::RenderPipeline,
        sampler: &wgpu::Sampler,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    pub fn clear_live(&mut self) {
        self.live.clear();
        self.stills.clear();
        self.cards.clear();
    }

    pub fn active_count(&self) -> usize {
        self.live.iter().flatten().count()
    }

    pub fn available(&self, i: usize) -> bool {
        self.live.get(i).is_some_and(Option::is_some)
            || self.stills.get(i).is_some_and(Option::is_some)
    }

    pub fn card(&mut self, i: usize, title: &str, app: &str, minimized: bool) {
        let pixels = self.fonts.card(title, app, minimized);
        let image = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some("Ventana en espera"),
                size: wgpu::Extent3d {
                    width: pixels.width(),
                    height: pixels.height(),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            pixels.data(),
        );
        if self.cards.len() <= i {
            self.cards.resize_with(i + 1, || None);
        }
        self.cards[i] = Some(Self::bind(
            &self.device,
            &self.pipeline,
            &self.sampler,
            &image,
        ));
    }

    // A reduced, GPU-only still keeps the other windows visible without
    // keeping a full-resolution texture or an open stream per window.
    pub fn freeze(&mut self, i: usize) {
        let Some(tex) = self.live.get_mut(i).and_then(Option::take) else {
            return;
        };
        let level = tex.image.mip_level_count().saturating_sub(1).min(
            (tex.image.width().max(tex.image.height()) / 384)
                .max(1)
                .ilog2(),
        );
        let size = tex
            .image
            .size()
            .mip_level_size(level, wgpu::TextureDimension::D2);
        let small = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Miniatura temporal"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut src = tex.image.as_image_copy();
        src.mip_level = level;
        encoder.copy_texture_to_texture(src, small.as_image_copy(), size);
        self.queue.submit([encoder.finish()]);
        if self.stills.len() <= i {
            self.stills.resize_with(i + 1, || None);
        }
        self.stills[i] = Some(Self::bind(
            &self.device,
            &self.pipeline,
            &self.sampler,
            &small,
        ));
    }

    pub fn hud(&mut self, state: art::Hud) {
        if self.last_hud.as_ref() == Some(&state) {
            return;
        }
        self.queue.write_buffer(
            &self.settings,
            0,
            bytemuck::cast_slice(&state.appearance.uniform()),
        );
        let pixels = self.fonts.hud(&state);
        // Reuse the same texture during drags. A switch to the demo also
        // replaces the search field instead of caching it in a hidden layer.
        self.queue.write_texture(
            self.hud_image.as_image_copy(),
            pixels.data(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pixels.width() * 4),
                rows_per_image: Some(pixels.height()),
            },
            self.hud_image.size(),
        );
        self.last_hud = Some(state);
    }

    pub fn upload(&mut self, i: usize, frame: &crate::capture::Frame) {
        if self.live.len() <= i {
            self.live.resize_with(i + 1, || None);
        }
        if let Some(still) = self.stills.get_mut(i) {
            *still = None;
        }
        if frame.pixels.is_empty() {
            self.live[i] = None;
            return;
        }
        let size = wgpu::Extent3d {
            width: frame.width,
            height: frame.height,
            depth_or_array_layers: 1,
        };
        if self.live[i].as_ref().is_none_or(|t| t.image.size() != size) {
            let image = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("WGC"),
                size,
                mip_level_count: size.max_mips(wgpu::TextureDimension::D2).min(4),
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let binding = Self::bind(&self.device, &self.pipeline, &self.sampler, &image);
            let levels = self.levels(&image);
            self.live[i] = Some(LiveTexture {
                image,
                binding,
                levels,
            });
        }
        if let Some(tex) = &self.live[i] {
            self.queue.write_texture(
                tex.image.as_image_copy(),
                &frame.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(frame.width * 4),
                    rows_per_image: Some(frame.height),
                },
                size,
            );
            self.reduce(&tex.levels);
        }
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height as f32
    }

    fn encode(&self, scene: &Scene, aspect: f32, view: &wgpu::TextureView) -> wgpu::CommandEncoder {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let data = scene.vertices(aspect);
        let mut vertices = self.vertices.borrow_mut();
        let bytes = bytemuck::cast_slice(&data);
        if bytes.len() as u64 > vertices.size() {
            *vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.queue.write_buffer(&vertices, 0, bytes);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(1, &self.settings_group, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            if !scene.overlay {
                pass.set_bind_group(0, &self.art[0], &[]);
                pass.draw(0..4, 0..1);
            }
            let strip = 2 * (SEGMENTS as u32 + 1);
            for i in 0..scene.slots.len() {
                if !scene.slots[i] {
                    continue;
                }
                let texture = if scene.overlay {
                    self.live
                        .get(i)
                        .and_then(Option::as_ref)
                        .map(|t| &t.binding)
                        .or_else(|| self.stills.get(i).and_then(Option::as_ref))
                        .or_else(|| self.cards.get(i).and_then(Option::as_ref))
                        .unwrap_or(&self.art[PANELS + 1])
                } else {
                    &self.art[i + 1]
                };
                let start = 4 + i as u32 * strip;
                pass.set_bind_group(0, texture, &[]);
                pass.draw(start..start + strip, 0..1);
            }
            let start = if scene.overlay {
                0
            } else {
                4 + strip * PANELS as u32
            };
            pass.set_bind_group(0, &self.art[0], &[]);
            pass.draw(start..start + 4, 0..1);
        }
        encoder
    }

    pub fn draw(&self, scene: &Scene, window: &Window) -> Result<(), String> {
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                self.surface
                    .get_current_texture()
                    .map_err(|e| e.to_string())?
            }
            Err(e) => return Err(e.to_string()),
        };
        let view = frame.texture.create_view(&Default::default());
        self.queue
            .submit([self.encode(scene, self.aspect(), &view).finish()]);
        window.pre_present_notify();
        frame.present();
        Ok(())
    }
}

#[cfg(feature = "diagnostics")]
#[path = "diagnostics.rs"]
mod diagnostics;
