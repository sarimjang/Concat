// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The picture of a module as data: which layers go on which canvas, where
//! and how strongly, with everything about drawing them that needs no GPU.
//!
//! Every [`Picture`] is a transparent canvas of a fixed size with its layers
//! over each other, so a group is finished before anything is done to it.
//! Where a layer lands is worked out here in f64 and handed on as a few
//! numbers a shader only has to add up; so are the order of drawing, what is
//! held in memory at any time, and the final sRGB bytes.

use std::collections::BTreeMap;

/// A frame to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct PicturePlan {
    /// Its width and height in px.
    pub size: [u32; 2],
    /// Every picture it takes. One only draws those before it.
    pub pictures: Vec<Picture>,
    /// The picture that is the frame; `None` leaves all of it transparent.
    pub output: Option<usize>,
}

/// A transparent canvas and what is laid over it, from the bottom up.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Its width and height in px. Nothing is drawn past them.
    pub size: [u32; 2],
    /// Its layers.
    pub layers: Vec<Layer>,
}

/// One thing laid over a canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    /// What it is.
    pub source: Source,
    /// Where it goes.
    pub placement: Placement,
    /// From 0 to 1, over all of it at once.
    pub opacity: f64,
}

/// What a layer shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// A rectangle of one colour.
    Fill {
        /// Its width and height in px.
        size: [f64; 2],
        /// Red, green and blue as sRGB encodes them, and an alpha they are
        /// not multiplied by.
        color: [f64; 4],
    },
    /// The picture of that number.
    Picture(usize),
}

/// Where a source goes on a canvas, x before y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// In px of the canvas.
    pub position: [f64; 2],
    /// The point of the source that scaling and turning leave in place, in
    /// px of the source.
    pub pivot: [f64; 2],
    /// Below 0 it mirrors.
    pub scale: [f64; 2],
    /// In degrees, clockwise.
    pub rotation_deg: f64,
}

/// How much one frame may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// Of canvases and the buffer the frame is read back through, held at
    /// one time.
    pub bytes: u64,
    /// Of px gone over and px read for them, in all.
    pub reads: u64,
}

/// Why a plan is not drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// It is not a plan.
    Invalid(String),
    /// It takes more than there may be.
    Limit(String),
}

/// Where a layer lands is past what the numbers of a shader hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unrepresentable;

/// `constant + x * px across + y * px down`, at a point of the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// At the top left corner of the canvas.
    pub constant: f64,
    /// For each px to the right.
    pub x: f64,
    /// For each px down.
    pub y: f64,
}

/// How a layer lands on a canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    /// The first column and row it may touch, and the ones past the last.
    pub pixels: [u32; 4],
    /// How far inside its left, right, top and bottom edge a point is, in px
    /// of the canvas.
    pub edges: [Line; 4],
    /// The size its picture is first made on a canvas between, which is then
    /// read in its place; none if that is not needed.
    pub through: Option<[u32; 2]>,
    /// How its picture is read; none for a fill.
    pub reading: Option<Reading>,
    /// What it counts against [`Budget::reads`].
    pub reads: u64,
}

/// Which part of the canvas it reads a px shows, across and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// The middle of that part, in px of the canvas that is read.
    pub at: [Line; 2],
    /// Its width and height: 1 unless the picture is made smaller.
    pub width: [f64; 2],
}

/// How to draw a plan: every step a renderer takes, and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    /// The steps, in order.
    pub steps: Vec<Step>,
    /// The canvas to read back at the end; none if the frame is transparent.
    pub output: Option<usize>,
    /// The most that is held at one time, of what [`Budget::bytes`] counts.
    pub bytes: u64,
    /// All that [`Budget::reads`] counts.
    pub reads: u64,
}

/// One step of a [`Schedule`].
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Lay one layer over a canvas.
    Draw(Box<Draw>),
    /// Send off all of the above, wait until it is done, and let go of these
    /// canvases: until then what they take is not free.
    Finish(Vec<usize>),
}

/// One layer to lay over a canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    /// The number of the canvas.
    pub canvas: usize,
    /// For the first layer of a picture its size: the canvas is made if there
    /// is none of that number, and cleared.
    pub opens: Option<[u32; 2]>,
    /// The canvas its picture is on; none for a fill.
    pub source: Option<usize>,
    /// The linear, premultiplied colour of a fill, or what to multiply a
    /// picture by, with the opacity in it.
    pub ink: [f64; 4],
    /// Where it lands.
    pub cover: Cover,
}

