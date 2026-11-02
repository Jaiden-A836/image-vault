//! SQLite metadata store.

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use uuid::Uuid;

use crate::error::{VaultError, VaultResult};
use crate::library::models::{Collection, ImageRecord};

pub struct MetadataStore {
    conn: Connection,
}

impl MetadataStore {
    pub fn open(path: &std::path::Path) -> VaultResult<Self> {
        let conn = Connection::open(path)?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> VaultResult<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS images (
                id TEXT PRIMARY KEY NOT NULL,
                relative_path TEXT NOT NULL UNIQUE,
                original_filename TEXT NOT NULL,
                format TEXT NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                file_size INTEGER NOT NULL,
                imported_at TEXT NOT NULL,
                taken_at TEXT,
                favorite INTEGER NOT NULL DEFAULT 0,
                title TEXT,
                notes TEXT,
                exif_json TEXT
            );
            CREATE TABLE IF NOT EXISTS collections (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS collection_images (
                collection_id TEXT NOT NULL,
                image_id TEXT NOT NULL,
                PRIMARY KEY (collection_id, image_id),
                FOREIGN KEY (collection_id) REFERENCES collections(id),
                FOREIGN KEY (image_id) REFERENCES images(id)
            );
            CREATE INDEX IF NOT EXISTS idx_images_imported ON images(imported_at);
            CREATE TABLE IF NOT EXISTS content_hashes (
                content_hash TEXT PRIMARY KEY NOT NULL,
                image_id TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    pub fn hash_owner(&self, hash: &str) -> VaultResult<Option<Uuid>> {
        let mut stmt = self
            .conn
            .prepare("SELECT image_id FROM content_hashes WHERE content_hash = ?1")?;
        let mut rows = stmt.query(params![hash])?;
        if let Some(row) = rows.next()? {
            let id = Uuid::parse_str(&row.get::<_, String>(0)?).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
            Ok(Some(id))
        } else {
            Ok(None)
        }
    }

    pub fn remember_hash(&self, hash: &str, id: Uuid) -> VaultResult<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO content_hashes (content_hash, image_id) VALUES (?1, ?2)",
            params![hash, id.to_string()],
        )?;
        Ok(())
    }

    pub fn insert_image(&self, record: &ImageRecord) -> VaultResult<()> {
        self.conn.execute(
            "INSERT INTO images (
                id, relative_path, original_filename, format, width, height, file_size,
                imported_at, taken_at, favorite, title, notes, exif_json
            ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![
                record.id.to_string(),
                record.relative_path,
                record.original_filename,
                record.format,
                record.width,
                record.height,
                record.file_size,
                record.imported_at.to_rfc3339(),
                record.taken_at.map(|t| t.to_rfc3339()),
                i32::from(record.favorite),
                record.title,
                record.notes,
                record.exif_json,
            ],
        )?;
        Ok(())
    }

    pub fn list_images(&self) -> VaultResult<Vec<ImageRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, relative_path, original_filename, format, width, height, file_size,
                    imported_at, taken_at, favorite, title, notes, exif_json
             FROM images ORDER BY imported_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ImageRecord {
                id: Uuid::parse_str(&row.get::<_, String>(0)?).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?,
                relative_path: row.get(1)?,
                original_filename: row.get(2)?,
                format: row.get(3)?,
                width: row.get::<_, i64>(4)? as u32,
                height: row.get::<_, i64>(5)? as u32,
                file_size: row.get::<_, i64>(6)? as u64,
                imported_at: parse_dt_row(row.get(7)?)?,
                taken_at: row
                    .get::<_, Option<String>>(8)?
                    .map(parse_dt_row)
                    .transpose()?,
                favorite: row.get::<_, i64>(9)? != 0,
                title: row.get(10)?,
                notes: row.get(11)?,
                exif_json: row.get(12)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(VaultError::from)
    }

    pub fn get_image(&self, id: Uuid) -> VaultResult<Option<ImageRecord>> {
        Ok(self.list_images()?.into_iter().find(|r| r.id == id))
    }

    pub fn delete_image(&self, id: Uuid) -> VaultResult<()> {
        self.conn.execute(
            "DELETE FROM collection_images WHERE image_id = ?1",
            params![id.to_string()],
        )?;
        self.conn
            .execute("DELETE FROM images WHERE id = ?1", params![id.to_string()])?;
        Ok(())
    }

    pub fn set_favorite(&self, id: Uuid, favorite: bool) -> VaultResult<()> {
        self.conn.execute(
            "UPDATE images SET favorite = ?1 WHERE id = ?2",
            params![i32::from(favorite), id.to_string()],
        )?;
        Ok(())
    }

    pub fn rename_file_metadata(
        &self,
        id: Uuid,
        new_relative: &str,
        new_name: &str,
    ) -> VaultResult<()> {
        self.conn.execute(
            "UPDATE images SET relative_path = ?1, original_filename = ?2 WHERE id = ?3",
            params![new_relative, new_name, id.to_string()],
        )?;
        Ok(())
    }

    pub fn list_collections(&self) -> VaultResult<Vec<Collection>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, created_at FROM collections ORDER BY name")?;
        let rows = stmt.query_map([], |row| {
            Ok(Collection {
                id: Uuid::parse_str(&row.get::<_, String>(0)?).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?,
                name: row.get(1)?,
                created_at: parse_dt_row(row.get(2)?)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(VaultError::from)
    }

    pub fn create_collection(&self, name: &str) -> VaultResult<Collection> {
        let collection = Collection {
            id: Uuid::new_v4(),
            name: name.to_string(),
            created_at: Utc::now(),
        };
        self.conn.execute(
            "INSERT INTO collections (id, name, created_at) VALUES (?1,?2,?3)",
            params![
                collection.id.to_string(),
                collection.name,
                collection.created_at.to_rfc3339()
            ],
        )?;
        Ok(collection)
    }

    pub fn add_to_collection(&self, collection_id: Uuid, image_id: Uuid) -> VaultResult<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO collection_images (collection_id, image_id) VALUES (?1,?2)",
            params![collection_id.to_string(), image_id.to_string()],
        )?;
        Ok(())
    }

    pub fn images_in_collection(&self, collection_id: Uuid) -> VaultResult<Vec<Uuid>> {
        let mut stmt = self
            .conn
            .prepare("SELECT image_id FROM collection_images WHERE collection_id = ?1")?;
        let rows = stmt.query_map(params![collection_id.to_string()], |row| {
            Uuid::parse_str(&row.get::<_, String>(0)?).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(VaultError::from)
    }
}

fn parse_dt(s: String) -> VaultResult<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(&s)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| VaultError::Message(format!("invalid timestamp: {e}")))
}

fn parse_dt_row(s: String) -> Result<DateTime<Utc>, rusqlite::Error> {
    parse_dt(s).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::models::ImageRecord;

    #[test]
    fn round_trip_image_record() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("t.db");
        let store = MetadataStore::open(&db).unwrap();
        let record = ImageRecord {
            id: Uuid::new_v4(),
            relative_path: "2024/01/01/test.png".into(),
            original_filename: "test.png".into(),
            format: "png".into(),
            width: 10,
            height: 10,
            file_size: 100,
            imported_at: Utc::now(),
            taken_at: None,
            favorite: true,
            title: Some("hi".into()),
            notes: None,
            exif_json: None,
        };
        store.insert_image(&record).unwrap();
        let listed = store.list_images().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, record.id);
    }
}
