//! Cursor shapes: identification, image capture and de-duplication.
//!
//! A shape is captured once. Later sightings are resolved by handle, and new
//! handles with the same image (animated cursors, apps reloading the same
//! cursor) are resolved by image hash, so a cursor that does not change never
//! touches the disk again.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use br_core::PhysicalPoint;
use br_project::BundlePath;
use br_project::tracks::{CursorIndex, CursorKind, CursorShape};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GdiFlush, GetObjectW, HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DI_NORMAL, DrawIconEx, GetIconInfo, HICON, ICONINFO, IDC_APPSTARTING, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_HELP,
    IDC_IBEAM, IDC_NO, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, IDC_WAIT, LoadCursorW,
};
use windows::core::PCWSTR;

use crate::{HIDDEN_CURSOR, InputError};

/// A captured cursor image, straight (not premultiplied) RGBA.
struct CursorImage {
    width: u32,
    height: u32,
    hotspot: [u32; 2],
    rgba: Vec<u8>,
}

pub(crate) struct CursorCache {
    by_handle: HashMap<usize, u16>,
    by_image: HashMap<u64, u16>,
    standard: Vec<(usize, CursorKind)>,
    index: CursorIndex,
    next_id: u16,
    /// Where PNGs go on disk, and the same directory as a bundle path.
    dir: PathBuf,
    bundle_dir: String,
    dirty: bool,
    exported: u64,
}

impl CursorCache {
    pub(crate) fn new(dir: PathBuf, bundle_dir: String) -> Self {
        let ids = [
            (IDC_ARROW, CursorKind::Arrow),
            (IDC_IBEAM, CursorKind::Text),
            (IDC_HAND, CursorKind::Pointer),
            (IDC_WAIT, CursorKind::Wait),
            (IDC_APPSTARTING, CursorKind::Progress),
            (IDC_CROSS, CursorKind::Crosshair),
            (IDC_SIZEALL, CursorKind::Move),
            (IDC_NO, CursorKind::NotAllowed),
            (IDC_HELP, CursorKind::Help),
            (IDC_SIZENS, CursorKind::ResizeNs),
            (IDC_SIZEWE, CursorKind::ResizeEw),
            (IDC_SIZENWSE, CursorKind::ResizeNwse),
            (IDC_SIZENESW, CursorKind::ResizeNesw),
        ];
        let standard = ids
            .into_iter()
            // SAFETY: loads a shared system cursor; the handle needs no release.
            .filter_map(|(id, kind): (PCWSTR, CursorKind)| unsafe { LoadCursorW(None, id) }.ok().map(|h| (h.0 as usize, kind)))
            .collect();
        Self {
            by_handle: HashMap::new(),
            by_image: HashMap::new(),
            standard,
            index: CursorIndex::default(),
            next_id: 1,
            dir,
            bundle_dir,
            dirty: false,
            exported: 0,
        }
    }

    /// The id of the cursor `handle`, capturing its image the first time.
    /// `at` (the cursor position) gives the display scale of the image.
    pub(crate) fn resolve(&mut self, handle: usize, visible: bool, at: PhysicalPoint) -> Result<u16, InputError> {
        if !visible || handle == 0 {
            return Ok(HIDDEN_CURSOR);
        }
        if let Some(&id) = self.by_handle.get(&handle) {
            return Ok(id);
        }
        let kind = self
            .standard
            .iter()
            .find(|(h, _)| *h == handle)
            .map_or(CursorKind::Custom, |(_, k)| *k);
        let Some(image) = capture(handle) else {
            // Unreadable (destroyed between poll and capture): keep the kind, no image.
            return Ok(self.register(handle, None, kind, [0, 0], at, None));
        };
        let mut hasher = DefaultHasher::new();
        (kind as u8, image.width, image.height, image.hotspot, &image.rgba).hash(&mut hasher);
        let digest = hasher.finish();
        if let Some(&id) = self.by_image.get(&digest) {
            self.by_handle.insert(handle, id);
            return Ok(id);
        }

        let id = self.next_id;
        let file = format!("{id:04}.png");
        let png = encode_png(&image)?;
        br_project::write_atomically(&self.dir.join(&file), &png)?;
        let path =
            BundlePath::new(format!("{}/{file}", self.bundle_dir)).map_err(|e| InputError::Invalid(e.to_string()))?;
        self.exported += 1;
        Ok(self.register(handle, Some(digest), kind, image.hotspot, at, Some(path)))
    }

    fn register(
        &mut self,
        handle: usize,
        digest: Option<u64>,
        kind: CursorKind,
        hotspot: [u32; 2],
        at: PhysicalPoint,
        image: Option<BundlePath>,
    ) -> u16 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1).min(HIDDEN_CURSOR - 1);
        self.by_handle.insert(handle, id);
        if let Some(d) = digest {
            self.by_image.insert(d, id);
        }
        // A custom cursor without an image would fail validation: record it as an arrow.
        let kind = if kind == CursorKind::Custom && image.is_none() {
            CursorKind::Arrow
        } else {
            kind
        };
        self.index.cursors.push(CursorShape {
            id,
            kind,
            hotspot,
            image,
            scale: br_platform::win32::scale_at(at),
        });
        self.dirty = true;
        id
    }

    /// The index, if it changed since the last call.
    pub(crate) fn take_dirty_index(&mut self) -> Option<&CursorIndex> {
        std::mem::take(&mut self.dirty).then_some(&self.index)
    }

    pub(crate) fn exported(&self) -> u64 {
        self.exported
    }

    pub(crate) fn shapes(&self) -> usize {
        self.index.cursors.len()
    }
}

