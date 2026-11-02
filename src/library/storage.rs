//! Date-based storage paths and file operations.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};

use crate::config::VaultPaths;
use crate::error::{VaultError, VaultResult};

pub fn date_subdir(when: DateTime<Utc>) -> PathBuf {
    PathBuf::from(format!("{}/{:02}", when.format("%Y"), when.format("%m")))
        .join(when.format("%d").to_string())
}

pub fn unique_dest_name(original: &str) -> String {
    let path = Path::new(original);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("bin");
    format!("{stem}_{}.{ext}", Utc::now().timestamp_millis())
}

pub fn copy_into_library(
    paths: &VaultPaths,
    source: &Path,
    imported_at: DateTime<Utc>,
) -> VaultResult<(PathBuf, String)> {
    let file_name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| VaultError::Message("invalid source filename".into()))?;
    let dest_dir = paths.images.join(date_subdir(imported_at));
    fs::create_dir_all(&dest_dir)?;
    let mut dest = dest_dir.join(unique_dest_name(file_name));
    while dest.exists() {
        dest = dest_dir.join(unique_dest_name(file_name));
    }
    fs::copy(source, &dest)?;
    let relative = paths
        .relative_image_path(&dest)
        .ok_or_else(|| VaultError::Message("failed to compute relative path".into()))?;
    Ok((dest, relative.to_string_lossy().into_owned()))
}

pub fn rename_library_file(
    paths: &VaultPaths,
    old_relative: &str,
    new_filename: &str,
) -> VaultResult<(PathBuf, String)> {
    let old_abs = paths.images.join(old_relative);
    let parent = old_abs
        .parent()
        .ok_or_else(|| VaultError::Message("invalid path".into()))?;
    let new_abs = parent.join(new_filename);
    if new_abs.exists() {
        return Err(VaultError::Message("target filename already exists".into()));
    }
    fs::rename(&old_abs, &new_abs)?;
    let relative = paths
        .relative_image_path(&new_abs)
        .ok_or_else(|| VaultError::Message("failed to compute relative path".into()))?;
    Ok((new_abs, relative.to_string_lossy().into_owned()))
}

pub fn delete_library_file(paths: &VaultPaths, relative: &str) -> VaultResult<()> {
    let abs = paths.images.join(relative);
    if abs.exists() {
        fs::remove_file(abs)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_subdir_format() {
        let dt = DateTime::parse_from_rfc3339("2024-03-05T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(date_subdir(dt), PathBuf::from("2024/03/05"));
    }
}
