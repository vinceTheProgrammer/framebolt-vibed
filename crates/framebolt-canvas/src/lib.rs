use bytemuck::{Pod, Zeroable};
use glam::{Mat2, Mat4, Quat, Vec2};

struct StaticResources {
    shader: wgpu::ShaderModule,
    camera_layout: wgpu::BindGroupLayout,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    vertex_buffer: wgpu::Buffer,
}

pub struct CanvasRenderer {
    texture: Option<wgpu::Texture>,
    view: Option<wgpu::TextureView>,
    size: (u32, u32),
    pub pipeline: Option<wgpu::RenderPipeline>,
    current_format: Option<wgpu::TextureFormat>,
    static_resources: Option<StaticResources>,
}

impl Default for CanvasRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl CanvasRenderer {
    pub fn new() -> Self {
        Self {
            texture: None,
            view: None,
            size: (0, 0),
            current_format: None,
            pipeline: None,
            static_resources: None,
        }
    }

    fn init_static_resources(&mut self, device: &wgpu::Device) {
        if self.static_resources.is_some() {
            return;
        }

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../../assets/shaders/canvas.wgsl").into(),
            ),
        });

        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera layout"),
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

        // todo look at whether create_buffer_init instead would be better
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera buffer"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera bind group"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        // A unit quad; the vertex shader scales it to the paper size.
        let canvas_vertices = [
            Vertex { position: [-1.0, -1.0] },
            Vertex { position: [1.0, -1.0] },
            Vertex { position: [1.0, 1.0] },
            Vertex { position: [-1.0, -1.0] },
            Vertex { position: [1.0, 1.0] },
            Vertex { position: [-1.0, 1.0] },
        ];

        let vertex_buffer = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("canvas quad"),
                contents: bytemuck::cast_slice(&canvas_vertices),
                usage: wgpu::BufferUsages::VERTEX,
            },
        );

        self.static_resources = Some(StaticResources {
            camera_buffer,
            camera_bind_group,
            vertex_buffer,
            shader,
            camera_layout,
        });

        self.rebuild_pipeline(device, wgpu::TextureFormat::Rgba8Unorm);
    }

    fn rebuild_pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        let static_resources = self.static_resources.as_ref().unwrap();
        let shader = &static_resources.shader;
        let camera_layout = &static_resources.camera_layout;

        let render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Render Pipeline Layout"),
                bind_group_layouts: &[camera_layout],
                push_constant_ranges: &[],
            });

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Render Pipeline"),
            layout: Some(&render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"), // 1.
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[wgpu::VertexAttribute {
                        offset: 0,
                        shader_location: 0,
                        format: wgpu::VertexFormat::Float32x2,
                    }],
                }],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                // 3.
                module: shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    // 4.
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList, // 1.
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw, // 2.
                cull_mode: Some(wgpu::Face::Back),
                // Setting this to anything other than Fill requires Features::NON_FILL_POLYGON_MODE
                polygon_mode: wgpu::PolygonMode::Fill,
                // Requires Features::DEPTH_CLIP_CONTROL
                unclipped_depth: false,
                // Requires Features::CONSERVATIVE_RASTERIZATION
                conservative: false,
            },
            depth_stencil: None, // 1.
            multisample: wgpu::MultisampleState {
                count: 1,                         // 2.
                mask: !0,                         // 3.
                alpha_to_coverage_enabled: false, // 4.
            },
            cache: None,
            multiview: None,
        });

        self.pipeline = Some(render_pipeline);
        self.current_format = Some(format);
    }

    pub fn ensure_initialized(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        self.init_static_resources(device);

        if self.current_format == Some(format) && self.pipeline.is_some() {
            return;
        }

        self.rebuild_pipeline(device, format);
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.size == (width, height) {
            return;
        }

        let current_format = self.current_format.as_ref().unwrap();

        self.size = (width, height);

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("canvas texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: *current_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&Default::default());

        self.texture = Some(texture);
        self.view = Some(view);
    }

    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let view = self.view.as_ref().unwrap();

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("encoder"),
        });

        {
            let render_pass_descriptor = &wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.05,
                            b: 0.06,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            };

            let mut render_pass = encoder.begin_render_pass(render_pass_descriptor);

            self.render_to_render_pass(&mut render_pass);
        }

        queue.submit(Some(encoder.finish()));
    }

    /// Upload the camera and paper for the next paint. `width`/`height` are
    /// the viewport size in the same units the camera's zoom is expressed in
    /// (egui points), `paper_size` is the document size and `paper_color` its
    /// background as sRGB-encoded 0..1 RGBA.
    pub fn update_camera(
        &mut self,
        queue: &wgpu::Queue,
        camera: &Camera2D,
        width: f32,
        height: f32,
        paper_size: [f32; 2],
        paper_color: [f32; 4],
    ) {
        let view = Mat4::from_quat(Quat::from_rotation_z(-camera.rotation))
            * Mat4::from_translation(-camera.position.extend(0.0));

        let proj = Mat4::orthographic_rh(
            -width / (2.0 * camera.zoom),
            width / (2.0 * camera.zoom),
            -height / (2.0 * camera.zoom),
            height / (2.0 * camera.zoom),
            -1.0,
            1.0,
        );

        let view_proj = proj * view;

        // sRGB render targets expect linear values from the shader.
        let paper_color = if self.current_format.is_some_and(|f| f.is_srgb()) {
            let [r, g, b, a] = paper_color;
            [srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b), a]
        } else {
            paper_color
        };

        let uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            paper_half_size: [paper_size[0] * 0.5, paper_size[1] * 0.5, 0.0, 0.0],
            paper_color,
        };

        queue.write_buffer(
            &self.static_resources.as_ref().unwrap().camera_buffer,
            0,
            bytemuck::cast_slice(&[uniform]),
        );
    }

    pub fn render_to_render_pass(&self, render_pass: &mut wgpu::RenderPass<'_>) {
        let resources = self.static_resources.as_ref().unwrap();
        let pipeline = self.pipeline.as_ref().unwrap();

        // Main content
        render_pass.set_pipeline(pipeline);
        render_pass.set_bind_group(0, &resources.camera_bind_group, &[]);
        render_pass.set_vertex_buffer(0, resources.vertex_buffer.slice(..));
        render_pass.draw(0..6, 0..1);
    }

    pub fn as_texture(&self) -> wgpu::Texture {
        self.texture.as_ref().unwrap().clone()
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
    pub paper_half_size: [f32; 4],
    pub paper_color: [f32; 4],
}

