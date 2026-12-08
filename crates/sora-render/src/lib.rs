#![doc = include_str!("../README.md")]
// `sora-render` is the single crate allowed to use `unsafe` (GPU/FFI glue).

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use sora_common::error::{Error, Result};
use sora_paint::{Item, Scene};
use winit::dpi::PhysicalSize;
use winit::window::Window;

/// Background color used to clear the frame.
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.05,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

/// Minimal shader: transform pixel-space vertices in the CPU-built buffer and
/// fill triangles with a flat color.
const SHADER: &str = r"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.clip_position = vec4<f32>(input.position, 0.0, 1.0);
    output.color = input.color;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color;
}
";

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 2],
    color: [f32; 4],
}

/// Owns the GPU surface, device and queue for one window.
///
/// Renders a [`Scene`] as filled rectangles over a clear color.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    size: PhysicalSize<u32>,
    pipeline: wgpu::RenderPipeline,
}

impl Renderer {
    /// Creates a renderer for `window`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Gpu`] if the surface, adapter or device cannot be set up.
    pub async fn new(window: Arc<Window>) -> Result<Self> {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();

        let surface = instance
            .create_surface(window)
            .map_err(|err| Error::Gpu(format!("create_surface: {err}")))?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                // A browser exposes the GPU to untrusted content, so bucket the
                // limits to reduce fingerprinting via adapter characteristics.
                apply_limit_buckets: true,
            })
            .await
            .map_err(|err| Error::Gpu(format!("request_adapter: {err}")))?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("sora-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                ..Default::default()
            })
            .await
            .map_err(|err| Error::Gpu(format!("request_device: {err}")))?;

        let width = size.width.max(1);
        let height = size.height.max(1);
        let config = surface
            .get_default_config(&adapter, width, height)
            .ok_or_else(|| Error::Gpu("surface not supported by adapter".to_string()))?;
        surface.configure(&device, &config);

        let pipeline = create_pipeline(&device, config.format);

        tracing::info!(
            width,
            height,
            format = ?config.format,
            "gpu renderer initialized"
        );

        Ok(Self {
            surface,
            device,
            queue,
            config,
            size,
            pipeline,
        })
    }

    /// The current surface size in physical pixels.
    #[must_use]
    pub fn size(&self) -> PhysicalSize<u32> {
        self.size
    }

    /// Reconfigures the surface after a window resize.
    pub fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.size = new_size;
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Draws `scene` and presents the frame.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Gpu`] on a validation failure.
    pub fn render(&mut self, scene: &Scene) -> Result<()> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(Error::Gpu("surface validation error".to_string()));
            }
        };

        let mut vertices = Vec::new();
        build_vertices(scene, self.config.width, self.config.height, &mut vertices);
        let vertex_count = u32::try_from(vertices.len())
            .map_err(|_| Error::Gpu("too many vertices".to_string()))?;

        let vertex_buffer = if vertex_count == 0 {
            None
        } else {
            let bytes = bytemuck::cast_slice(&vertices);
            let size = u64::try_from(bytes.len())
                .map_err(|_| Error::Gpu("vertex buffer too large".to_string()))?;
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sora-scene-vertices"),
                size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.queue.write_buffer(&buffer, 0, bytes);
            Some(buffer)
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("sora-encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sora-frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(CLEAR_COLOR),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(buffer) = &vertex_buffer {
                pass.set_pipeline(&self.pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..vertex_count, 0..1);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(frame);
        Ok(())
    }
}

fn create_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sora-rect-shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sora-rect-layout"),
        bind_group_layouts: &[],
        immediate_size: 0,
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sora-rect-pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 8,
                        shader_location: 1,
                    },
                ],
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Tessellates scene rectangles into pixel-space triangle vertices.
#[allow(clippy::cast_precision_loss)]
fn build_vertices(scene: &Scene, width: u32, height: u32, out: &mut Vec<Vertex>) {
    out.clear();
    if width == 0 || height == 0 {
        return;
    }
    let view_w = width as f32;
    let view_h = height as f32;

    for item in scene.items() {
        let Item::Rect {
            x,
            y,
            width: rect_w,
            height: rect_h,
            color,
        } = item;
        let (x0, y0) = (*x, *y);
        let (x1, y1) = (x0 + *rect_w, y0 + *rect_h);

        let to_clip = |px: f32, py: f32| -> [f32; 2] {
            [(px / view_w) * 2.0 - 1.0, 1.0 - (py / view_h) * 2.0]
        };
        let fill = [color.r, color.g, color.b, color.a];

        let top_left = to_clip(x0, y0);
        let top_right = to_clip(x1, y0);
        let bottom_right = to_clip(x1, y1);
        let bottom_left = to_clip(x0, y1);

        for position in [
            top_left,
            top_right,
            bottom_right,
            top_left,
            bottom_right,
            bottom_left,
        ] {
            out.push(Vertex {
                position,
                color: fill,
            });
        }
    }
}
