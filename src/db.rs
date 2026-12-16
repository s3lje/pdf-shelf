use anyhow::Result;
use rusqlite::{params, Connection};

#[derive(Debug, Clone)]
pub struct Book {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub category: Option<String>,
    pub cover_path: Option<String>,
}

pub struct Db(Connection);

pub fn covers_dir() -> Result<std::path::PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", "pdf-shelf").unwrap();
    let p = dirs.data_dir().join("covers");
    std::fs::create_dir_all(&p)?;
    Ok(p)
}

impl Db {
    pub fn open() -> Result<Self> {
        let dirs = directories::ProjectDirs::from("", "", "pdf-shelf").unwrap();
        std::fs::create_dir_all(dirs.data_dir())?;
        let conn = Connection::open(dirs.data_dir().join("library.db"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS books (
                    id          INTEGER PRIMARY KEY,
                    path        TEXT NOT NULL UNIQUE,
                    title       TEXT NOT NULL,
                    author      TEXT,
                    publisher   TEXT,
                    category    TEXT,
                    cover_path  TEXT
            );",
        )?;
        let _ = conn.execute(
            "ALTER TABLE books ADD COLUMN last_page INTEGER NOT NULL DEFAULT 0",
            [],
        );

        Ok(Self(conn))
    }

    /// Insert new book
    pub fn insert_if_new(&self, path: &str, title: &str) -> Result<()> {
        self.0.execute(
            "INSERT OR IGNORE INTO books (path, title) VALUES (?1, ?2)",
            params![path, title], 
        )?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM books WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn all(&self) -> Result<Vec<Book>> {
        let mut stmt = self.0.prepare(
            "SELECT id, path, title, author, publisher, category, cover_path
            FROM books ORDER BY title COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Book {
                id: r.get(0)?, path: r.get(1)?, title: r.get(2)?,
                author: r.get(3)?, publisher: r.get(4)?,
                category: r.get(5)?, cover_path: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?) 
    }

    pub fn categories(&self) -> Result<Vec<String>> {
        let mut stmt = self.0.prepare(
            "SELECT DISTINCT category FROM books
            WHERE category IS NOT NULL AND category != ''
            ORDER BY category COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
    
    pub fn last_page(&self, id: i64) -> Result<u16> {
        let p: i64 = self.0.query_row(
            "SELECT last_page FROM books WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        Ok(p.clamp(0, u16::MAX as i64) as u16)
    }

    pub fn set_last_page(&self, id: i64, page: u16) -> Result<()> {
        self.0.execute(
            "UPDATE books SET last_page = ?1 WHERE id = ?2",
            params![page as i64, id],
        )?;
        Ok(())
    }


    pub fn update_book(
        &self, id: i64, title: &str, author: &str, publisher: &str, category: &str,
    ) -> Result<()> {
        let opt = |s: &str| if s.trim().is_empty() { None } else { Some(s.trim().to_string()) };
        self.0.execute(
            "UPDATE books SET title=?1, author=?2, publisher=?3, category=?4 WHERE id=?5",
            params![title.trim(), opt(author), opt(publisher), opt(category), id],
        )?;
        Ok(())
    }


    pub fn set_cover(&self, id: i64, cover: &str) -> Result<()> {
        self.0.execute("UPDATE books SET cover_path = ?1 WHERE id = ?2", params![cover, id])?;
        Ok(())
    }

    pub fn set_meta(&self, id: i64, title: &str, author: Option<&str>) -> Result<()> {
        self.0.execute(
            "UPDATE books SET title = ?1, author = ?2 WHERE id = ?3",
            params![title, author, id],
        )?;
        Ok(())
    }

    pub fn set_category(&self, id: i64, category: Option<&str>) -> Result<()> {
        self.0.execute("UPDATE books SET category = ?1 WHERE id = ?2", params![category, id])?;
        Ok(())
    }
    

}
