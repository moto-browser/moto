// SPDX-License-Identifier: MPL-2.0

//! Handles anything related to Moto's SQLite persistence layer.

use std::fs;
use std::path::PathBuf;

use rusqlite::{Connection, Result};

#[derive(Clone, Default)]
pub struct SiteInfo {
    pub url: String,
    pub title: String,
}

#[derive(Clone, Default)]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
}

pub struct MotoDb {
    db: Connection,
}

fn database_path() -> PathBuf {
    match dirs::data_dir() {
        Some(dir) => dir.join("Moto").join("moto.db"),
        None => PathBuf::from("moto.db"),
    }
}

impl MotoDb {
    pub fn new() -> Self {
        let path = database_path();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).expect("Failed to create Moto data directory!");
            }
        }
        let db = Connection::open(&path).unwrap_or_else(|error| {
            panic!("Failed to open Moto DB at {}: {error}", path.display())
        });
        let this = Self { db };
        this.init().expect("Failed to initialize Moto DB!");
        this
    }

    fn init(&self) -> Result<()> {
        self.db.execute_batch(
            "CREATE TABLE IF NOT EXISTS bookmarks (id INTEGER PRIMARY KEY, url TEXT, title TEXT);
             CREATE TABLE IF NOT EXISTS history (id INTEGER PRIMARY KEY, url TEXT, title TEXT);",
        )?;
        Ok(())
    }

    pub(crate) fn get_bookmarks(&self) -> Result<Vec<SiteInfo>> {
        let mut stmt = self
            .db
            .prepare("SELECT url, COALESCE(title, '') FROM bookmarks WHERE url IS NOT NULL")?;
        let rows = stmt.query_map([], |row| {
            Ok(SiteInfo {
                url: row.get(0)?,
                title: row.get(1)?,
            })
        })?;
        rows.collect()
    }

    pub(crate) fn add_bookmark(&self, url: &str, title: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO bookmarks (url, title) VALUES (?1, ?2)",
            [url, title],
        )?;
        Ok(())
    }

    pub(crate) fn remove_bookmark(&self, url: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM bookmarks WHERE url = ?1", [url])?;
        Ok(())
    }

    pub(crate) fn get_history(&self) -> Result<Vec<HistoryEntry>> {
        let mut stmt = self.db.prepare(
            "SELECT id, url, COALESCE(title, '') FROM history
             WHERE url IS NOT NULL AND url <> ''
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(HistoryEntry {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
            })
        })?;
        rows.collect()
    }

    pub(crate) fn add_history_entry(&self, url: &str) -> Result<()> {
        self.db
            .execute("INSERT INTO history (url, title) VALUES (?1, '')", [url])?;
        Ok(())
    }

    pub(crate) fn update_history_title(&self, url: &str, title: &str) -> Result<()> {
        self.db.execute(
            "UPDATE history SET title = ?1
             WHERE id = (SELECT id FROM history WHERE url = ?2 ORDER BY id DESC LIMIT 1)",
            [title, url],
        )?;
        Ok(())
    }

    pub(crate) fn remove_history_entry(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM history WHERE id = ?1", [id])?;
        Ok(())
    }

    pub(crate) fn clear_history(&self) -> Result<()> {
        self.db.execute("DELETE FROM history", [])?;
        Ok(())
    }
}
