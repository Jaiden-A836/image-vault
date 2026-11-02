//! Paths and configuration for the local image library.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const APP_DIR: &str = "image-vault";

#[derive(Clone)]
pub struct VaultPaths {
    pub root: PathBuf,
    pub images: PathBuf,
    pub database: PathBuf,
}

impl VaultPaths {
    pub fn default_locations() -> Result<Self> {
        let root = directories::ProjectDirs::from("", "", APP_DIR)
            .context("could not resolve data directory")?
            .data_dir()
            .to_path_buf();
        Ok(Self::under(root))
    }

    pub fn under(root: PathBuf) -> Self {
        let images = root.join("images");
        let database = root.join("vault.db");
        Self {
            root,
            images,
            database,
        }
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        std::fs::create_dir_all(&self.images)
            .with_context(|| format!("create library directory {}", self.images.display()))?;
        Ok(())
    }

    pub fn relative_image_path(&self, absolute: &Path) -> Option<PathBuf> {
        absolute
            .strip_prefix(&self.images)
            .ok()
            .map(Path::to_path_buf)
    }
}
