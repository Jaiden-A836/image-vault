use image::ImageFormat;
use image_vault::convert::{convert_file, parse_format, ConvertOptions};
use ratatui::layout::Rect;
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::Resize;

#[test]
fn halfblocks_fallback_encodes_without_a_graphics_protocol() {
    let mut picker = Picker::from_fontsize((8, 16));
    picker.set_protocol_type(ProtocolType::Halfblocks);
    assert_eq!(picker.protocol_type(), ProtocolType::Halfblocks);
    let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        4,
        4,
        image::Rgba([200, 80, 40, 255]),
    ));
    picker
        .new_protocol(img, Rect::new(0, 0, 8, 4), Resize::Fit(None))
        .expect("halfblocks protocol");
}

#[test]
fn png_transparency_survives_png_conversion() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("alpha.png");
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 8, 7, 0]));
    img.save(&src).unwrap();
    let dest = dir.path().join("out.png");
    convert_file(
        &src,
        &dest,
        &ConvertOptions {
            format: parse_format("png").unwrap(),
            jpeg_quality: 90,
        },
    )
    .unwrap();
    let out = image::open(&dest).unwrap().to_rgba8();
    assert_eq!(out.get_pixel(0, 0).0[3], 0);
}

#[test]
fn jpeg_bmp_gif_round_trip_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src.png");
    image::RgbImage::from_pixel(6, 5, image::Rgb([1, 2, 3]))
        .save(&src)
        .unwrap();
    for (name, fmt) in [
        ("jpeg", ImageFormat::Jpeg),
        ("bmp", ImageFormat::Bmp),
        ("gif", ImageFormat::Gif),
    ] {
        let dest = dir.path().join(format!("out.{name}"));
        convert_file(
            &src,
            &dest,
            &ConvertOptions {
                format: fmt,
                jpeg_quality: 80,
            },
        )
        .expect(name);
        let opened = image::open(&dest).unwrap();
        assert_eq!(opened.width(), 6, "{name}");
        assert_eq!(opened.height(), 5, "{name}");
    }
}

#[test]
fn webp_tiff_and_ico_round_trip_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([4, 5, 6, 255]))
        .save(&src)
        .unwrap();
    for (name, fmt) in [
        ("webp", ImageFormat::WebP),
        ("tiff", ImageFormat::Tiff),
        ("ico", ImageFormat::Ico),
    ] {
        let dest = dir.path().join(format!("out.{name}"));
        convert_file(
            &src,
            &dest,
            &ConvertOptions {
                format: fmt,
                jpeg_quality: 80,
            },
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        let opened = image::open(&dest).unwrap_or_else(|e| panic!("reopen {name}: {e}"));
        assert_eq!(opened.width(), 16, "{name}");
        assert_eq!(opened.height(), 16, "{name}");
    }
}