/// What each row of the buffer a frame is read back through is a multiple of
/// in bytes, as wgpu asks for.
pub const ROW_ALIGN: u64 = 256;

/// What a px of a canvas takes: four 16-bit floats.
pub const PIXEL_BYTES: u64 = 8;

/// How long such a row is for a frame that many px wide.
pub fn row_bytes(width: u32) -> u64 {
    (u64::from(width) * PIXEL_BYTES).next_multiple_of(ROW_ALIGN)
}

/// A placed source narrower than this, in px, is not there. At most it would
/// change a byte of the frame by 0.06.
const LEAST_SIDE: f64 = 1.0 / 65_536.0;

/// The constant of an edge is held to this either way. No canvas is as wide,
/// so what is covered stays the same.
const MOST_EDGE: f64 = 1_048_576.0;

/// How many px a px takes in along one axis at most. Nothing reads those in
/// parallel, and a device that is at one px for some 50 ms is taken for hung:
/// an M5 Pro reads 400,000 in that time, which is far less than a large
/// picture has. One made smaller than this is made smaller in steps.
const MOST_TAKEN: u32 = 128;

/// How much of what [`Budget::reads`] counts is sent off at once. A system
/// takes a device that is at one piece of work for seconds for hung.
const MOST_AT_ONCE: u64 = 1 << 28;

impl Placement {
    /// Where it already is.
    pub const IDENTITY: Placement = Placement {
        position: [0.0; 2],
        pivot: [0.0; 2],
        scale: [1.0; 2],
        rotation_deg: 0.0,
    };

    /// `T(position) * T(pivot) * R(rotation) * S(scale) * T(-pivot)` as
    /// `[a, b, c, d, e, f]`, for `x' = a x + b y + e` and `y' = c x + d y + f`.
    pub fn matrix(&self) -> [f64; 6] {
        let ([x, y], [u, v], [sx, sy]) = (self.position, self.pivot, self.scale);
        let (sin, cos) = sin_cos_deg(self.rotation_deg);
        let [a, b, c, d] = [cos * sx, -sin * sy, sin * sx, cos * sy];
        let e = x + u - (a * u + b * v);
        let f = y + v - (c * u + d * v);
        [a, b, c, d, e, f]
    }

    /// Whether its matrix is finite; with a number in it that is not, it
    /// never is.
    pub fn is_finite(&self) -> bool {
        self.matrix().iter().all(|part| part.is_finite())
    }
}

/// The sine and cosine of an angle in degrees: exactly 0, 1 or -1 at every
/// quarter turn, so that a turned picture keeps its px.
fn sin_cos_deg(degrees: f64) -> (f64, f64) {
    let within = degrees % 360.0;
    match within {
        0.0 => (0.0, 1.0),
        90.0 | -270.0 => (1.0, 0.0),
        180.0 | -180.0 => (0.0, -1.0),
        270.0 | -90.0 => (-1.0, 0.0),
        _ => within.to_radians().sin_cos(),
    }
}

impl Line {
    fn all(&self, holds: impl Fn(f64) -> bool) -> bool {
        [self.constant, self.x, self.y].into_iter().all(holds)
    }
}

