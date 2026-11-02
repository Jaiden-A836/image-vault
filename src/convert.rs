//! Format conversion and batch export.

use std::fs;
use std::path::{Path, PathBuf};

use image::ImageFormat;

use crate::error::{VaultError, VaultResult};
use crate::library::ImageLibrary;

#[derive(Debug, Clone)]
pub struct ConvertOptions {
    pub format: ImageFormat,
    pub jpeg_quality: u8,
}

#[derive(Debug, Default)]
pub struct ConvertReport {
    pub converted: Vec<PathBuf>,
    pub errors: Vec<(PathBuf, String)>,
}

pub fn parse_format(name: &str) -> Option<ImageFormat> {
    match name.to_ascii_lowercase().as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "gif" => Some(ImageFormat::Gif),
        "webp" => Some(ImageFormat::WebP),
        "bmp" => Some(ImageFormat::Bmp),
        "tiff" | "tif" => Some(ImageFormat::Tiff),
        "ico" => Some(ImageFormat::Ico),
        _ => None,
    }
}

pub fn supported_format_names() -> &'static [&'static str] {
    &["png", "jpeg", "gif", "webp", "bmp", "tiff", "ico"]
}

/// Returns a path that does not replace an existing file.
pub fn unique_output_path(dest: &Path) -> PathBuf {
    if !dest.exists() {
        return dest.to_path_buf();
    }
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    let stem = dest
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("export");
    let ext = dest.extension().and_then(|s| s.to_str()).unwrap_or("img");
    for n in 2..10_000 {
        let candidate = parent.join(format!("{stem}-{n}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{stem}-dup.{ext}"))
}

pub fn convert_file(source: &Path, dest: &Path, options: &ConvertOptions) -> VaultResult<()> {
    let img = image::open(source)?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    match options.format {
        ImageFormat::Jpeg => {
            let rgb = img.to_rgb8();
            let mut file = fs::File::create(dest)?;
            let mut encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, options.jpeg_quality);
            encoder.encode(
                &rgb,
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )?;
        }
        _ => {
            img.save_with_format(dest, options.format)?;
        }
    }
    Ok(())
}

pub fn batch_convert(
    library: &ImageLibrary,
    ids: &[uuid::Uuid],
    output_dir: &Path,
    options: &ConvertOptions,
) -> ConvertReport {
    let mut report = ConvertReport::default();
    for id in ids {
        let Some(record) = library.store.get_image(*id).ok().flatten() else {
            continue;
        };
        let src = library.absolute_path(&record.relative_path);
        let ext = format!("{:?}", options.format)
            .to_lowercase()
            .trim_start_matches("imageformat::")
            .to_string();
        let stem = Path::new(&record.original_filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("image");
        let dest = unique_output_path(&output_dir.join(format!("{stem}.{ext}")));
        match convert_file(&src, &dest, options) {
            Ok(()) => report.converted.push(dest),
            Err(e) => report.errors.push((src, e.to_string())),
        }
    }
    report
}

pub fn export_edited(source: &Path, dest: &Path, options: &ConvertOptions) -> VaultResult<()> {
    convert_file(source, dest, options)
}

pub fn image_format_from_record(format: &str) -> ImageFormat {
    parse_format(format).unwrap_or(ImageFormat::Png)
}

pub fn default_dest_name(original: &str, format: ImageFormat) -> String {
    let stem = Path::new(original)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("export");
    let ext = match format {
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Png => "png",
        ImageFormat::Gif => "gif",
        ImageFormat::WebP => "webp",
        ImageFormat::Bmp => "bmp",
        ImageFormat::Tiff => "tiff",
        ImageFormat::Ico => "ico",
        _ => "png",
    };
    format!("{stem}.{ext}")
}

pub fn validate_quality(q: u8) -> u8 {
    q.clamp(1, 100)
}

pub fn ensure_output_path(path: &Path) -> VaultResult<()> {
    if path.exists() && path.is_dir() {
        return Err(VaultError::Message("output path is a directory".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_formats() {
        assert_eq!(parse_format("PNG"), Some(ImageFormat::Png));
        assert_eq!(parse_format("unknown"), None);
    }

    #[test]
    fn unique_output_does_not_replace_existing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.png");
        std::fs::write(&path, b"keep").unwrap();
        let next = unique_output_path(&path);
        assert_ne!(next, path);
        assert!(!next.exists());
        std::fs::write(&path, b"keep").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"keep");
    }
}
