//! Prepared terminal images, built off the UI thread and reused between frames.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use ratatui::layout::Size;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::Protocol;
use ratatui_image::Resize;

use crate::error::{VaultError, VaultResult};

/// Which part of the interface asked for the image. Each kind has its own budget, because a
/// full-size viewer picture costs far more than a thumbnail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderSlot {
    /// The preview beside the library list.
    Library,
    /// The large picture in the viewer.
    Viewer,
    /// One cell of the thumbnail grid.
    Thumb,
}

impl RenderSlot {
    /// Entries kept before the oldest is dropped.
    fn capacity(self) -> usize {
        match self {
            RenderSlot::Thumb => 160,
            RenderSlot::Library => 8,
            RenderSlot::Viewer => 6,
        }
    }
}

/// Where the pixels come from.
#[derive(Clone)]
pub enum Source {
    /// A file on disk, decoded on the worker thread.
    Path(PathBuf),
    /// An image already in memory, such as the document being edited.
    Image(Arc<DynamicImage>),
}

/// A rectangle in source pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// A marked region drawn onto the picture: the rest is dimmed and the region is outlined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlay {
    pub rect: PixelRect,
    /// Erase regions are outlined in red, crop regions in orange.
    pub erase: bool,
}

/// How to show a source: which part, how big, and what to draw on top.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub crop: Option<PixelRect>,
    pub overlay: Option<Overlay>,
    /// Enlarge a picture that is smaller than the area.
    pub upscale: bool,
}

type Key = (String, u16, u16);

#[derive(Default)]
struct Lru {
    map: HashMap<Key, Arc<Protocol>>,
    order: VecDeque<Key>,
}

#[derive(Default)]
pub struct ProtocolCache {
    thumbs: Mutex<Lru>,
    previews: Mutex<Lru>,
    viewer: Mutex<Lru>,
}

impl ProtocolCache {
    fn lru(&self, slot: RenderSlot) -> &Mutex<Lru> {
        match slot {
            RenderSlot::Thumb => &self.thumbs,
            RenderSlot::Library => &self.previews,
            RenderSlot::Viewer => &self.viewer,
        }
    }

    /// A prepared image, if it is ready. Never decodes.
    pub fn peek(&self, slot: RenderSlot, key: &str, cells: (u16, u16)) -> Option<Arc<Protocol>> {
        let guard = self.lru(slot).lock().ok()?;
        guard.map.get(&(key.to_string(), cells.0, cells.1)).cloned()
    }

    pub fn get_or_insert(
        &self,
        picker: &Picker,
        slot: RenderSlot,
        key: &str,
        source: &Source,
        view: &View,
        cells: (u16, u16),
    ) -> VaultResult<Arc<Protocol>> {
        if let Some(found) = self.peek(slot, key, cells) {
            return Ok(found);
        }
        let image = match source {
            Source::Path(path) => Arc::new(image::open(path)?),
            Source::Image(image) => Arc::clone(image),
        };
        let (shown, area) = compose(picker, &image, view, cells);
        let protocol = picker
            .new_protocol(shown, area, Resize::Fit(None))
            .map_err(|err| VaultError::Message(err.to_string()))?;
        let protocol = Arc::new(protocol);
        let entry = (key.to_string(), cells.0, cells.1);
        let mut guard = self
            .lru(slot)
            .lock()
            .map_err(|_| VaultError::Message("cache lock poisoned".into()))?;
        if guard
            .map
            .insert(entry.clone(), Arc::clone(&protocol))
            .is_none()
        {
            guard.order.push_back(entry);
        }
        while guard.order.len() > slot.capacity() {
            if let Some(old) = guard.order.pop_front() {
                guard.map.remove(&old);
            }
        }
        Ok(protocol)
    }

    pub fn clear(&self) {
        for lru in [&self.thumbs, &self.previews, &self.viewer] {
            if let Ok(mut guard) = lru.lock() {
                guard.map.clear();
                guard.order.clear();
            }
        }
    }
}

/// Size in pixels that `width`×`height` takes when fitted inside a `box_w`×`box_h` box.
pub fn fit_pixels(width: u32, height: u32, box_w: u32, box_h: u32, upscale: bool) -> (u32, u32) {
    if width == 0 || height == 0 || box_w == 0 || box_h == 0 {
        return (1, 1);
    }
    let mut scale = (box_w as f64 / width as f64).min(box_h as f64 / height as f64);
    if !upscale {
        scale = scale.min(1.0);
    }
    (
        ((width as f64 * scale).round() as u32).max(1),
        ((height as f64 * scale).round() as u32).max(1),
    )
}