impl Layer {
    /// How it lands on a canvas of that size, or `None` if nothing of it
    /// would be seen there. `picture` tells the size of a picture, or `None`
    /// if that is transparent. This alone decides which layers are drawn.
    pub fn cover(
        &self,
        canvas: [u32; 2],
        picture: impl Fn(usize) -> Option<[u32; 2]>,
    ) -> Result<Option<Cover>, Unrepresentable> {
        let Placement {
            position, pivot, ..
        } = self.placement;
        if !self.placement.is_finite() {
            return Err(Unrepresentable);
        }
        let (sides, clear) = match self.source {
            Source::Fill { size, color } => (size, color[3] == 0.0),
            Source::Picture(of) => match picture(of) {
                Some(size) => (size.map(f64::from), false),
                None => return Ok(None),
            },
        };
        let scale = self.placement.scale;
        let (sin, cos) = sin_cos_deg(self.placement.rotation_deg);
        // The pivot on the canvas, and the way each axis of the source goes.
        let hub = [position[0] + pivot[0], position[1] + pivot[1]];
        let ways = [[cos, sin], [-sin, cos]];
        // Both edges are measured from the pivot. Were the far one taken from
        // the near one, a large scale would leave nothing of the position.
        let edges = [0, 1].map(|axis| {
            let (size, sign) = (scale[axis].abs(), scale[axis].signum());
            let [x, y] = ways[axis].map(|part| part * sign);
            let from_hub = -(hub[0] * x + hub[1] * y);
            let near = Line {
                constant: size * pivot[axis] + from_hub,
                x,
                y,
            };
            let far = Line {
                constant: size * (sides[axis] - pivot[axis]) - from_hub,
                x: -x,
                y: -y,
            };
            [near, far]
        });
        if !edges.iter().flatten().all(|line| line.all(f64::is_finite)) {
            return Err(Unrepresentable);
        }
        let placed = [0, 1].map(|axis| sides[axis] * scale[axis].abs());
        if placed.iter().any(|side| *side < LEAST_SIDE) {
            return Ok(None);
        }
        // How many px of each side there are to read.
        let mut from = sides;
        let reading = matches!(self.source, Source::Picture(_)).then(|| {
            let mut width = scale.map(|scale| (1.0 / scale.abs()).max(1.0));
            let at = [0, 1].map(|axis| {
                let (near, mut size) = (edges[axis][0], scale[axis].abs());
                let (side, most) = (sides[axis], f64::from(MOST_TAKEN));
                let taken = width[axis].min(side);
                if taken > most {
                    from[axis] = (most * side / taken).floor();
                    let part = width[axis] * (from[axis] / side);
                    // Rounded, it may come out a hair above.
                    let held = width[axis] <= side;
                    width[axis] = if held { part.min(most) } else { part };
                    size *= side / from[axis];
                }
                Line {
                    constant: near.constant / size,
                    x: near.x / size,
                    y: near.y / size,
                }
            });
            Reading { at, width }
        });
        let read = |holds: fn(f64) -> bool| {
            let lines = reading.iter().flat_map(|reading| reading.at);
            lines.into_iter().all(|line| line.all(holds))
        };
        if !read(f64::is_finite) {
            return Err(Unrepresentable);
        }
        if clear || self.opacity == 0.0 {
            return Ok(None);
        }
        // The box around it, half a px wider: past that no middle of a px is
        // near enough to be tinted.
        let ends = [0, 1].map(|axis| {
            let end = |at: f64| (at - pivot[axis]) * scale[axis];
            [end(0.0), end(sides[axis])]
        });
        let mut pixels = [0; 4];
        for axis in [0, 1] {
            let reach = |pick: fn(f64, f64) -> f64| {
                let along = |of: usize| {
                    let [a, b] = ends[of].map(|end| end * ways[of][axis]);
                    pick(a, b)
                };
                hub[axis] + along(0) + along(1)
            };
            let most = f64::from(canvas[axis]);
            let first = (reach(f64::min) - 0.5).floor().max(0.0);
            let past = (reach(f64::max) + 0.5).ceil().min(most);
            if first >= past {
                return Ok(None);
            }
            // Both are whole and on the canvas.
            (pixels[axis], pixels[axis + 2]) = (first as u32, past as u32);
        }
        if !read(|part| (part as f32).is_finite()) {
            return Err(Unrepresentable);
        }
        let [x0, y0, x1, y1] = pixels.map(u64::from);
        let boxed = (x1 - x0) * (y1 - y0);
        // Turned, most of the box may be empty: a px there costs little.
        let across = f64::from(canvas[0]).hypot(canvas[1].into());
        let [w, h] = placed.map(|side| side.min(across) + 3.0);
        let covered = (w * h).min(boxed as f64);
        let each = reading.map_or(0, |reading| reading.each(from));
        let hold = |mut line: Line| {
            line.constant = line.constant.clamp(-MOST_EDGE, MOST_EDGE);
            line
        };
        let [[left, right], [top, bottom]] = edges;
        Ok(Some(Cover {
            pixels,
            edges: [left, right, top, bottom].map(hold),
            // Whole, and smaller than the picture.
            through: (from != sides).then(|| from.map(|side| side as u32)),
            reading,
            reads: boxed.saturating_add((covered * each as f64).ceil() as u64),
        }))
    }

