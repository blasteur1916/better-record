//! The NV12 surfaces shared by the converter (writes) and the encoder (reads).
//! There are more only once the encoder falls behind: a recording would lose
//! pictures, and most never need them. A surface is busy from conversion until
//! Media Foundation releases the sample built on it, so an asynchronous encoder
//! can never read a surface that is being overwritten.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use br_core::PhysicalSize;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_FLAG, D3D11_BIND_RENDER_TARGET, D3D11_BIND_VIDEO_ENCODER, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    ID3D11Device, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};

use super::win32;
use crate::{CodecError, nv12};

/// What the surfaces of a pool may take in memory, in bytes.
const MOST_BYTES: usize = 64 << 20;
/// Whatever their size, a pool never has more surfaces.
const MOST: usize = 16;

pub(crate) struct Nv12Pool {
    device: ID3D11Device,
    bind: D3D11_BIND_FLAG,
    /// Made in order, when first needed.
    surfaces: Vec<OnceLock<ID3D11Texture2D>>,
    busy: Vec<AtomicBool>,
    size: PhysicalSize,
}

fn create(device: &ID3D11Device, size: PhysicalSize, bind: D3D11_BIND_FLAG) -> Result<ID3D11Texture2D, CodecError> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: size.width,
        Height: size.height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_NV12,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind.0.cast_unsigned(),
        ..Default::default()
    };
    let mut texture = None;
    // SAFETY: `desc` is valid and no initial data is given.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) }.map_err(win32("CreateTexture2D(NV12)"))?;
    texture.ok_or(CodecError::Unsupported("CreateTexture2D returned no NV12 texture"))
}

impl Nv12Pool {
    pub(crate) fn new(device: &ID3D11Device, size: PhysicalSize, count: usize) -> Result<Self, CodecError> {
        // The encoder bind flag lets drivers skip an internal copy; not every
        // device accepts it, so fall back to render target only.
        let bind = if create(device, size, D3D11_BIND_RENDER_TARGET | D3D11_BIND_VIDEO_ENCODER).is_ok() {
            D3D11_BIND_RENDER_TARGET | D3D11_BIND_VIDEO_ENCODER
        } else {
            D3D11_BIND_RENDER_TARGET
        };
        let most = (MOST_BYTES / nv12::nv12_len(size).max(1)).clamp(count, MOST.max(count));
        let surfaces: Vec<OnceLock<_>> = (0..most).map(|_| OnceLock::new()).collect();
        for surface in &surfaces[..count] {
            let _ = surface.set(create(device, size, bind)?);
        }
        let busy = (0..most).map(|_| AtomicBool::new(false)).collect();
        Ok(Self {
            device: device.clone(),
            bind,
            surfaces,
            busy,
            size,
        })
    }

    /// How many surfaces there can be.
    pub(crate) fn most(&self) -> usize {
        self.surfaces.len()
    }

    pub(crate) fn size(&self) -> PhysicalSize {
        self.size
    }

    /// Fails for one that was never needed. Those before one that was are
    /// always there.
    pub(crate) fn surface(&self, slot: usize) -> Result<&ID3D11Texture2D, CodecError> {
        self.surfaces
            .get(slot)
            .and_then(OnceLock::get)
            .ok_or(CodecError::Unsupported("unknown NV12 surface"))
    }

    /// A free surface, now marked busy, or `None` if all are in use.
    pub(crate) fn acquire(&self) -> Option<usize> {
        self.surfaces
            .iter()
            .zip(&self.busy)
            .take_while(|(surface, _)| surface.get().is_some())
            .position(|(_, busy)| {
                busy.compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
                    .is_ok()
            })
    }

    /// Like [`acquire`](Self::acquire), with one more surface if all are in
    /// use and there may be more.
    pub(crate) fn acquire_or_add(&self) -> Option<usize> {
        self.acquire().or_else(|| {
            let next = self.surfaces.iter().find(|s| s.get().is_none())?;
            let made = create(&self.device, self.size, self.bind)
                .inspect_err(|e| tracing::warn!("no more surfaces for the encoder: {e}"))
                .ok()?;
            let _ = next.set(made);
            self.acquire()
        })
    }

    pub(crate) fn release(&self, slot: usize) {
        if let Some(b) = self.busy.get(slot) {
            b.store(false, Ordering::Release);
        }
    }

    pub(crate) fn in_use(&self) -> usize {
        self.busy.iter().filter(|b| b.load(Ordering::Acquire)).count()
    }
}
