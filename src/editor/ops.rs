//! Simple image edit operations.

use image::{DynamicImage, GenericImageView, Rgba};

use crate::error::{VaultError, VaultResult};

#[derive(Debug, Clone)]
pub enum EditOp {
    Rotate90,
    Rotate180,
    Rotate270,
    FlipHorizontal,
    FlipVertical,
    Resize {
        width: u32,
        height: u32,
    },
    Crop {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    EraseRect {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
}

pub fn apply_op(base: &DynamicImage, op: &EditOp) -> VaultResult<DynamicImage> {
    match op {
        EditOp::Rotate90 => Ok(base.rotate90()),
        EditOp::Rotate180 => Ok(base.rotate180()),
        EditOp::Rotate270 => Ok(base.rotate270()),
        EditOp::FlipHorizontal => Ok(base.fliph()),
        EditOp::FlipVertical => Ok(base.flipv()),
        EditOp::Resize { width, height } => {
            if *width == 0 || *height == 0 {
                return Err(VaultError::Message("invalid resize dimensions".into()));
            }
            Ok(base.resize_exact(*width, *height, image::imageops::FilterType::Triangle))
        }
        EditOp::Crop {
            x,
            y,
            width,
            height,
        } => crop(base, *x, *y, *width, *height),
        EditOp::EraseRect {
            x,
            y,
            width,
            height,
        } => erase_rect(base, *x, *y, *width, *height),
    }
}

fn crop(base: &DynamicImage, x: u32, y: u32, width: u32, height: u32) -> VaultResult<DynamicImage> {
    if width == 0 || height == 0 {
        return Err(VaultError::Message("invalid crop size".into()));
    }
    let (bw, bh) = base.dimensions();
    if x + width > bw || y + height > bh {
        return Err(VaultError::Message("crop outside image bounds".into()));
    }
    Ok(base.crop_imm(x, y, width, height))
}

fn erase_rect(
    base: &DynamicImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> VaultResult<DynamicImage> {
    let mut rgba = base.to_rgba8();
    let (iw, ih) = rgba.dimensions();
    let x_end = x.saturating_add(width).min(iw);
    let y_end = y.saturating_add(height).min(ih);
    for py in y..y_end {
        for px in x..x_end {
            rgba.put_pixel(px, py, Rgba([0, 0, 0, 0]));
        }
    }
    Ok(DynamicImage::ImageRgba8(rgba))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;

    #[test]
    fn crop_and_erase() {
        let img =
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(4, 4, image::Rgba([9, 9, 9, 255])));
        let cropped = apply_op(
            &img,
            &EditOp::Crop {
                x: 1,
                y: 1,
                width: 2,
                height: 2,
            },
        )
        .unwrap();
        assert_eq!(cropped.dimensions(), (2, 2));
        let erased = apply_op(
            &img,
            &EditOp::EraseRect {
                x: 0,
                y: 0,
                width: 2,
                height: 2,
            },
        )
        .unwrap();
        assert_eq!(erased.to_rgba8().get_pixel(0, 0).0[3], 0);
    }
}
