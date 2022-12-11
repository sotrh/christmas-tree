use anyhow::Context;
use winit::{window::{Window, WindowBuilder}, event_loop::EventLoop, event::*};

struct Demo {
    surface: wgpu::Surface,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
}

impl Demo {
    pub async fn new(window: &Window) -> anyhow::Result<Self> {
        let backends = wgpu::Backends::all();
        let instance = wgpu::Instance::new(backends);
        let surface = unsafe { instance.create_surface(window) };
        let adapter = instance
            .enumerate_adapters(backends)
            .filter(|a| a.is_surface_supported(&surface))
            .next()
            .with_context(|| "Unable to find valid adapter for surface")?;

        let config = wgpu::SurfaceConfiguration {
            width: window.inner_size().width,
            height: window.inner_size().height,
            format: *surface
                .get_supported_formats(&adapter)
                .first()
                .with_context(|| "Surface has no valid formats for adapter")?,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
        };

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: None,
                    limits: wgpu::Limits::downlevel_webgl2_defaults(),
                    features: wgpu::Features::default(),
                },
                None,
            )
            .await?;

        surface.configure(&device, &config);

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            ..Default::default()
        });

        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })
                ],
            }),
            multiview: None,
        });


        Ok(Self {
            surface,
            config,
            device,
            queue,
            pipeline,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn render(&mut self) {
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Outdated) => return,
            Err(e) => panic!("Unable to accuire next frame: {}", e),
        };

        let view = frame.texture.create_view(&Default::default());

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: true,
                    },
                })
            ],
            depth_stencil_attachment: None,
        });
        rpass.set_pipeline(&self.pipeline);
        rpass.draw(0..3, 0..1);
        drop(rpass);

        self.queue.submit([encoder.finish()]);
        frame.present();
    }
}

async fn run() -> anyhow::Result<()> {
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_visible(false)
        .build(&event_loop)?;

    let mut demo = Demo::new(&window).await?;

    window.set_visible(true);

    event_loop.run(move |e, _, cf| {
        match e {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::KeyboardInput { input: KeyboardInput {
                    virtual_keycode: Some(key),
                    state,
                    ..
                }, .. } => match (key, state == ElementState::Pressed) {
                    (VirtualKeyCode::Escape, true) => cf.set_exit(),
                    _ => {}
                }
                WindowEvent::CloseRequested => cf.set_exit(),
                WindowEvent::Resized(size) => demo.resize(size.width, size.height),
                _ => {}
            }
            Event::RedrawEventsCleared => {
                window.request_redraw();
            }
            Event::RedrawRequested(_) => {
                demo.render();
            }
            _ => {}
        }
    });
}

fn main() -> anyhow::Result<()> {
    env_logger::init();
    pollster::block_on(run())
}