#[derive(Debug, Clone, Copy)]
pub struct CameraCommand {
    pub pan: glam::Vec2,   // screen-space pixels
    pub zoom_factor: f32,  // multiplicative (1.0 = no change)
    pub rotate_delta: f32, // radians
    pub pivot: glam::Vec2, // screen-space point (for zoom + rotate)
}

impl Default for CameraCommand {
    fn default() -> Self {
        Self {
            pan: glam::Vec2::ZERO,
            zoom_factor: 1.0,
            rotate_delta: 0.0,
            pivot: glam::Vec2::ZERO,
        }
    }
}

#[derive(Debug)]
pub struct Camera2D {
    pub position: glam::Vec2, // world space
    pub zoom: f32,            // pixels per world unit
    pub rotation: f32,        // radians
    pub min_zoom: f32,
    pub max_zoom: f32,
}

impl Default for Camera2D {
    fn default() -> Self {
        Self {
            position: Vec2::ZERO,
            zoom: 1.0,
            rotation: 0.0,
            min_zoom: 0.02,
            max_zoom: 20.0,
        }
    }
}

impl Camera2D {
    pub fn apply(&mut self, cmd: CameraCommand, viewport: Vec2) {
        // Zoom around pivot
        if (cmd.zoom_factor - 1.0).abs() > 0.001 {
            let world_before = self.screen_to_world(cmd.pivot, viewport);
            self.zoom = (self.zoom * cmd.zoom_factor).clamp(self.min_zoom, self.max_zoom);
            let world_after = self.screen_to_world(cmd.pivot, viewport);
            self.position += world_before - world_after;
        }

        // Rotation around pivot
        if cmd.rotate_delta.abs() > 0.0001 {
            let world_before = self.screen_to_world(cmd.pivot, viewport);
            self.rotation = (self.rotation + cmd.rotate_delta).rem_euclid(std::f32::consts::TAU);
            let world_after = self.screen_to_world(cmd.pivot, viewport);
            self.position += world_before - world_after;
        }

        // Pan
        if cmd.pan != glam::Vec2::ZERO {
            let world_delta = glam::Mat2::from_angle(self.rotation) * (cmd.pan / self.zoom);

            self.position -= world_delta;
        }
    }

    pub fn screen_to_world(&self, screen: Vec2, viewport: Vec2) -> Vec2 {
        let centered = Vec2::new(screen.x - viewport.x * 0.5, viewport.y * 0.5 - screen.y);

        // Rotate inverse, then scale + translate
        let rotated = Mat2::from_angle(self.rotation) * centered;
        rotated / self.zoom + self.position
    }

    pub fn world_to_screen(&self, world: Vec2, viewport: Vec2) -> Vec2 {
        let relative = (world - self.position) * self.zoom;
        let rotated = Mat2::from_angle(-self.rotation) * relative;

        Vec2::new(viewport.x * 0.5 + rotated.x, viewport.y * 0.5 - rotated.y)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Centre `size` (world units) in the viewport with a margin, unrotated.
    pub fn fit(&mut self, size: Vec2, viewport: Vec2, margin: f32) {
        let usable = (viewport - Vec2::splat(margin * 2.0)).max(Vec2::splat(1.0));
        let zoom = (usable.x / size.x).min(usable.y / size.y);
        self.position = Vec2::ZERO;
        self.rotation = 0.0;
        self.zoom = zoom.clamp(self.min_zoom, self.max_zoom);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_world_round_trip_with_rotation() {
        let camera = Camera2D {
            position: Vec2::new(30.0, -12.0),
            zoom: 1.7,
            rotation: 0.6,
            ..Default::default()
        };
        let viewport = Vec2::new(800.0, 600.0);
        let screen = Vec2::new(123.0, 456.0);
        let back = camera.world_to_screen(camera.screen_to_world(screen, viewport), viewport);
        assert!((back - screen).length() < 1e-3, "{back:?}");
    }
}
