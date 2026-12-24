// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What there is to draw at one output frame: which pictures, and where each
//! goes. The drawing itself is not done here.

use concat_core::picture::{Layer, Picture, PicturePlan, Placement, Source, Unrepresentable};

use super::prepare::Does;
use super::{Evaluated, Prepared, Sample, VisualError, representability};

impl Prepared {
    /// Refuses a module whose output uses a node that nothing draws yet, at
    /// any frame and even if no frame would show it.
    pub fn check_drawable(&self) -> Result<(), VisualError> {
        for (step, occurrence) in self.steps.iter().zip(&self.ir.occurrences) {
            let does = step.as_ref().map(|step| &step.does);
            if let Some(Does::Undrawn | Does::Video(_) | Does::Mask(..)) = does {
                let (place, kind) = (occurrence.place(), &occurrence.kind);
                let why = format!("{place}: {kind} cannot be drawn yet");
                return Err(VisualError::UnsupportedCapability(why));
            }
        }
        Ok(())
    }

    /// Output frame `n` with what to draw for it, or `None` when the module
    /// is not on then. A node that hands on a picture has none of its own,
    /// and one that would show nothing has none at all.
    pub fn plan(&self, n: u64) -> Result<Option<(Sample, PicturePlan)>, VisualError> {
        self.check_drawable()?;
        let Some(sample) = self.sample(n)? else {
            return Ok(None);
        };
        let mut drawing = Drawing {
            of: self,
            sample: &sample,
            pictures: Vec::new(),
        };
        // The picture of each step, once it is known: which one, if any.
        let mut made: Vec<Option<Option<usize>>> = vec![None; self.steps.len()];
        let mut open = vec![self.output];
        while let Some(&at) = open.last() {
            if made[at].is_none() {
                let node = drawing.evaluated(at);
                // Nothing under a transparent one was worked out.
                let shown = node.transparent.is_none();
                let step = self.steps[at].as_ref().filter(|_| shown);
                let takes = step.map_or(&[][..], |step| &step.pictures);
                let waits = takes.iter().rev().filter(|from| made[**from].is_none());
                let before = open.len();
                open.extend(waits);
                if open.len() > before {
                    continue;
                }
                let taken: Vec<_> = takes.iter().filter_map(|from| made[*from]).collect();
                made[at] = Some(drawing.picture(node, &taken)?);
            }
            open.pop();
        }
        let plan = PicturePlan {
            size: self.context.extent,
            pictures: drawing.pictures,
            output: made[self.output].flatten(),
        };
        Ok(Some((sample, plan)))
    }
}

/// The plan of one sample while it is made.
struct Drawing<'a> {
    of: &'a Prepared,
    sample: &'a Sample,
    pictures: Vec<Picture>,
}

impl<'a> Drawing<'a> {
    fn evaluated(&self, at: usize) -> &'a Evaluated {
        let evaluated = &self.sample.evaluated;
        let found = evaluated.binary_search_by_key(&at, |node| node.occurrence);
        &evaluated[found.expect("a sample has all that its output shows")]
    }

    /// The picture of one node, given those of the ones it takes.
    fn picture(
        &mut self,
        node: &Evaluated,
        taken: &[Option<usize>],
    ) -> Result<Option<usize>, VisualError> {
        let at = node.occurrence;
        let step = self.of.steps[at].as_ref().expect("it is used");
        let number = |input: &str| {
            let found = node.scalars.iter().find(|(name, _)| *name == input);
            found.expect("its kind lists it").1
        };
        let first = || taken.iter().copied().flatten().next();
        let on = || step.surface.expect("its kind draws on one");
        let (size, layer) = match &step.does {
            Does::Rectangle(color) => {
                let layer = Layer {
                    source: Source::Fill {
                        size: [number("width"), number("height")],
                        color: *color,
                    },
                    placement: Placement {
                        position: [number("x"), number("y")],
                        ..Placement::IDENTITY
                    },
                    opacity: 1.0,
                };
                (on(), layer)
            }
            Does::Opacity => {
                let Some(of) = first() else {
                    return Ok(None);
                };
                let layer = Layer {
                    source: Source::Picture(of),
                    placement: Placement::IDENTITY,
                    opacity: number("amount"),
                };
                (self.pictures[of].size, layer)
            }
            Does::Ordered(_) | Does::List => {
                let mut layers = Vec::with_capacity(taken.len());
                for (item, (of, placement)) in taken.iter().zip(&node.placements).enumerate() {
                    let placement = Placement::from(*placement);
                    let layer = match of {
                        Some(of) => self.seen(
                            Layer {
                                source: Source::Picture(*of),
                                placement,
                                opacity: 1.0,
                            },
                            on(),
                        ),
                        None if placement.is_finite() => Ok(None),
                        None => Err(Unrepresentable),
                    };
                    // An item of a list is put there by a node of its own.
                    layers.extend(layer.map_err(|e| match step.does {
                        Does::List => self.refused(step.pictures[item], "", e),
                        _ => self.refused(at, &format!(": items[{item}]"), e),
                    })?);
                }
                return Ok(self.add(on(), layers));
            }
            // All others only hand on what they take.
            _ => return Ok(first()),
        };
        let layer = self.seen(layer, size);
        let layer = layer.map_err(|e| self.refused(at, "", e))?;
        Ok(self.add(size, Vec::from_iter(layer)))
    }

    /// `layer` unless nothing of it would be seen on a canvas of that size.
    fn seen(&self, layer: Layer, on: [u32; 2]) -> Result<Option<Layer>, Unrepresentable> {
        let cover = layer.cover(on, |of| Some(self.pictures[of].size))?;
        Ok(cover.map(|_| layer))
    }

    /// One more picture, unless there is nothing on it.
    fn add(&mut self, size: [u32; 2], layers: Vec<Layer>) -> Option<usize> {
        if layers.is_empty() {
            return None;
        }
        self.pictures.push(Picture { size, layers });
        Some(self.pictures.len() - 1)
    }

    fn refused(&self, at: usize, item: &str, why: Unrepresentable) -> VisualError {
        let place = self.of.ir.occurrences[at].place();
        let place = format!("sample {}: {place}{item}", self.sample.n);
        representability(why.to_string()).at(&place)
    }
}
