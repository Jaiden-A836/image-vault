use image_vault::config::VaultPaths;
use image_vault::convert::{batch_convert, parse_format, ConvertOptions};
use image_vault::library::ImageLibrary;

#[test]
fn import_convert_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let paths = VaultPaths::under(dir.path().join("vault"));
    let mut library = ImageLibrary::open(paths).unwrap();

    let src = dir.path().join("sample.png");
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 20, 30, 255]));
    img.save(&src).unwrap();

    let id = library.import_file(&src).unwrap().expect("imported");
    let record = library.store.get_image(id).unwrap().unwrap();
    assert_eq!(record.width, 8);

    let out_dir = dir.path().join("export");
    std::fs::create_dir_all(&out_dir).unwrap();
    let options = ConvertOptions {
        format: parse_format("jpeg").unwrap(),
        jpeg_quality: 85,
    };
    let report = batch_convert(&library, &[id], &out_dir, &options);
    assert_eq!(report.converted.len(), 1);
    assert!(report.converted[0].exists());

    let reopened = image::open(&report.converted[0]).unwrap();
    assert_eq!(reopened.width(), 8);
}

#[test]
fn malformed_image_import_errors() {
    let dir = tempfile::tempdir().unwrap();
    let paths = VaultPaths::under(dir.path().join("vault"));
    let mut library = ImageLibrary::open(paths).unwrap();
    let bad = dir.path().join("bad.png");
    std::fs::write(&bad, b"not an image").unwrap();
    assert!(library.import_file(&bad).is_err());
}
