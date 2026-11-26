//! EXIF extraction and import pipeline.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use exif::{Reader, Tag};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::config::VaultPaths;
use crate::error::{VaultError, VaultResult};
use crate::library::db::MetadataStore;
use crate::library::models::ImageRecord;
use crate::library::storage::copy_into_library;

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tiff", "tif", "ico",
];

pub fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

pub struct ImportReport {
    pub imported: Vec<Uuid>,
    pub skipped: Vec<PathBuf>,
    pub duplicates: Vec<PathBuf>,
    pub errors: Vec<(PathBuf, String)>,
}

pub struct ImageLibrary {
    pub paths: VaultPaths,
    pub store: MetadataStore,
}

impl ImageLibrary {
    pub fn open(paths: VaultPaths) -> VaultResult<Self> {
        paths
            .ensure_dirs()
            .map_err(|e| VaultError::Message(e.to_string()))?;
        let store = MetadataStore::open(&paths.database)?;
        Ok(Self { paths, store })
    }

    pub fn absolute_path(&self, relative: &str) -> PathBuf {
        self.paths.images.join(relative)
    }

    pub fn import_file(&mut self, source: &Path) -> VaultResult<Option<Uuid>> {
        if !source.is_file() || !is_image_path(source) {
            return Ok(None);
        }
        let hash = file_sha256(source)?;
        if self.store.hash_owner(&hash)?.is_some() {
            return Err(VaultError::Message(format!("duplicate:{hash}")));
        }
        let imported_at = Utc::now();
        let (dest, relative) = copy_into_library(&self.paths, source, imported_at)?;
        match build_record(&dest, &relative, source, imported_at) {
            Ok(record) => {
                let id = record.id;
                self.store.insert_image(&record)?;
                self.store.remember_hash(&hash, id)?;
                Ok(Some(id))
            }
            Err(e) => {
                let _ = fs::remove_file(dest);
                Err(e)
            }
        }
    }

    pub fn import_paths(&mut self, sources: &[PathBuf]) -> ImportReport {
        let mut report = ImportReport {
            imported: Vec::new(),
            skipped: Vec::new(),
            duplicates: Vec::new(),
            errors: Vec::new(),
        };
        for path in sources {
            if path.is_dir() {
                let sub = self.import_directory(path);
                report.imported.extend(sub.imported);
                report.skipped.extend(sub.skipped);
                report.duplicates.extend(sub.duplicates);
                report.errors.extend(sub.errors);
            } else {
                classify_import(&mut report, path, self.import_file(path));
            }
        }
        report
    }

    pub fn import_directory(&mut self, dir: &Path) -> ImportReport {
        let mut report = ImportReport {
            imported: Vec::new(),
            skipped: Vec::new(),
            duplicates: Vec::new(),
            errors: Vec::new(),
        };
        for entry in WalkDir::new(dir).into_iter().filter_map(Result::ok) {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            classify_import(&mut report, path, self.import_file(path));
        }
        report
    }

    pub fn export_copy(&self, id: Uuid, dest: &Path) -> VaultResult<()> {
        let record = self
            .store
            .get_image(id)?
            .ok_or_else(|| VaultError::Message("image not found".into()))?;
        fs::copy(self.absolute_path(&record.relative_path), dest)?;
        Ok(())
    }
}

fn classify_import(report: &mut ImportReport, path: &Path, result: VaultResult<Option<Uuid>>) {
    match result {
        Ok(Some(id)) => report.imported.push(id),
        Ok(None) => {
            if is_image_path(path) {
                report.skipped.push(path.to_path_buf());
            }
        }
        Err(VaultError::Message(msg)) if msg.starts_with("duplicate:") => {
            report.duplicates.push(path.to_path_buf());
        }
        Err(e) => report.errors.push((path.to_path_buf(), e.to_string())),
    }
}

pub fn file_sha256(path: &Path) -> VaultResult<String> {
    let bytes = fs::read(path)?;
    let digest = Sha256::digest(bytes);
    Ok(format!("{digest:x}"))
}

fn build_record(
    dest: &Path,
    relative: &str,
    source: &Path,
    imported_at: DateTime<Utc>,
) -> VaultResult<ImageRecord> {
    let img = image::open(dest)?;
    let format = detect_format(dest, &img);
    let file_size = fs::metadata(dest)?.len();
    let (exif_json, taken_at) = read_exif(dest);
    let original_filename = source
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("image")
        .to_string();
    Ok(ImageRecord {
        id: Uuid::new_v4(),
        relative_path: relative.to_string(),
        original_filename,
        format,
        width: img.width(),
        height: img.height(),
        file_size,
        imported_at,
        taken_at,
        favorite: false,
        title: None,
        notes: None,
        exif_json,
    })
}

fn detect_format(path: &Path, img: &image::DynamicImage) -> String {
    image::ImageFormat::from_path(path)
        .map(|f| format!("{f:?}").to_lowercase())
        .unwrap_or_else(|_| format!("{:?}", img.color()).to_lowercase())
}

fn read_exif(path: &Path) -> (Option<String>, Option<DateTime<Utc>>) {
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return (None, None),
    };
    let mut buf = std::io::BufReader::new(file);
    let exif = match Reader::new().read_from_container(&mut buf) {
        Ok(e) => e,
        Err(_) => return (None, None),
    };
    let mut map = serde_json::Map::new();
    let mut taken_at = None;
    for field in exif.fields() {
        if field.tag == Tag::DateTimeOriginal || field.tag == Tag::DateTime {
            if let Some(dt) =
                parse_exif_datetime(field.display_value().with_unit(&exif).to_string())
            {
                taken_at = Some(dt);
            }
        }
        let key = format!("{:?}", field.tag);
        let val = field.display_value().with_unit(&exif).to_string();
        map.insert(key, serde_json::Value::String(val));
    }
    let json = if map.is_empty() {
        None
    } else {
        Some(serde_json::Value::Object(map).to_string())
    };
    (json, taken_at)
}

fn parse_exif_datetime(s: String) -> Option<DateTime<Utc>> {
    let trimmed = s.trim_matches('"');
    chrono::NaiveDateTime::parse_from_str(trimmed, "%Y:%m:%d %H:%M:%S")
        .ok()
        .map(|n| DateTime::<Utc>::from_naive_utc_and_offset(n, Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_images() {
        let dir = tempfile::tempdir().unwrap();
        let paths = VaultPaths::under(dir.path().join("vault"));
        let mut lib = ImageLibrary::open(paths).unwrap();
        let txt = dir.path().join("note.txt");
        fs::write(&txt, b"hello").unwrap();
        assert!(lib.import_file(&txt).unwrap().is_none());
    }

    #[test]
    fn import_png_creates_dated_folder() {
        let dir = tempfile::tempdir().unwrap();
        let paths = VaultPaths::under(dir.path().join("vault"));
        let mut lib = ImageLibrary::open(paths.clone()).unwrap();
        let src = dir.path().join("sample.png");
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 4]));
        img.save(&src).unwrap();
        let id = lib.import_file(&src).unwrap().expect("imported");
        let record = lib.store.get_image(id).unwrap().unwrap();
        assert!(record.relative_path.contains('/'));
        let again = lib.import_paths(std::slice::from_ref(&src));
        assert!(again.imported.is_empty());
        assert_eq!(again.duplicates.len(), 1);
        assert!(src.exists(), "source file must remain in place");
    }
}