    /// What its colour is multiplied by, or for a fill what it is.
    fn ink(&self) -> [f64; 4] {
        match self.source {
            Source::Fill {
                color: [r, g, b, a],
                ..
            } => {
                let [r, g, b] = [r, g, b].map(|c| srgb_to_linear(c) * a);
                [r, g, b, a].map(|c| c * self.opacity)
            }
            Source::Picture(_) => [self.opacity; 4],
        }
    }

    /// The picture it shows, if it does.
    fn shows(&self) -> Option<usize> {
        match self.source {
            Source::Picture(of) => Some(of),
            Source::Fill { .. } => None,
        }
    }
}

impl Reading {
    /// How many px one px reads at most, of a canvas of that size.
    fn each(&self, size: [f64; 2]) -> u64 {
        let along = |axis: usize| (self.width[axis].ceil() + 1.0).min(size[axis]);
        (along(0) * along(1)) as u64
    }
}

impl Cover {
    /// All of a canvas of the size `to` by all of a picture of the size
    /// `from`: each px is the mean of its part of that.
    fn whole(from: [u32; 2], to: [u32; 2]) -> Cover {
        let from = from.map(f64::from);
        let width = [0, 1].map(|axis| from[axis] / f64::from(to[axis]));
        let line = |constant, x, y| Line { constant, x, y };
        let reading = Reading {
            at: [line(0.0, width[0], 0.0), line(0.0, 0.0, width[1])],
            width,
        };
        let px = u64::from(to[0]) * u64::from(to[1]);
        Cover {
            pixels: [0, 0, to[0], to[1]],
            edges: [line(MOST_EDGE, 0.0, 0.0); 4],
            through: None,
            reading: Some(reading),
            reads: px + px * reading.each(from),
        }
    }
}

impl PicturePlan {
    /// Refuses what is not a plan, whether or not the frame shows it.
    pub fn check(&self) -> Result<(), Refusal> {
        let invalid = |what: String| Err(Refusal::Invalid(what));
        let empty = |size: [u32; 2]| size.contains(&0);
        if empty(self.size) {
            return invalid(format!("the frame is {:?} px", self.size));
        }
        let unit = |c: &f64| (0.0..=1.0).contains(c);
        for (at, picture) in self.pictures.iter().enumerate() {
            if empty(picture.size) {
                return invalid(format!("picture {at} is {:?} px", picture.size));
            }
            for (number, layer) in picture.layers.iter().enumerate() {
                let (placement, opacity) = (&layer.placement, &layer.opacity);
                let wrong = match &layer.source {
                    Source::Picture(of) if *of >= at => {
                        Some(format!("it shows picture {of}, which is not before it"))
                    }
                    Source::Fill { size, .. }
                        if !size.iter().all(|side| side.is_finite() && *side > 0.0) =>
                    {
                        Some(format!("it is {size:?} px"))
                    }
                    Source::Fill { color, .. } if !color.iter().all(unit) => {
                        Some(format!("{color:?} is not a colour"))
                    }
                    _ if !unit(opacity) => Some(format!("its opacity is {opacity}")),
                    _ if !placement.is_finite() => {
                        Some(format!("{Unrepresentable}: {placement:?}"))
                    }
                    _ => None,
                };
                if let Some(wrong) = wrong {
                    return invalid(format!("picture {at}, layer {number}: {wrong}"));
                }
            }
        }
        let Some(output) = self.output else {
            return Ok(());
        };
        match self.pictures.get(output) {
            None => invalid(format!("there is no picture {output} to put out")),
            Some(picture) if picture.size != self.size => invalid(format!(
                "the frame is {:?} px, and its picture {output} is {:?}",
                self.size, picture.size
            )),
            Some(_) => Ok(()),
        }
    }

