//! Three smaller levels per live surface at most. Prebuild all bindings on
//! resize and regenerate levels only on new frames, never on camera movement.
use super::Renderer;

pub(super) struct Level {
    source: wgpu::BindGroup,
    destination: wgpu::TextureView,
}

pub(super) fn pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("downsample.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Reducción de ventanas"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::TextureFormat::Bgra8Unorm.into())],
        }),
        multiview: None,
        cache: None,
    })
}

impl Renderer {
    pub(super) fn levels(&self, texture: &wgpu::Texture) -> Vec<Level> {
        let view = |level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        (1..texture.mip_level_count())
            .map(|i| Level {
                source: Self::bind_view(
                    &self.device,
                    &self.downsample,
                    &self.sampler,
                    &view(i - 1),
                ),
                destination: view(i),
            })
            .collect()
    }

    pub(super) fn reduce(&self, levels: &[Level]) {
        if levels.is_empty() {
            return;
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for level in levels {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &level.destination,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.downsample);
            pass.set_bind_group(0, &level.source, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}