/// Crop, fit to the cell area at the terminal's pixel density, and draw the overlay.
/// Returns the picture and the cell area it occupies.
fn compose(
    picker: &Picker,
    image: &DynamicImage,
    view: &View,
    cells: (u16, u16),
) -> (DynamicImage, Size) {
    let font = picker.font_size();
    let (font_w, font_h) = ((font.width).max(1) as u32, (font.height).max(1) as u32);
    let cropped = match view.crop {
        Some(rect) => {
            let (iw, ih) = image.dimensions();
            let x = rect.x.min(iw.saturating_sub(1));
            let y = rect.y.min(ih.saturating_sub(1));
            let w = rect.width.max(1).min(iw - x);
            let h = rect.height.max(1).min(ih - y);
            image.crop_imm(x, y, w, h)
        }
        None => image.clone(),
    };
    let (cw, ch) = cropped.dimensions();
    let (target_w, target_h) = fit_pixels(
        cw,
        ch,
        cells.0 as u32 * font_w,
        cells.1 as u32 * font_h,
        view.upscale,
    );
    let filter = if target_w >= cw {
        FilterType::Triangle
    } else {
        FilterType::Lanczos3
    };
    let mut shown = if (target_w, target_h) == (cw, ch) {
        cropped
    } else {
        cropped.resize_exact(target_w, target_h, filter)
    };
    if let Some(overlay) = view.overlay {
        let origin = view.crop.map_or((0, 0), |c| (c.x, c.y));
        shown = draw_overlay(shown, overlay, origin, (cw, ch));
    }
    let area = Size::new(
        target_w.div_ceil(font_w).clamp(1, cells.0.max(1) as u32) as u16,
        target_h.div_ceil(font_h).clamp(1, cells.1.max(1) as u32) as u16,
    );
    (shown, area)
}

/// Dim everything outside the region and outline the region.
fn draw_overlay(
    image: DynamicImage,
    overlay: Overlay,
    origin: (u32, u32),
    source_size: (u32, u32),
) -> DynamicImage {
    let mut rgba: RgbaImage = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let scale_x = width as f64 / source_size.0.max(1) as f64;
    let scale_y = height as f64 / source_size.1.max(1) as f64;
    let left = ((overlay.rect.x.saturating_sub(origin.0)) as f64 * scale_x) as u32;
    let top = ((overlay.rect.y.saturating_sub(origin.1)) as f64 * scale_y) as u32;
    let right = (left + (overlay.rect.width as f64 * scale_x).ceil() as u32).min(width);
    let bottom = (top + (overlay.rect.height as f64 * scale_y).ceil() as u32).min(height);
    let outline = if overlay.erase {
        Rgba([220, 70, 60, 255])
    } else {
        Rgba([230, 126, 60, 255])
    };
    for y in 0..height {
        for x in 0..width {
            let inside = x >= left && x < right && y >= top && y < bottom;
            let pixel = rgba.get_pixel_mut(x, y);
            if !inside {
                pixel.0[0] = (pixel.0[0] as u32 * 35 / 100) as u8;
                pixel.0[1] = (pixel.0[1] as u32 * 35 / 100) as u8;
                pixel.0[2] = (pixel.0[2] as u32 * 35 / 100) as u8;
            }
            let on_edge =
                inside && (x < left + 2 || x + 2 >= right || y < top + 2 || y + 2 >= bottom);
            if on_edge {
                *pixel = outline;
            }
        }
    }
    DynamicImage::ImageRgba8(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_a_wide_picture_by_width() {
        assert_eq!(fit_pixels(2000, 1000, 400, 400, false), (400, 200));
    }

    #[test]
    fn does_not_enlarge_unless_asked() {
        assert_eq!(fit_pixels(100, 50, 400, 400, false), (100, 50));
        assert_eq!(fit_pixels(100, 50, 400, 400, true), (400, 200));
    }

    #[test]
    fn overlay_dims_outside_and_marks_the_region() {
        let base =
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(20, 20, Rgba([200, 200, 200, 255])));
        let overlay = Overlay {
            rect: PixelRect {
                x: 5,
                y: 5,
                width: 10,
                height: 10,
            },
            erase: false,
        };
        let out = draw_overlay(base, overlay, (0, 0), (20, 20)).to_rgba8();
        assert_eq!(out.get_pixel(0, 0).0[0], 70);
        assert_eq!(out.get_pixel(5, 5).0, [230, 126, 60, 255]);
        assert_eq!(out.get_pixel(10, 10).0, [200, 200, 200, 255]);
    }
}
