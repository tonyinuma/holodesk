//! Only compiled with --features diagnostics. Reads our own synthetic render
//! target, never the screen, another application's surface, or the clipboard.
use super::{Renderer, Scene};
use crate::controls::Appearance;
use std::{sync::mpsc, time::Duration};

impl Renderer {
    pub fn verify(&mut self) -> Result<(), String> {
        if self.active_count() != 0 {
            return Err("Se requiere una escena sin capturas".into());
        }
        const W: u32 = 1600;
        const H: u32 = 900;
        let size = wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (4 * W * H) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = texture.create_view(&Default::default());
        let defaults = Appearance::default();
        let mut reference = Vec::new();
        for (test, appearance) in [
            ("preview", defaults),
            ("overlay", defaults),
            ("settings", defaults),
            (
                "sharp",
                Appearance {
                    sharpness: 100,
                    ..defaults
                },
            ),
            (
                "glass",
                Appearance {
                    glass: true,
                    ..defaults
                },
            ),
            (
                "minimum",
                Appearance {
                    opacity: 15,
                    sharpness: 0,
                    ..defaults
                },
            ),
            (
                "maximum",
                Appearance {
                    opacity: 100,
                    ..defaults
                },
            ),
            ("overview", defaults),
        ] {
            let overlay = test != "preview";
            let mut scene = Scene::default();
            scene.overlay = overlay;
            if test == "overlay" {
                let (pixmaps, _) = crate::art::textures()?;
                for (i, bitmap) in pixmaps.into_iter().skip(1).take(3).enumerate() {
                    let (width, height) = (bitmap.width(), bitmap.height());
                    let mut pixels = bitmap.take();
                    for px in pixels.as_chunks_mut::<4>().0 {
                        px.swap(0, 2);
                    }
                    self.upload(
                        i,
                        &crate::capture::Frame {
                            width,
                            height,
                            pixels,
                            changed: true,
                        },
                    );
                }
            }
            if overlay {
                scene.marks = vec![0, 0, 0];
            }
            if test == "settings" {
                scene.marks = vec![1, 0, 2];
            }
            if test == "overview" {
                scene.slots = vec![true; 5];
                scene.marks = vec![0; 5];
                self.freeze(0);
                self.card(3, "Notas de la reunión", "Bloc de notas", true);
                self.card(4, "Carpeta de proyectos", "Explorador", true);
            }
            self.hud(crate::art::Hud {
                live: overlay,
                settings: test == "settings",
                shortcut: "Ctrl+Alt+Espacio",
                history: 2,
                appearance,
                results: scene.slots.len(),
                ..Default::default()
            });
            let mut encoder = self.encode(&scene, W as f32 / H as f32, &view);
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4 * W),
                        rows_per_image: Some(H),
                    },
                },
                size,
            );
            self.queue.submit([encoder.finish()]);
            let (tx, rx) = mpsc::channel();
            buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            self.device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_secs(10)),
                })
                .map_err(|e| e.to_string())?;
            rx.recv_timeout(Duration::from_secs(3))
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
            let mut pixels = buffer.slice(..).get_mapped_range().to_vec();
            buffer.unmap();
            if self.config.format == wgpu::TextureFormat::Bgra8Unorm {
                for pixel in pixels.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
            }
            let alpha = |x: usize, y: usize| pixels[4 * (y * W as usize + x) + 3];
            if alpha(0, 0) != if overlay { 0 } else { 255 } {
                return Err(format!("Alfa del fondo incorrecto: {}", alpha(0, 0)));
            }
            let expected = if overlay {
                (appearance.opacity as f32 * 2.55).round() as u8
            } else {
                255
            };
            if !matches!(test, "settings" | "overview")
                && !appearance.glass
                && [245, 800, 1355]
                    .iter()
                    .any(|&x| alpha(x, 450).abs_diff(expected) > 1)
            {
                return Err(format!(
                    "Opacidad inesperada en {test} ({})",
                    alpha(800, 450)
                ));
            }
            if alpha(1543, 57) < 250
                || (overlay && test != "overview" && alpha(112, 738) != 0)
                || (test == "settings" && alpha(1200, 129) < 250)
            {
                return Err("Controles transparentes".into());
            }
            let panels = &pixels[4 * 230 * W as usize..4 * 670 * W as usize];
            if test == "overlay" {
                reference = panels.to_vec();
            }
            if matches!(test, "sharp" | "glass") {
                let changed = panels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(reference.as_chunks::<4>().0)
                    .filter(|(a, b)| {
                        if test == "glass" {
                            a[3] < b[3]
                        } else {
                            a[..3] != b[..3] && a[3] == b[3]
                        }
                    })
                    .count();
                if changed < 1000 {
                    return Err(format!("Ajuste sin efecto en {test}"));
                }
                println!("{test} · {changed} píxeles cambiaron");
            }
            if let Some((i, pixel)) = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .find(|(_, p)| p[..3].iter().any(|&c| c > p[3]))
            {
                return Err(format!(
                    "Alfa sin premultiplicar en {},{}: {pixel:?}",
                    i % W as usize,
                    i / W as usize
                ));
            }
            if !matches!(test, "preview" | "overlay" | "settings" | "overview") {
                continue;
            }
            let file = format!("target/{test}.png");
            tiny_skia::Pixmap::from_vec(pixels, tiny_skia::IntSize::from_wh(W, H).unwrap())
                .ok_or("Imagen inválida")?
                .save_png(&file)
                .map_err(|e| e.to_string())?;
            println!("{file} · {} paneles y alfa verificados", scene.slots.len());
        }
        self.clear_live();
        self.hud(crate::art::Hud::default());
        println!("Opacidad 15/85/100 %, nitidez, cristal y controles verificados");
        Ok(())
    }
}
