//! Puts the traced image and the overlay on the window.

use game_core::DeathLook;

use crate::gpu::Gpu;
use crate::overlay::{Canvas, CANVAS_HEIGHT, CANVAS_WIDTH};

// snippet: letterbox
/// The largest centred rectangle with the picture's shape that fits the
/// window, as `[x, y, width, height]`. The rest of the window stays black.
pub fn letterbox(picture: (u32, u32), window: (u32, u32)) -> [f32; 4] {
    let (pw, ph) = (picture.0 as f32, picture.1 as f32);
    let (ww, wh) = (window.0 as f32, window.1 as f32);
    let scale = (ww / pw).min(wh / ph);
    // Rounding must never push the rectangle outside the window.
    let width = (pw * scale).round().min(ww);
    let height = (ph * scale).round().min(wh);
    [
        ((ww - width) / 2.0).floor(),
        ((wh - height) / 2.0).floor(),
        width,
        height,
    ]
}
// end snippet: letterbox

// snippet: layer
/// What lies under the overlay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layer {
    /// The traced picture, with a heat glow of this strength at its edges,
    /// and what a dying astronaut sees over it.
    Scene {
        glow: f32,
        death: Option<DeathLook>,
    },
    /// The title picture, or black while there is none.
    Splash,
    Black,
}
// end snippet: layer

/// The title picture on the graphics card.
struct Splash {
    texture: wgpu::Texture,
    bindings: wgpu::BindGroup,
    size: (u32, u32),
}

pub struct Presenter {
    opaque: wgpu::RenderPipeline,
    blended: wgpu::RenderPipeline,
    heat: wgpu::RenderPipeline,
    heat_strength: wgpu::Buffer,
    heat_bindings: wgpu::BindGroup,
    death: wgpu::RenderPipeline,
    death_values: wgpu::Buffer,
    death_bindings: wgpu::BindGroup,
    bindings_layout: wgpu::BindGroupLayout,
    /// Linear filtering, for the title picture only.
    smooth: wgpu::Sampler,
    splash: Option<Splash>,
    scene: wgpu::BindGroup,
    scene_size: (u32, u32),
    overlay_texture: wgpu::Texture,
    overlay: wgpu::BindGroup,
}

