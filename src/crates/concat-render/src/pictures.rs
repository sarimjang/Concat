// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The frame of a module drawn on the GPU, from a [`PicturePlan`].
//!
//! What is drawn, in which order and where it lands is worked out in f64 by
//! [`concat_core::picture`]. Here that is only carried out: a shader works
//! out how much of each px a layer covers, and what of its picture is there.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use concat_core::picture::{
    Budget, PIXEL_BYTES, PicturePlan, ROW_ALIGN, Refusal, Schedule, Step, row_bytes,
};

use crate::gpu::{DEVICE_WAIT, Opened, WORK, buffers_failed_since};

const _: () = assert!(ROW_ALIGN == wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as u64);

/// A finished frame, before any of it is encoded.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    /// Its width and height in px.
    pub size: [u32; 2],
    /// Linear, premultiplied red, green, blue and alpha, row by row.
    pub pixels: Vec<[f32; 4]>,
}

/// Why there is no frame. There is never one that is black or half done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureError {
    /// This machine has nothing to draw on.
    NoDevice,
    /// What it has cannot draw this.
    Unsupported(String),
    /// The frame takes more than it may, or than the device has room for.
    Limit(String),
    /// What was to be drawn is not a plan.
    InvalidPlan(String),
    /// The device failed, and this renderer with it: only a new one can go on.
    Device(String),
}

impl std::fmt::Display for PictureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PictureError::NoDevice => f.write_str("there is no GPU or software adapter to draw on"),
            PictureError::Unsupported(why)
            | PictureError::Limit(why)
            | PictureError::InvalidPlan(why)
            | PictureError::Device(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for PictureError {}

impl From<Refusal> for PictureError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Invalid(why) => PictureError::InvalidPlan(why),
            Refusal::Limit(why) => PictureError::Limit(why),
        }
    }
}

/// The numbers of one layer, the same at every px: the constants of its left,
/// right, top and bottom edge, their factors of x and of y, its ink, and for
/// each axis of its picture the constant, x and y of what is read and how
/// many px wide that is.
const NUMBERS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4,
    3 => Float32x4, 4 => Float32x4, 5 => Float32x4
];
const NUMBERS_BYTES: u64 = 6 * 16;

const SHADER: &str = r#"
struct Layer {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) edges: vec4<f32>,
    @location(1) @interpolate(flat) edges_x: vec4<f32>,
    @location(2) @interpolate(flat) edges_y: vec4<f32>,
    @location(3) @interpolate(flat) ink: vec4<f32>,
    @location(4) @interpolate(flat) across: vec4<f32>,
    @location(5) @interpolate(flat) down: vec4<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;

// A triangle over the whole canvas: the scissor cuts it to the layer.
@vertex
fn vs(
    @builtin(vertex_index) corner: u32,
    @location(0) edges: vec4<f32>,
    @location(1) edges_x: vec4<f32>,
    @location(2) edges_y: vec4<f32>,
    @location(3) ink: vec4<f32>,
    @location(4) across: vec4<f32>,
    @location(5) down: vec4<f32>,
) -> Layer {
    let x = select(-1.0, 3.0, corner == 1u);
    let y = select(-1.0, 3.0, corner == 2u);
    return Layer(vec4(x, y, 0.0, 1.0), edges, edges_x, edges_y, ink, across, down);
}

// How much of the px is inside. Each edge is met half a px early and late,
// which for one along the axes is the area exactly.
fn coverage(layer: Layer) -> f32 {
    let at = layer.position.xy;
    let inside = min(layer.edges + layer.edges_x * at.x + layer.edges_y * at.y, vec4(0.5));
    let overlap = clamp(inside.xz + inside.yw, vec2(0.0), vec2(1.0));
    return overlap.x * overlap.y;
}

// What a px takes in along one axis of a picture n px long.
struct Span {
    low: f32,
    high: f32,
    first: i32,
    count: i32,
}

fn span(line: vec4<f32>, at: vec2<f32>, n: i32) -> Span {
    let middle = line.x + line.y * at.x + line.z * at.y;
    let end = f32(n);
    let low = max(middle - line.w * 0.5, 0.0);
    let high = min(middle + line.w * 0.5, end);
    if high <= low {
        // Past the picture: its outermost px.
        return Span(0.0, 0.0, i32(clamp(floor(middle), 0.0, end - 1.0)), 1);
    }
    let first = i32(floor(low));
    return Span(low, high, first, i32(ceil(high)) - first);
}

