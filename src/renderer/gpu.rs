use crate::core::model::*;
use std::ffi::c_void;
use wgpu::{self as g, util::DeviceExt};

pub struct Gpu {
    #[cfg(target_os = "macos")]
    surface: g::Surface<'static>,
    #[cfg(not(target_os = "macos"))]
    target: g::Texture,
    #[cfg(not(target_os = "macos"))]
    staging: g::Buffer,
    device: g::Device,
    queue: g::Queue,
    #[cfg(target_os = "macos")]
    config: g::SurfaceConfiguration,
    pipeline: g::RenderPipeline,
    bind: g::BindGroup,
    uniform: g::Buffer,
    mesh: Option<(g::Buffer, g::Buffer, u32)>,
    depth: g::TextureView,
    msaa: g::TextureView,
}
fn attachment(device: &g::Device, size: u32, format: g::TextureFormat) -> g::TextureView {
    device
        .create_texture(&g::TextureDescriptor {
            label: None,
            size: g::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 4,
            dimension: g::TextureDimension::D2,
            format,
            usage: g::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}
impl Gpu {
    // SAFETY: The application's main-thread view owns the CAMetalLayer for
    // the whole lifetime of this renderer. It is released after pp_stop().
    pub unsafe fn new(layer: *mut c_void, size: u32) -> Option<Self> {
        #[cfg(target_os = "macos")]
        let backends = g::Backends::METAL;
        #[cfg(target_os = "linux")]
        let backends = g::Backends::VULKAN;
        #[cfg(target_os = "windows")]
        let backends = g::Backends::DX12 | g::Backends::VULKAN;
        let instance = g::Instance::new(&g::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        #[cfg(target_os = "macos")]
        let surface = instance
            .create_surface_unsafe(g::SurfaceTargetUnsafe::CoreAnimationLayer(layer))
            .ok()?;
        #[cfg(not(target_os = "macos"))]
        let _ = layer;
        let adapter = pollster::block_on(instance.request_adapter(&g::RequestAdapterOptions {
            power_preference: g::PowerPreference::LowPower,
            #[cfg(target_os = "macos")]
            compatible_surface: Some(&surface),
            #[cfg(not(target_os = "macos"))]
            compatible_surface: None,
            force_fallback_adapter: false,
        }))?;
        #[cfg(not(target_os = "macos"))]
        {
            let info = adapter.get_info();
            if info.device_type == g::DeviceType::Cpu
                && std::env::var_os("POCKET_PALS_FORCE_GPU").is_none()
            {
                return None;
            }
            eprintln!("Pocket Pals: {:?} ({})", info.backend, info.name);
        }
        let format = g::TextureFormat::Bgra8Unorm;
        for f in [format, g::TextureFormat::Depth32Float] {
            if !adapter
                .get_texture_format_features(f)
                .flags
                .sample_count_supported(4)
            {
                return None;
            }
        }
        let (device, queue) =
            pollster::block_on(adapter.request_device(&g::DeviceDescriptor::default(), None))
                .ok()?;
        #[cfg(target_os = "macos")]
        let config = {
            let mut config = surface.get_default_config(&adapter, size, size)?;
            config.format = format;
            config.alpha_mode = g::CompositeAlphaMode::PostMultiplied;
            let caps = surface.get_capabilities(&adapter);
            if !caps.alpha_modes.contains(&config.alpha_mode) || !caps.formats.contains(&format) {
                return None;
            }
            surface.configure(&device, &config);
            config
        };
        #[cfg(not(target_os = "macos"))]
        let (target, staging) = {
            // Both native panels request a multiple of 64 pixels for the
            // 256-byte row alignment required by a texture-to-buffer copy.
            if !(size * 4).is_multiple_of(g::COPY_BYTES_PER_ROW_ALIGNMENT) {
                return None;
            }
            let target = device.create_texture(&g::TextureDescriptor {
                size: g::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                format,
                label: None,
                mip_level_count: 1,
                sample_count: 1,
                dimension: g::TextureDimension::D2,
                usage: g::TextureUsages::RENDER_ATTACHMENT | g::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let staging = device.create_buffer(&g::BufferDescriptor {
                label: None,
                size: (size * size * 4) as u64,
                usage: g::BufferUsages::COPY_DST | g::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            (target, staging)
        };
        let depth = attachment(&device, size, g::TextureFormat::Depth32Float);
        let msaa = attachment(&device, size, format);
        let shader = device.create_shader_module(g::include_wgsl!("pet.wgsl"));
        let pipeline = device.create_render_pipeline(&g::RenderPipelineDescriptor {
            label: Some("Pet"),
            layout: None,
            vertex: g::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[g::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: g::VertexStepMode::Vertex,
                    attributes: &g::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32],
                }],
            },
            fragment: Some(g::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: Some(g::DepthStencilState {
                format: g::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: g::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: g::MultisampleState {
                count: 4,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        });
        let uniform = device.create_buffer(&g::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<Pose>() as u64,
            usage: g::BufferUsages::UNIFORM | g::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&g::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[g::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Some(Self {
            #[cfg(target_os = "macos")]
            surface,
            #[cfg(not(target_os = "macos"))]
            target,
            #[cfg(not(target_os = "macos"))]
            staging,
            device,
            queue,
            #[cfg(target_os = "macos")]
            config,
            pipeline,
            bind,
            uniform,
            mesh: None,
            depth,
            msaa,
        })
    }
    pub fn swap(&mut self, mesh: &Mesh) {
        let buffer = |contents: &[u8], usage| {
            self.device
                .create_buffer_init(&g::util::BufferInitDescriptor {
                    label: None,
                    contents,
                    usage,
                })
        };
        self.mesh = Some((
            buffer(bytemuck::cast_slice(&mesh.verts), g::BufferUsages::VERTEX),
            buffer(bytemuck::cast_slice(&mesh.indices), g::BufferUsages::INDEX),
            mesh.indices.len() as u32,
        ));
    }
    pub fn draw(&mut self, p: Pose, #[cfg(not(target_os = "macos"))] pixels: &mut [u8]) -> bool {
        #[cfg(target_os = "macos")]
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(g::SurfaceError::Lost | g::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            Err(_) => return false,
        };
        #[cfg(not(target_os = "macos"))]
        let view = self.target.create_view(&Default::default());
        #[cfg(target_os = "macos")]
        let view = frame.texture.create_view(&Default::default());
        let matrices = p.map(|m| m.to_cols_array());
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&matrices));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&g::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(g::RenderPassColorAttachment {
                    view: &self.msaa,
                    resolve_target: Some(&view),
                    ops: g::Operations {
                        load: g::LoadOp::Clear(g::Color::TRANSPARENT),
                        store: g::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(g::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(g::Operations {
                        load: g::LoadOp::Clear(1.),
                        store: g::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            let (verts, indices, count) = self.mesh.as_ref().unwrap();
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(0, verts.slice(..));
            pass.set_index_buffer(indices.slice(..), g::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..1);
        }
        #[cfg(not(target_os = "macos"))]
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            g::TexelCopyBufferInfo {
                buffer: &self.staging,
                layout: g::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.target.width() * 4),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
        self.queue.submit([encoder.finish()]);
        #[cfg(target_os = "macos")]
        frame.present();
        #[cfg(not(target_os = "macos"))]
        {
            let slice = self.staging.slice(..);
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            slice.map_async(g::MapMode::Read, move |res| {
                let _ = tx.send(res);
            });
            let _ = self.device.poll(g::Maintain::Wait);
            if !matches!(rx.recv(), Ok(Ok(()))) {
                return false;
            }
            pixels.copy_from_slice(&slice.get_mapped_range());
            self.staging.unmap();
        }
        true
    }
}