impl Presenter {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, scene: &wgpu::Texture) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("../shaders/present.wgsl"));
        let bindings_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("present"),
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
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("present"),
            bind_group_layouts: &[Some(&bindings_layout)],
            immediate_size: 0,
        });
        // An sRGB window encodes what it is given, so the shader undoes the
        // encoding our images already have.
        let entry = if format.is_srgb() {
            "fragment_to_srgb"
        } else {
            "fragment"
        };
        let pipeline = |blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("present"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        // Nearest filtering keeps the hard pixel edges of the low resolution.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let bind = |texture| bind_texture(device, &bindings_layout, &sampler, texture);
        // The photograph is shrunk to fit the window, so it is filtered.
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("splash"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (heat, heat_strength, heat_bindings) = veil_pipeline(
            device,
            &shader,
            format,
            Veil {
                label: "heat",
                binding: 2,
                size: 16,
                entries: ["fragment_glow", "fragment_glow_to_srgb"],
            },
        );
        let (death, death_values, death_bindings) = veil_pipeline(
            device,
            &shader,
            format,
            Veil {
                label: "death",
                binding: 3,
                size: 32,
                entries: ["fragment_death", "fragment_death_to_srgb"],
            },
        );
        let overlay_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("overlay"),
            size: wgpu::Extent3d {
                width: CANVAS_WIDTH,
                height: CANVAS_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let opaque = pipeline(None);
        let blended = pipeline(Some(wgpu::BlendState::ALPHA_BLENDING));
        let scene_bindings = bind(scene);
        let overlay = bind(&overlay_texture);
        Self {
            opaque,
            blended,
            heat,
            heat_strength,
            heat_bindings,
            death,
            death_values,
            death_bindings,
            smooth,
            splash: None,
            scene: scene_bindings,
            scene_size: (scene.width(), scene.height()),
            overlay,
            overlay_texture,
            bindings_layout,
        }
    }

    // snippet: set-splash
    /// Copies a picture to the graphics card: the title picture, or one frame
    /// of the opening film. The pixels are four bytes each; where they came
    /// from does not matter here. A picture of the same size as the one before
    /// is written over it, so a film does not make a new texture every frame.
    pub fn set_splash(&mut self, gpu: &Gpu, width: u32, height: u32, rgba: &[u8]) {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        if self
            .splash
            .as_ref()
            .is_none_or(|s| s.size != (width, height))
        {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("splash"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.splash = Some(Splash {
                bindings: bind_texture(&gpu.device, &self.bindings_layout, &self.smooth, &texture),
                texture,
                size: (width, height),
            });
        }
        if let Some(splash) = &self.splash {
            gpu.queue.write_texture(
                splash.texture.as_image_copy(),
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: None,
                },
                size,
            );
        }
    }

    /// Forgets the picture: black is shown until another one arrives.
    pub fn clear_splash(&mut self) {
        self.splash = None;
    }
    // end snippet: set-splash

    // snippet: present-pass
    pub fn render(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        window: (u32, u32),
        layer: Layer,
        overlay: Option<&Canvas>,
    ) {
        if let Layer::Scene { glow, death } = layer {
            gpu.queue.write_buffer(
                &self.heat_strength,
                0,
                bytemuck::bytes_of(&[glow, 0.0, 0.0, 0.0]),
            );
            if let Some(look) = death {
                let [r, g, b] = look.flash;
                let values = [
                    [r, g, b, look.flash_strength],
                    [look.burn, look.clear, 0.0, 0.0],
                ];
                gpu.queue
                    .write_buffer(&self.death_values, 0, bytemuck::bytes_of(&values));
            }
        }
        if let Some(canvas) = overlay {
            gpu.queue.write_texture(
                self.overlay_texture.as_image_copy(),
                canvas.pixels(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(CANVAS_WIDTH * 4),
                    rows_per_image: None,
                },
                self.overlay_texture.size(),
            );
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("present"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        // The pass starts by clearing to black, so the bars around a picture
        // of another shape are black without any drawing.
        let picture = match layer {
            Layer::Scene { .. } => Some((&self.scene, self.scene_size)),
            Layer::Splash => self.splash.as_ref().map(|s| (&s.bindings, s.size)),
            Layer::Black => None,
        };
        if let Some((bindings, size)) = picture {
            let [x, y, w, h] = letterbox(size, window);
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            pass.set_pipeline(&self.opaque);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
            // The heat of the last minute goes over the station, in the same
            // rectangle, and under the visor.
            if matches!(layer, Layer::Scene { glow, .. } if glow > 0.0) {
                pass.set_pipeline(&self.heat);
                pass.set_bind_group(0, &self.heat_bindings, &[]);
                pass.draw(0..3, 0..1);
            }
            // The death goes over both.
            if matches!(layer, Layer::Scene { death: Some(_), .. }) {
                pass.set_pipeline(&self.death);
                pass.set_bind_group(0, &self.death_bindings, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        if overlay.is_some() {
            let [x, y, w, h] = letterbox((CANVAS_WIDTH, CANVAS_HEIGHT), window);
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            pass.set_pipeline(&self.blended);
            pass.set_bind_group(0, &self.overlay, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    // end snippet: present-pass
}

/// A texture and the way to read it, for the shader.
fn bind_texture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("present"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&Default::default()),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// One layer of colour over the picture: the heat glow, or the death.
struct Veil {
    label: &'static str,
    /// Where its numbers are bound, and how many bytes they are.
    binding: u32,
    size: u64,
    /// The shader for a plain window and for an sRGB one.
    entries: [&'static str; 2],
}

/// The pipeline for a veil: no texture, a few numbers, blended over what is
/// there.
fn veil_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    veil: Veil,
) -> (wgpu::RenderPipeline, wgpu::Buffer, wgpu::BindGroup) {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(veil.label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: veil.binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(veil.label),
        size: veil.size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(veil.label),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: veil.binding,
            resource: buffer.as_entire_binding(),
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(veil.label),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let entry = veil.entries[usize::from(format.is_srgb())];
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(veil.label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    (pipeline, buffer, bindings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_shape_fills_the_window() {
        assert_eq!(
            letterbox((640, 360), (1280, 720)),
            [0.0, 0.0, 1280.0, 720.0]
        );
    }

    #[test]
    fn wide_window_gets_bars_at_the_sides() {
        assert_eq!(
            letterbox((640, 360), (1480, 720)),
            [100.0, 0.0, 1280.0, 720.0]
        );
    }

    #[test]
    fn tall_window_gets_bars_above_and_below() {
        assert_eq!(
            letterbox((640, 360), (1280, 920)),
            [0.0, 100.0, 1280.0, 720.0]
        );
    }

    #[test]
    fn the_title_picture_keeps_its_shape_in_any_window() {
        let picture = (2752, 1536);
        for window in [(1920, 1080), (1280, 960), (2560, 1080), (720, 1280)] {
            let [x, y, w, h] = letterbox(picture, window);
            // Within one pixel of the true shape.
            assert!((w - h * 2752.0 / 1536.0).abs() <= 1.8, "{window:?}");
            let (ww, wh) = (window.0 as f32, window.1 as f32);
            assert!(x >= 0.0 && y >= 0.0 && x + w <= ww && y + h <= wh);
            assert!(w == ww || h == wh, "{window:?}");
            // Centred.
            assert!((ww - w - 2.0 * x).abs() <= 1.0 && (wh - h - 2.0 * y).abs() <= 1.0);
        }
    }

    #[test]
    fn tiny_windows_stay_inside() {
        for window in [(1, 1), (3, 700), (700, 3)] {
            let [x, y, w, h] = letterbox((640, 360), window);
            assert!(x >= 0.0 && y >= 0.0);
            assert!(x + w <= window.0 as f32 && y + h <= window.1 as f32);
        }
    }
}