    /// How to draw it within `budget` on a device whose canvases may be
    /// `side` px wide and high and whose buffers `buffer` bytes. All that is
    /// refused is refused here, before anything is made. In no step does a px
    /// read more than 129 x 129.
    pub fn schedule(&self, budget: Budget, side: u32, buffer: u64) -> Result<Schedule, Refusal> {
        self.check()?;
        let layers = self.landed()?;
        let output = self.output.filter(|output| !layers[*output].is_empty());
        // What the frame takes: how many layers show each of these pictures.
        let mut uses = vec![0usize; layers.len()];
        let mut used: Vec<usize> = output.into_iter().collect();
        let mut next = 0;
        while let Some(&at) = used.get(next) {
            for of in layers[at].iter().filter_map(|(layer, _)| layer.shows()) {
                if uses[of] == 0 {
                    used.push(of);
                }
                uses[of] += 1;
            }
            next += 1;
        }
        // A frame with nothing on it is held to the same as any other of its
        // size, or a module would be refused only once something shows.
        let sizes = used.iter().map(|at| self.pictures[*at].size);
        for size in sizes.chain([self.size]) {
            let widest = size[0].max(size[1]).into();
            limit("a canvas of", "px a side", widest, side.into())?;
        }
        let read_back = u128::from(row_bytes(self.size[0])) * u128::from(self.size[1]);
        limit("a read back buffer of", "bytes", read_back, buffer.into())?;
        let Some(output) = output else {
            return Ok(Schedule {
                steps: Vec::new(),
                output: None,
                bytes: 0,
                reads: 0,
            });
        };

        let mut store = Store {
            most: budget.bytes.into(),
            ..Store::default()
        };
        // The canvas of each picture that has one, and which are finished.
        let mut canvas = vec![None; layers.len()];
        let mut done = vec![false; layers.len()];
        // Each picture that is being drawn, and which of its layers is next.
        let mut open = vec![(output, 0)];
        while let Some((at, next)) = open.last_mut() {
            let at = *at;
            let Some((layer, cover)) = layers[at].get(*next) else {
                done[at] = true;
                open.pop();
                continue;
            };
            let of = layer.shows();
            if let Some(of) = of.filter(|of| !done[*of]) {
                open.push((of, 0));
                continue;
            }
            *next += 1;
            let mut source = of.and_then(|of| canvas[of]);
            // The canvas the picture is made smaller on. One such step does
            // for any that is up to 128 x 128 px a side.
            let mut between: Option<(usize, [u32; 2])> = None;
            if let (Some(of), Some(to)) = (of, cover.through) {
                let mut from = self.pictures[of].size;
                while from != to {
                    let next = [0, 1].map(|axis| from[axis].div_ceil(MOST_TAKEN).max(to[axis]));
                    let on = store.take(next);
                    store.draw(Box::new(Draw {
                        canvas: on,
                        opens: Some(next),
                        source,
                        ink: [1.0; 4],
                        cover: Cover::whole(from, next),
                    }));
                    if let Some((before, size)) = between.replace((on, next)) {
                        store.give(before, size);
                    }
                    (source, from) = (Some(on), next);
                }
            }
            let size = self.pictures[at].size;
            let opens = canvas[at].is_none().then_some(size);
            let on = *canvas[at].get_or_insert_with(|| store.take(size));
            store.draw(Box::new(Draw {
                canvas: on,
                opens,
                source,
                ink: layer.ink(),
                cover: *cover,
            }));
            if let Some((between, size)) = between {
                store.give(between, size);
            }
            if let Some(of) = of {
                uses[of] -= 1;
                if uses[of] == 0 {
                    store.give(canvas[of].expect("it is drawn"), self.pictures[of].size);
                }
            }
        }
        limit("to read", "px", store.read, budget.reads.into())?;
        store.reserve(read_back);
        limit("canvases of", "bytes", store.needed, store.most)?;
        Ok(Schedule {
            steps: store.steps,
            output: canvas[output],
            // Neither is above what it was just held to.
            bytes: store.peak as u64,
            reads: store.read as u64,
        })
    }

    /// The layers of each picture that are drawn, with where they land.
    fn landed(&self) -> Result<Vec<Vec<(&Layer, Cover)>>, Refusal> {
        let mut landed: Vec<Vec<(&Layer, Cover)>> = Vec::with_capacity(self.pictures.len());
        for (at, picture) in self.pictures.iter().enumerate() {
            let mut layers = Vec::with_capacity(picture.layers.len());
            for (number, layer) in picture.layers.iter().enumerate() {
                let size = |of: usize| (!landed[of].is_empty()).then(|| self.pictures[of].size);
                let cover = layer.cover(picture.size, size).map_err(|why| {
                    let placement = layer.placement;
                    let told = format!("picture {at}, layer {number}: {why}: {placement:?}");
                    Refusal::Invalid(told)
                })?;
                layers.extend(cover.map(|cover| (layer, cover)));
            }
            landed.push(layers);
        }
        Ok(landed)
    }
}

