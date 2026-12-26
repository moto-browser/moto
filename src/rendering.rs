// SPDX-License-Identifier: MPL-2.0

//! Handles all the rendering logic for Moto, particularly as it relates
//! to rendering the webviews from Servo.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use iced::event::Event;
use iced::mouse::Cursor;
use iced::wgpu::Origin3d;
use iced::wgpu::TextureAspect::All;
use iced::widget::Action;
use iced::widget::shader::{Pipeline, Primitive, Program, Viewport};
use iced::window::Id as IcedWindowId;
use iced::{Rectangle, wgpu};
use servo::RenderingContext;

use crate::{MotoMessage, MotoState};

// The GL/wgpu rendering logic for Moto
// This is technically not the most efficient (there's prior art for 0-copy GPU stuff)
// But I've only *just* got a grasp on this as-is and it works far better
// than the naive approach of shuttling pixels into an Iced image handle every frame

const SERVO_SHADER: &str = "struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: VsOut;
    // Fullscreen triangle
    out.position = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@group(0) @binding(0) var frame_texture: texture_2d<f32>;
@group(0) @binding(1) var frame_sampler: sampler;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(frame_texture, frame_sampler, in.uv);
}";

/// A frame from Servo to be rendered
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[derive(Default)]
pub struct SharedFrame {
    latest: Mutex<Option<Frame>>,
    free: Mutex<Vec<Vec<u8>>>,
}

impl SharedFrame {
    pub fn take_buffer(&self, len: usize) -> Vec<u8> {
        let mut free = self.free.lock().unwrap();
        let mut buf = free.pop().unwrap_or_default();
        buf.resize(len, 0);
        buf
    }

    pub fn publish(&self, frame: Frame) {
        *self.latest.lock().unwrap() = Some(frame);
    }

    pub fn take_frame(&self) -> Option<Frame> {
        self.latest.lock().unwrap().take()
    }

    pub fn recycle(&self, pixels: Vec<u8>) {
        self.free.lock().unwrap().push(pixels);
    }
}

pub struct ServoProgram {
    pub frame: Arc<SharedFrame>,
    pub viewport_size: Rc<Cell<(u32, u32)>>,
    pub window_id: IcedWindowId,
}

impl Program<MotoMessage> for ServoProgram {
    type State = ();
    type Primitive = ServoPrimitive;

    fn update(
        &self,
        _state: &mut Self::State,
        _event: &Event,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Option<Action<MotoMessage>> {
        let size = (bounds.width.round() as u32, bounds.height.round() as u32);
        if self.viewport_size.replace(size) == size {
            return None;
        }

        Some(Action::publish(MotoMessage::ViewportResized(
            (size.0, size.1),
            self.window_id,
        )))
    }

    fn draw(&self, _: &(), _: Cursor, _: Rectangle) -> ServoPrimitive {
        ServoPrimitive {
            frame: self.frame.clone(),
            window_id: self.window_id,
        }
    }
}

pub struct ServoPrimitive {
    pub frame: Arc<SharedFrame>,
    pub window_id: IcedWindowId,
}

impl Primitive for ServoPrimitive {
    type Pipeline = ServoPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _bounds: &Rectangle,
        _viewport: &Viewport,
    ) {
        let Some(frame) = self.frame.take_frame() else {
            return;
        };
        let size = pipeline.sizes.entry(self.window_id).or_insert((1, 1));
        let bind_group = pipeline
            .bind_groups
            .entry(self.window_id)
            .or_insert_with(|| {
                // 1x1 placeholder so bind group is always valid
                let (texture, view) = create_frame_texture(device, pipeline.texel_format, 1, 1);
                pipeline.textures.insert(self.window_id, texture);
                pipeline.has_frames.insert(self.window_id, false);
                create_bind_group(device, &pipeline.layout, &view, &pipeline.sampler)
            });
        let (texture, has_frame) = (
            pipeline
                .textures
                .get_mut(&self.window_id)
                .expect("Failed to get window texture!"),
            pipeline
                .has_frames
                .get_mut(&self.window_id)
                .expect("Failed to get window has_frame flag!"),
        );
        if *size != (frame.width, frame.height) {
            let (new_texture, view) =
                create_frame_texture(device, pipeline.texel_format, frame.width, frame.height);
            *bind_group = create_bind_group(device, &pipeline.layout, &view, &pipeline.sampler);
            *texture = new_texture;
            *size = (frame.width, frame.height);
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: All,
            },
            &frame.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(frame.width * 4),
                rows_per_image: Some(frame.height),
            },
            wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            },
        );
        *has_frame = true;
        self.frame.recycle(frame.pixels);
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let (bind_group, has_frame) = (
            pipeline.bind_groups.get(&self.window_id),
            pipeline.has_frames.get(&self.window_id),
        );
        if bind_group.is_none() || has_frame.is_some_and(|f| !*f) {
            return false;
        }

        render_pass.set_pipeline(&pipeline.render_pipeline);
        render_pass.set_bind_group(0, bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

#[derive(Debug)]
pub struct ServoPipeline {
    texel_format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    render_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    textures: HashMap<IcedWindowId, wgpu::Texture>,
    bind_groups: HashMap<IcedWindowId, wgpu::BindGroup>,
    sizes: HashMap<IcedWindowId, (u32, u32)>,
    has_frames: HashMap<IcedWindowId, bool>,
}

impl Pipeline for ServoPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("moto.servo_frame.shader"),
            source: wgpu::ShaderSource::Wgsl(SERVO_SHADER.into()),
        });

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("moto.servo_frame.bind_group_layout"),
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

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("moto.servo_frame.pipeline_layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("moto.servo_frame.sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("moto.servo_frame.pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let texel_format = if format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        Self {
            texel_format,
            layout,
            render_pipeline,
            sampler,
            textures: HashMap::new(),
            bind_groups: HashMap::new(),
            sizes: HashMap::new(),
            has_frames: HashMap::new(),
        }
    }
}

fn create_frame_texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("moto.servo_frame.texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    (texture, view)
}

fn create_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("moto.servo_frame.bind_group"),
        layout,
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

impl std::fmt::Debug for ServoPrimitive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServoPrimitive").finish_non_exhaustive()
    }
}

pub fn render_servo(state: &mut MotoState, window_id: IcedWindowId) {
    let window = state
        .windows
        .get_mut(&window_id)
        .expect("Failed to get window!");
    let shared = window.frame.clone();
    let gl = window.rendering_context.gleam_gl_api();

    window
        .rendering_context
        .make_current()
        .expect("Failed to make rendering context current");
    window.rendering_context.prepare_for_rendering();

    // Capture surface FBO that will be rendered into
    let mut fbo = [0];
    unsafe {
        gl.get_integer_v(gleam::gl::FRAMEBUFFER_BINDING, &mut fbo);
    }

    let Some(webview) = window.focused_webview.and_then(|w| state.webviews.get(&w)) else {
        return;
    };
    webview.paint();

    let size = window.rendering_context.size();
    let mut pixels = shared.take_buffer(size.width as usize * size.height as usize * 4);

    gl.bind_framebuffer(gleam::gl::FRAMEBUFFER, fbo[0] as u32);
    gl.read_pixels_into_buffer(
        0,
        0,
        size.width as i32,
        size.height as i32,
        gleam::gl::RGBA,
        gleam::gl::UNSIGNED_BYTE,
        &mut pixels,
    );

    shared.publish(Frame {
        width: size.width,
        height: size.height,
        pixels,
    });

    window.frame_dirty.set(false);
}