struct Read {
    px: i32,
    weight: f32,
}

fn read(span: Span, k: i32) -> Read {
    let length = span.high - span.low;
    let px = span.first + k;
    if length <= 0.0 {
        return Read(px, 1.0);
    }
    let part = min(f32(px + 1), span.high) - max(f32(px), span.low);
    return Read(px, part / length);
}

@fragment
fn fs_fill(layer: Layer) -> @location(0) vec4<f32> {
    return layer.ink * coverage(layer);
}

@fragment
fn fs_picture(layer: Layer) -> @location(0) vec4<f32> {
    let covered = coverage(layer);
    if covered <= 0.0 {
        return vec4(0.0);
    }
    let size = vec2<i32>(textureDimensions(picture));
    let across = span(layer.across, layer.position.xy, size.x);
    let down = span(layer.down, layer.position.xy, size.y);
    // Row by row: of thousands of small numbers added one by one f32 would lose
    // too much.
    var shown = vec4(0.0);
    for (var j = 0; j < down.count; j++) {
        let row = read(down, j);
        var sum = vec4(0.0);
        for (var i = 0; i < across.count; i++) {
            let column = read(across, i);
            sum += textureLoad(picture, vec2(column.px, row.px), 0) * column.weight;
        }
        shown += sum * row.weight;
    }
    return shown * layer.ink * covered;
}
"#;

/// Draws plans, one at a time.
pub struct PictureRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    fill: wgpu::RenderPipeline,
    picture: wgpu::RenderPipeline,
    /// What a canvas is read by another one through.
    source: wgpu::BindGroupLayout,
    uncaught: Arc<AtomicU64>,
    /// How many submissions it has sent off, the number each of them copies
    /// from `mark` to `seal` when it is done.
    sent: u64,
    mark: wgpu::Buffer,
    seal: wgpu::Buffer,
    made: u64,
    /// What went wrong with the device, if anything has.
    failed: Option<String>,
}

/// One texture a picture is drawn on.
struct Canvas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    source: wgpu::BindGroup,
}

impl PictureRenderer {
    /// One on a device of its own, chosen as [`crate::WgpuCompositor::new`]
    /// chooses.
    pub fn new() -> Result<Self, PictureError> {
        let opened = Opened::own_api_first(false).ok_or(PictureError::NoDevice)?;
        let Opened {
            device,
            queue,
            work,
            uncaught,
        } = opened;
        if work != WORK {
            let name = device.adapter_info().name;
            let why = format!("{name} cannot draw and blend in {WORK:?}");
            return Err(PictureError::Unsupported(why));
        }
        let made = caught(&device, &uncaught, || {
            let buffer = |size: u64, usage: wgpu::BufferUsages| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("concat picture seal"),
                    size,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            let mark = buffer(8, wgpu::BufferUsages::COPY_SRC);
            let seal = buffer(8 + PIXEL_BYTES, wgpu::BufferUsages::MAP_READ);
            Ok((pipelines(&device), mark, seal))
        });
        let ((source, [fill, picture]), mark, seal) = made.map_err(PictureError::Device)?;
        Ok(PictureRenderer {
            device,
            queue,
            fill,
            picture,
            source,
            uncaught,
            sent: 0,
            mark,
            seal,
            made: 0,
            failed: None,
        })
    }

    /// Draws `plan` within `budget`, and waits for it. What is refused is
    /// refused before anything is made. Once the device has failed, so does
    /// every plan after it.
    pub fn render(&mut self, plan: &PicturePlan, budget: Budget) -> Result<Rendered, PictureError> {
        if let Some(why) = &self.failed {
            return Err(PictureError::Device(why.clone()));
        }
        let limits = self.device.limits();
        let (side, buffer) = (limits.max_texture_dimension_2d, limits.max_buffer_size);
        let schedule = plan.schedule(budget, side, buffer)?;
        let size = plan.size;
        let Some(output) = schedule.output else {
            let pixels = vec![[0.0; 4]; size[0] as usize * size[1] as usize];
            return Ok(Rendered { size, pixels });
        };
        let numbers = numbers(&schedule);
        if numbers.len() as u64 > buffer {
            let needed = numbers.len();
            let why = format!("the layers need {needed} bytes, and {buffer} are allowed");
            return Err(PictureError::Limit(why));
        }
        let (device, uncaught) = (self.device.clone(), self.uncaught.clone());
        let drawn = caught(&device, &uncaught, || {
            self.draw(&schedule, &numbers, output, size)
        });
        match drawn {
            Ok(pixels) => Ok(Rendered { size, pixels }),
            Err(why) => {
                log::error!("a picture was not drawn: {why}");
                self.failed = Some(why.clone());
                Err(PictureError::Device(why))
            }
        }
    }

