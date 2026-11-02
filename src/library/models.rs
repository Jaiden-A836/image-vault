//! Domain models for library metadata.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImageRecord {
    pub id: Uuid,
    pub relative_path: String,
    pub original_filename: String,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    pub imported_at: DateTime<Utc>,
    pub taken_at: Option<DateTime<Utc>>,
    pub favorite: bool,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub exif_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Collection {
    pub id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct ImageFilter {
    pub query: String,
    pub favorites_only: bool,
    pub collection_id: Option<Uuid>,
}

impl ImageFilter {
    pub fn matches(&self, record: &ImageRecord) -> bool {
        if self.favorites_only && !record.favorite {
            return false;
        }
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        record.original_filename.to_lowercase().contains(&q)
            || record
                .title
                .as_ref()
                .is_some_and(|t| t.to_lowercase().contains(&q))
            || record.format.to_lowercase().contains(&q)
    }
}