/// Renders the cursor on black and on white to recover colour and alpha for
/// every cursor type (alpha, colour or monochrome).
fn capture(handle: usize) -> Option<CursorImage> {
    let icon = HICON(handle as *mut _);
    let mut info = ICONINFO::default();
    // SAFETY: `info` is a valid out-pointer; the bitmaps it returns are deleted below.
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;
    let (width, height) = bitmap_size(&info);
    let hotspot = [info.xHotspot, info.yHotspot];
    for bitmap in [info.hbmColor, info.hbmMask] {
        if !bitmap.is_invalid() {
            // SAFETY: GetIconInfo created these bitmaps for us to delete.
            let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
        }
    }
    if width == 0 || height == 0 || width > 512 || height > 512 {
        return None;
    }
    let on_black = render(icon, width, height, 0x00)?;
    let on_white = render(icon, width, height, 0xFF)?;

    let mut rgba = Vec::with_capacity(on_black.len());
    let byte = |v: i32| u8::try_from(v.clamp(0, 255)).unwrap_or(u8::MAX);
    for (b, w) in on_black.chunks_exact(4).zip(on_white.chunks_exact(4)) {
        // alpha = 1 - (white - black); colour = black / alpha (BGRA in, RGBA out).
        let alpha = 255 - (i32::from(w[1]) - i32::from(b[1])).clamp(0, 255);
        let straight = |c: u8| {
            if alpha == 0 {
                0
            } else {
                byte(i32::from(c) * 255 / alpha)
            }
        };
        rgba.extend_from_slice(&[straight(b[2]), straight(b[1]), straight(b[0]), byte(alpha)]);
    }
    Some(CursorImage {
        width,
        height,
        hotspot,
        rgba,
    })
}

fn bitmap_size(info: &ICONINFO) -> (u32, u32) {
    let (bitmap, monochrome) = if info.hbmColor.is_invalid() {
        (info.hbmMask, true)
    } else {
        (info.hbmColor, false)
    };
    let mut bm = BITMAP::default();
    // SAFETY: `bm` is a BITMAP and its size is passed.
    let written = unsafe {
        GetObjectW(
            HGDIOBJ(bitmap.0),
            i32::try_from(size_of::<BITMAP>()).unwrap_or(0),
            Some((&raw mut bm).cast()),
        )
    };
    if written == 0 {
        return (0, 0);
    }
    let width = u32::try_from(bm.bmWidth).unwrap_or(0);
    let height = u32::try_from(bm.bmHeight).unwrap_or(0);
    // A monochrome cursor stacks its AND and XOR masks vertically.
    (width, if monochrome { height / 2 } else { height })
}

/// Draws the cursor into a top-down 32-bit DIB filled with `background`.
fn render(icon: HICON, width: u32, height: u32, background: u8) -> Option<Vec<u8>> {
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: i32::try_from(width).ok()?,
        biHeight: -i32::try_from(height).ok()?, // top-down
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let info = BITMAPINFO {
        bmiHeader: header,
        ..Default::default()
    };
    let len = width as usize * height as usize * 4;
    let (w, h) = (info.bmiHeader.biWidth, -info.bmiHeader.biHeight);
    // SAFETY: plain constructor; released below.
    let dc = unsafe { CreateCompatibleDC(None) };
    let mut bits = std::ptr::null_mut();
    // SAFETY: `info` describes a 32-bit top-down DIB; `bits` receives its memory.
    let Ok(dib) = (unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) }) else {
        // SAFETY: created above.
        let _ = unsafe { DeleteDC(dc) };
        return None;
    };
    // SAFETY: selects our DIB into our DC; the previous object is restored below.
    let previous = unsafe { SelectObject(dc, HGDIOBJ(dib.0)) };
    // SAFETY: the DIB section owns `len` writable bytes at `bits`.
    unsafe { std::ptr::write_bytes(bits.cast::<u8>(), background, len) };
    // SAFETY: draws the cursor into our DC.
    let drawn = unsafe { DrawIconEx(dc, 0, 0, icon, w, h, 0, None, DI_NORMAL) }.is_ok();
    // SAFETY: makes the drawing visible in the DIB memory.
    let _ = unsafe { GdiFlush() };
    // SAFETY: `len` bytes at `bits` stay valid until the DIB is deleted below.
    let pixels = drawn.then(|| unsafe { std::slice::from_raw_parts(bits.cast::<u8>(), len) }.to_vec());
    // SAFETY: restores the DC and releases what this function created.
    unsafe { SelectObject(dc, previous) };
    // SAFETY: as above.
    let _ = unsafe { DeleteObject(HGDIOBJ(dib.0)) };
    // SAFETY: as above.
    let _ = unsafe { DeleteDC(dc) };
    pixels
}

fn encode_png(image: &CursorImage) -> Result<Vec<u8>, InputError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| InputError::Invalid(e.to_string()))?;
    writer
        .write_image_data(&image.rgba)
        .map_err(|e| InputError::Invalid(e.to_string()))?;
    writer.finish().map_err(|e| InputError::Invalid(e.to_string()))?;
    Ok(out)
}