fn limit(what: &str, unit: &str, needed: u128, most: u128) -> Result<(), Refusal> {
    if needed <= most {
        return Ok(());
    }
    let told = format!("the frame needs {what} {needed} {unit}, and {most} are allowed");
    Err(Refusal::Limit(told))
}

/// The steps so far, and the canvases there are after them. Bytes are counted
/// in u128, which no number of canvases can overflow.
#[derive(Default)]
struct Store {
    steps: Vec<Step>,
    /// How many canvases have had a number.
    made: usize,
    /// Those let go of since the last [`Step::Finish`], by their size.
    spare: BTreeMap<[u32; 2], Vec<usize>>,
    /// What all of them take, and of that the ones still in use.
    held: u128,
    live: u128,
    /// The most there may be, the most there was, and the most there has to
    /// be however often the work is sent off.
    most: u128,
    peak: u128,
    needed: u128,
    /// What all steps read, and of that what was added since the last
    /// [`Step::Finish`].
    read: u128,
    reads: u64,
}

impl Store {
    fn bytes([w, h]: [u32; 2]) -> u128 {
        u128::from(w) * u128::from(h) * u128::from(PIXEL_BYTES)
    }

    /// A canvas of that size: a spare one, or a new one.
    fn take(&mut self, size: [u32; 2]) -> usize {
        if let Some(canvas) = self.spare.get_mut(&size).and_then(Vec::pop) {
            self.live += Self::bytes(size);
            self.needed = self.needed.max(self.live);
            return canvas;
        }
        self.reserve(Self::bytes(size));
        self.made += 1;
        self.made - 1
    }

    /// Makes room, by letting go of what is spare if there is none.
    fn reserve(&mut self, bytes: u128) {
        if self.held + bytes > self.most {
            self.finish();
        }
        self.held += bytes;
        self.live += bytes;
        self.peak = self.peak.max(self.held);
        self.needed = self.needed.max(self.live);
    }

    fn give(&mut self, canvas: usize, size: [u32; 2]) {
        self.live -= Self::bytes(size);
        self.spare.entry(size).or_default().push(canvas);
    }

    fn draw(&mut self, draw: Box<Draw>) {
        let reads = draw.cover.reads;
        if self.reads > 0 && self.reads.saturating_add(reads) > MOST_AT_ONCE {
            self.finish();
        }
        self.reads = self.reads.saturating_add(reads);
        self.read += u128::from(reads);
        self.steps.push(Step::Draw(draw));
    }

    fn finish(&mut self) {
        let mut spare: Vec<usize> = std::mem::take(&mut self.spare)
            .into_values()
            .flatten()
            .collect();
        spare.sort_unstable();
        self.steps.push(Step::Finish(spare));
        self.held = self.live;
        self.reads = 0;
    }
}

impl std::fmt::Display for Unrepresentable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("where it lands is past what numbers can hold")
    }
}

impl std::error::Error for Unrepresentable {}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Refusal::Invalid(why) | Refusal::Limit(why)) = self;
        f.write_str(why)
    }
}

impl std::error::Error for Refusal {}

/// An sRGB-encoded component as linear light.
pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light as an sRGB-encoded component, held to 0 and 1.
fn linear_to_srgb(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Linear, premultiplied pixels as sRGB bytes that are not premultiplied.
/// One whose alpha rounds to 0 is 0 throughout.
pub fn encode_srgb(pixels: &[[f32; 4]]) -> Vec<[u8; 4]> {
    let byte = |c: f64| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let encode = |pixel: &[f32; 4]| {
        let [r, g, b, a] = pixel.map(f64::from);
        let alpha = byte(a);
        if alpha == 0 {
            return [0; 4];
        }
        let [r, g, b] = [r, g, b].map(|c| byte(linear_to_srgb(c / a)));
        [r, g, b, alpha]
    };
    pixels.iter().map(encode).collect()
}

#[cfg(test)]
mod tests;
