// SPDX-License-Identifier: MPL-2.0

use rusqlite::{Connection, Result};

pub struct Bookmark {
    pub url: String,
    pub title: String,
}

pub struct MotoDb {
    db: Connection,
}

impl MotoDb {
    pub fn new() -> Self {
        Self {
            db: Connection::open("moto.db").expect("Failed to open Moto DB!"),
        }
    }

    pub(crate) fn has_bookmarks_table(&self) -> Result<bool> {
        self.db.table_exists(Some("moto"), "bookmarks")
    }

    pub(crate) fn create_bookmarks_table(&self) -> Result<()> {
        self.db.execute(
            "CREATE TABLE IF NOT EXISTS bookmarks (id INTEGER PRIMARY KEY, url TEXT, title TEXT)",
            [],
        )?;
        Ok(())
    }

    pub(crate) fn get_bookmarks(&self) -> Vec<Bookmark> {
        let mut stmt = self.db.prepare("SELECT * FROM bookmarks").unwrap();
        let rows = stmt.query([]).unwrap();
        rows.mapped(|row| {
            let url: String = row.get(1).unwrap();
            let title: String = row.get(2).unwrap();
            Ok(Bookmark { url, title })
        })
        .map(|bookmark| bookmark.unwrap())
        .collect()
    }

    pub(crate) fn add_bookmark(&self, url: &str, title: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO bookmarks (url, title) VALUES (?1, ?2)",
            [&url, &title],
        )?;
        Ok(())
    }

    pub(crate) fn remove_bookmark(&self, url: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM bookmarks WHERE url = ?1", [&url])?;
        Ok(())
    }
}
