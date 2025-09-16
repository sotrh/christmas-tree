use std::{num::NonZeroU64, sync::Arc};

use anyhow::{Context};
use instant::Instant;
use pollster::FutureExt;
use wgpu::util::DeviceExt;
use winit::{
    application::ApplicationHandler,
    event::*,
    event_loop::EventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, bytemuck::Zeroable, bytemuck::Pod)]
struct Uniforms {
    time_and_dt: glam::Vec2,
    screen_size: glam::Vec2,
    mouse_pos: glam::Vec2,
    mouse_delta: glam::Vec2,
    mouse_buttons: glam::Vec2,
    scroll_delta: glam::Vec2,
    rot: glam::Vec2,
}

struct Demo {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    uniforms: Uniforms,
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    window: Arc<Window>,
}

impl Demo {
    pub async fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let instance_desc = wgpu::InstanceDescriptor::default();
        let instance = wgpu::Instance::new(&instance_desc);
        let surface = instance.create_surface(window.clone()).unwrap();
        let adapter = instance
            .enumerate_adapters(instance_desc.backends)
            .into_iter()
            .filter(|a| a.is_surface_supported(&surface))
            .next()
            .with_context(|| "Unable to find valid adapter for surface")?;

        let config = wgpu::SurfaceConfiguration {
            format: *surface
                .get_capabilities(&adapter)
                .formats
                .first()
                .with_context(|| "Surface has no valid formats for adapter")?,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            ..surface.get_default_config(&adapter, window.inner_size().width, window.inner_size().height).unwrap()
        };

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: None,
                    required_limits: wgpu::Limits::downlevel_webgl2_defaults(),
                    required_features: wgpu::Features::default(),
                    ..Default::default()
                },
            )
            .await?;

        surface.configure(&device, &config);

        let uniforms = Uniforms {
            screen_size: glam::vec2(config.width as _, config.height as _),
            ..Default::default()
        };
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(std::mem::size_of::<Uniforms>() as _),
                },
                count: None,
            }],
        });
        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&uniform_layout],
            ..Default::default()
        });

        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        Ok(Self {
            surface,
            config,
            device,
            queue,
            pipeline,
            uniforms,
            uniform_buffer,
            uniform_bind_group,
            window,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        // self.uniforms.
    }

    pub fn render(&mut self, dt: instant::Duration) {
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Outdated) => return,
            Err(e) => panic!("Unable to accuire next frame: {}", e),
        };

        // Maybe have the demo manage dt?

        let dt = dt.as_secs_f32();
        self.uniforms.time_and_dt.x += dt;
        self.uniforms.time_and_dt.y = dt;
        self.uniforms.rot += self.uniforms.mouse_delta;
        // println!("{:?}", self.uniforms.time_and_dt);

        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&self.uniforms));

        let view = frame.texture.create_view(&Default::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rpass.set_pipeline(&self.pipeline);
        rpass.set_bind_group(0, &self.uniform_bind_group, &[]);
        rpass.draw(0..3, 0..1);
        drop(rpass);

        self.queue.submit([encoder.finish()]);
        frame.present();
    }
}

struct App {
    demo: Option<Demo>,
    last_time: std::time::Instant,
}

impl App {
    pub fn new() -> Self {
        Self {
            demo: None,
            last_time: Instant::now(),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let window = Arc::new(event_loop.create_window(Default::default()).unwrap());
        self.demo = Some(Demo::new(window).block_on().unwrap());
        self.last_time = Instant::now();
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let demo = self.demo.as_mut().unwrap();
        match event {
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state,
                        ..
                    },
                ..
            } => match (key, state == ElementState::Pressed) {
                (KeyCode::Escape, true) => event_loop.exit(),
                _ => {}
            },
            WindowEvent::CursorMoved { position, .. } => {
                demo.uniforms.mouse_pos = glam::vec2(position.x as _, position.y as _);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                match (button, state == ElementState::Pressed) {
                    (MouseButton::Left, p) => demo.uniforms.mouse_buttons.x = p as i32 as f32,
                    (MouseButton::Right, p) => demo.uniforms.mouse_buttons.y = p as i32 as f32,
                    _ => (),
                }
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => demo.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                demo.window.request_redraw();
                let current_time = instant::Instant::now();
                let dt = current_time - self.last_time;
                self.last_time = current_time;

                demo.render(dt);
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let demo = self.demo.as_mut().unwrap();
        match event {
            DeviceEvent::MouseMotion { delta: (x, y) } => {
                demo.uniforms.mouse_delta = glam::vec2(x as _, y as _);
            }
            DeviceEvent::MouseWheel { delta } => match delta {
                MouseScrollDelta::LineDelta(x, y) => demo.uniforms.scroll_delta = glam::vec2(x, y),
                MouseScrollDelta::PixelDelta(dt) => {
                    demo.uniforms.scroll_delta = glam::vec2(dt.x as _, dt.y as _)
                }
            },
            _ => (),
        }
    }
}

fn main() -> anyhow::Result<()> {
    env_logger::init();
    let event_loop = EventLoop::new().unwrap();

    let mut app = App::new();

    event_loop.run_app(&mut app).unwrap();

    Ok(())
}
