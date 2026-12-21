//! The cursor shapes of a segment, and the cursor layer of a frame.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use br_core::MediaTime;
use br_project::tracks::{CursorIndex, CursorKind};

use crate::RenderError;
use crate::compositor::CursorDraw;
use crate::cursor::CursorTrack;
use crate::cursor_art::{CursorImage, DESIGN_SIZE, VectorCursor};
use crate::layout::Layout;
use crate::mapping::CaptureMapping;

/// Vector cursors are drawn at most this large (canvas pixels).
const MAX_RASTER: u32 = 512;

#[derive(Debug)]
enum Source {
    /// Re-drawn at the size it is shown at. `box_px` is the physical size of
    /// the 32-unit design box: the captured bitmap's width when there is
    /// one (it reflects the user's cursor size setting), else 32 times the
    /// display scale.
    Vector { cursor: VectorCursor, box_px: f64 },
    /// The captured bitmap, one image pixel per physical pixel.
    Bitmap(Arc<CursorImage>),
}

/// How standard shapes are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorArt {
    /// Our vector drawings for standard shapes, captured bitmaps otherwise.
    Substitute,
    /// The captured bitmaps for every shape (what was on screen, as is).
    Captured,
}

#[derive(Debug)]
pub struct CursorSet {
    shapes: HashMap<u16, Source>,
    rasters: HashMap<(u16, u32), Arc<CursorImage>>,
}

impl CursorSet {
    /// Loads the shapes of `index`; bitmap paths are relative to `bundle_root`.
    /// A shape whose bitmap cannot be read is skipped with a warning (it is
    /// not drawn) rather than failing the whole segment.
    pub fn load(index: &CursorIndex, bundle_root: &Path, art: CursorArt) -> Self {
        let mut shapes = HashMap::new();
        for shape in &index.cursors {
            let bitmap = shape.image.as_ref().and_then(|path| {
                let file = bundle_root.join(path.as_str());
                std::fs::read(&file)
                    .map_err(|e| RenderError::Image(format!("{}: {e}", file.display())))
                    .and_then(|bytes| CursorImage::from_png(&bytes, shape.hotspot))
                    .inspect_err(|e| tracing::warn!("cursor {}: {e}", shape.id))
                    .ok()
            });
            let vector = match art {
                CursorArt::Substitute => VectorCursor::standard(shape.kind),
                CursorArt::Captured => None,
            };
            let source = match (vector, bitmap) {
                (Some(cursor), bitmap) => Source::Vector {
                    box_px: bitmap.map_or(DESIGN_SIZE * shape.scale.get(), |b| f64::from(b.width)),
                    cursor,
                },
                (None, Some(bitmap)) => Source::Bitmap(Arc::new(bitmap)),
                (None, None) => {
                    if shape.kind != CursorKind::Custom || shape.image.is_some() {
                        tracing::warn!("cursor {} ({:?}) has no usable image", shape.id, shape.kind);
                    }
                    continue;
                }
            };
            shapes.insert(shape.id, source);
        }
        Self {
            shapes,
            rasters: HashMap::new(),
        }
    }

    /// The image for shape `id` shown at `physical_to_canvas` canvas pixels
    /// per physical pixel, and its canvas pixels per image pixel.
    pub fn image(&mut self, id: u16, physical_to_canvas: f64) -> Option<(Arc<CursorImage>, f64)> {
        match self.shapes.get(&id)? {
            Source::Bitmap(image) => Some((Arc::clone(image), physical_to_canvas)),
            Source::Vector { cursor, box_px } => {
                let wanted = box_px * physical_to_canvas;
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "clamped to 1..=512"
                )]
                let size = wanted.round().clamp(1.0, f64::from(MAX_RASTER)) as u32;
                let image = self
                    .rasters
                    .entry((id, size))
                    .or_insert_with(|| Arc::new(cursor.raster(size)));
                Some((Arc::clone(image), wanted / f64::from(size)))
            }
        }
    }
}

/// The cursor layer at `time`: the pointer from `track`, mapped into the
/// video by `mapping`, placed on the canvas by `layout`, enlarged by
/// `cursor_scale` about its hotspot. `None` while hidden, outside the
/// captured area, or of an unknown shape.
pub fn cursor_at(
    time: MediaTime,
    track: &CursorTrack,
    mapping: &CaptureMapping,
    layout: &Layout,
    set: &mut CursorSet,
    cursor_scale: f64,
) -> Option<CursorDraw> {
    let pointer = track.at(time)?;
    let shape = pointer.shape?;
    let video = mapping.to_video(time, pointer.x, pointer.y);
    if !video.inside {
        return None;
    }
    let (image, scale) = set.image(shape, video.scale * layout.scale() * cursor_scale)?;
    let (x, y) = layout.video_to_canvas(video.x, video.y);
    Some(CursorDraw {
        image,
        x,
        y,
        scale,
        opacity: 1.0,
    })
}