    /// Carries out `schedule` and reads back the canvas `output`.
    fn draw(
        &mut self,
        schedule: &Schedule,
        numbers: &[u8],
        output: usize,
        size: [u32; 2],
    ) -> Result<Vec<[f32; 4]>, String> {
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        let layers = self.buffer("concat picture layers", numbers.len() as u64, usage);
        self.queue.write_buffer(&layers, 0, numbers);
        let mut offsets = (0..).step_by(NUMBERS_BYTES as usize);
        let mut canvases: BTreeMap<usize, Canvas> = BTreeMap::new();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        // The canvas being drawn on. A pass has to end before the next begins.
        let mut open: Option<(usize, wgpu::RenderPass<'static>)> = None;
        for step in &schedule.steps {
            let draw = match step {
                Step::Draw(draw) => draw,
                Step::Finish(spare) => {
                    drop(open.take());
                    let next = self.device.create_command_encoder(&Default::default());
                    self.finish(std::mem::replace(&mut encoder, next), canvases.values())?;
                    for canvas in spare {
                        canvases.remove(canvas);
                    }
                    continue;
                }
            };
            if let Some(size) = draw.opens
                && !canvases.contains_key(&draw.canvas)
            {
                canvases.insert(draw.canvas, self.canvas(size));
            }
            let mut pass = match open.take() {
                Some((canvas, pass))
                    if canvas == draw.canvas && draw.opens.is_none() && !draw.new_pass =>
                {
                    pass
                }
                before => {
                    drop(before);
                    let canvas = &canvases[&draw.canvas];
                    begin(&mut encoder, canvas, draw.opens.is_some())
                }
            };
            match draw.source {
                None => pass.set_pipeline(&self.fill),
                Some(source) => {
                    pass.set_pipeline(&self.picture);
                    pass.set_bind_group(0, &canvases[&source].source, &[]);
                }
            }
            let [x0, y0, x1, y1] = draw.cover.pixels;
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            // Not by the number of an instance: OpenGL ES has no first one.
            let offset = offsets.next().expect("they do not end");
            pass.set_vertex_buffer(0, layers.slice(offset..offset + NUMBERS_BYTES));
            pass.draw(0..3, 0..1);
            open = Some((draw.canvas, pass));
        }
        drop(open);

        let row = row_bytes(size[0]);
        let usage = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ;
        let read_back = self.buffer("concat picture readback", row * u64::from(size[1]), usage);
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row as u32),
            rows_per_image: None,
        };
        let texture = &canvases[&output].texture;
        let to = wgpu::TexelCopyBufferInfo {
            buffer: &read_back,
            layout,
        };
        encoder.copy_texture_to_buffer(texture.as_image_copy(), to, texture.size());
        encoder.map_buffer_on_submit(&read_back, wgpu::MapMode::Read, .., |_| {});
        self.finish(encoder, canvases.values())?;
        let mapped = read_back.slice(..).get_mapped_range();
        let mapped = mapped.map_err(|error| format!("the frame could not be read: {error}"))?;
        let pixel = |px: &[u8; PIXEL_BYTES as usize]| {
            [0, 2, 4, 6].map(|at| half::f16::from_le_bytes([px[at], px[at + 1]]).to_f32())
        };
        // Past the last px of a row there may be more of it.
        let rows = mapped.chunks_exact(row as usize);
        let pixels = rows.flat_map(|row| {
            let (row, _) = row.as_chunks();
            row.iter().take(size[0] as usize).map(pixel)
        });
        Ok(pixels.collect())
    }

    /// Sends off what is recorded, for the canvases there are, and waits until
    /// it is done.
    fn finish<'a>(
        &mut self,
        mut encoder: wgpu::CommandEncoder,
        canvases: impl Iterator<Item = &'a Canvas>,
    ) -> Result<(), String> {
        self.sent += 1;
        self.queue
            .write_buffer(&self.mark, 0, &self.sent.to_le_bytes());
        // A px of each canvas goes first, or the number might be there before
        // they are drawn.
        for canvas in canvases {
            let to = wgpu::TexelCopyBufferInfo {
                buffer: &self.seal,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 8,
                    ..Default::default()
                },
            };
            let one = wgpu::Extent3d::default();
            encoder.copy_texture_to_buffer(canvas.texture.as_image_copy(), to, one);
        }
        encoder.copy_buffer_to_buffer(&self.mark, 0, &self.seal, 0, 8);
        self.queue.submit([encoder.finish()]);
        self.arrived()
    }

    /// Waits for the last submission, and for the number it was to leave.
    /// Metal gives up on work it takes for hung, and of that wgpu tells
    /// nothing: all there is to see is that it was not done.
    fn arrived(&self) -> Result<(), String> {
        let seal = self.seal.slice(..8);
        seal.map_async(wgpu::MapMode::Read, |_| {});
        let wait = wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(DEVICE_WAIT),
        };
        let waited = self.device.poll(wait);
        waited.map_err(|error| format!("not done within {DEVICE_WAIT:?}: {error}"))?;
        let left = seal.get_mapped_range();
        let left = left.map_err(|error| format!("the device is gone: {error}"))?;
        let done = *left == self.sent.to_le_bytes();
        drop(left);
        self.seal.unmap();
        if done {
            Ok(())
        } else {
            Err("the device gave up on the frame".to_owned())
        }
    }

    fn buffer(&mut self, label: &str, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.made += 1;
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        })
    }

    fn canvas(&mut self, [width, height]: [u32; 2]) -> Canvas {
        self.made += 1;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("concat picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: WORK,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let source = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("concat picture"),
            layout: &self.source,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        Canvas {
            texture,
            view,
            source,
        }
    }
}

/// Does `work` and returns what it made, unless the device had anything to
/// say against it.
fn caught<T>(
    device: &wgpu::Device,
    uncaught: &AtomicU64,
    work: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let before = uncaught.load(Ordering::Relaxed);
    // Metal can abort one of the submission's command buffers - a pass it
    // takes for hung - while wgpu still reports the submission done: the
    // seal in `arrived` is written by the last buffer, so it cannot see
    // an earlier pass that never landed (picture-output-v1 §7). The
    // patched wgpu-hal counts those buffers; a count that moved under
    // this plan means the frame is not what was asked for.
    let failed_before = wgpu_hal::failed_command_buffers();
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let made = work();
    let refused = pollster::block_on(validation.pop());
    let exhausted = pollster::block_on(memory.pop());
    if let Some(error) = exhausted.or(refused) {
        return Err(error.to_string());
    }
    if uncaught.load(Ordering::Relaxed) != before {
        return Err("the device reported an error meanwhile".to_owned());
    }
    if buffers_failed_since(failed_before) {
        return Err("a command buffer failed while drawing".to_owned());
    }
    made
}

/// The numbers of every layer, one after the other as they are drawn. Only
/// here do they become f32.
fn numbers(schedule: &Schedule) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(schedule.steps.len() * NUMBERS_BYTES as usize);
    for step in &schedule.steps {
        let Step::Draw(draw) = step else {
            continue;
        };
        let (ink, cover) = (&draw.ink, &draw.cover);
        let [across, down] = cover.reading.map_or([[0.0; 4]; 2], |reading| {
            [0, 1].map(|axis| {
                let line = reading.at[axis];
                [line.constant, line.x, line.y, reading.width[axis]]
            })
        });
        let parts = [
            cover.edges.map(|edge| edge.constant),
            cover.edges.map(|edge| edge.x),
            cover.edges.map(|edge| edge.y),
            *ink,
            across,
            down,
        ];
        let parts = parts.as_flattened().iter();
        bytes.extend(parts.flat_map(|part| (*part as f32).to_le_bytes()));
    }
    bytes
}

fn begin(
    encoder: &mut wgpu::CommandEncoder,
    canvas: &Canvas,
    clear: bool,
) -> wgpu::RenderPass<'static> {
    let load = if clear {
        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
    } else {
        wgpu::LoadOp::Load
    };
    let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("concat picture"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &canvas.view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.forget_lifetime()
}

/// The pipeline of a fill and that of a picture: one shader, so that both
/// cover a px alike.
fn pipelines(device: &wgpu::Device) -> (wgpu::BindGroupLayout, [wgpu::RenderPipeline; 2]) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("concat pictures"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let source = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("concat picture"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let pipeline = |label: &str, fragment: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: groups,
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: NUMBERS_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &NUMBERS,
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: WORK,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let fill = pipeline("concat fill", "fs_fill", &[]);
    let picture = pipeline("concat picture", "fs_picture", &[Some(&source)]);
    (source, [fill, picture])
}

#[cfg(test)]
mod tests;
