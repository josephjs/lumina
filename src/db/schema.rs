use crate::app::SlideContent;
use sqlx::{FromRow, SqlitePool};

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct SongSlide {
    pub id: i64,
    pub song_id: i64,
    pub title: String,
    pub author: String,
    pub ccli: String,
    pub section_label: String,
    pub slide_order: i64,
    pub lyrics: String,
}

impl From<SongSlide> for SlideContent {
    fn from(s: SongSlide) -> Self {
        let footer = if s.ccli.is_empty() {
            format!("{} • {}", s.title, s.section_label)
        } else {
            format!("{} ({}) • CCLI #{}", s.title, s.section_label, s.ccli)
        };
        Self {
            title: format!("{} - {}", s.title, s.section_label),
            body: s.lyrics,
            footer,
            source_key: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PreachingSlide {
    pub id: i64,
    pub sermon_id: i64,
    pub sermon_title: String,
    pub speaker: String,
    pub slide_order: i64,
    pub heading: String,
    pub body: String,
}

impl From<PreachingSlide> for SlideContent {
    fn from(p: PreachingSlide) -> Self {
        let footer = if p.speaker.is_empty() {
            p.sermon_title
        } else {
            format!("{} • {}", p.sermon_title, p.speaker)
        };
        Self {
            title: p.heading,
            body: p.body,
            footer,
            source_key: None,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct BibleVerse {
    pub id: i64,
    pub translation: String,
    pub book: String,
    pub chapter: i64,
    pub verse: i64,
    pub text: String,
}

impl From<BibleVerse> for SlideContent {
    fn from(v: BibleVerse) -> Self {
        let reference = format!("{} {}:{}", v.book, v.chapter, v.verse);
        Self {
            title: reference.clone(),
            body: v.text,
            footer: format!("{} • {}", reference, v.translation),
            source_key: None,
        }
    }
}

/// Unified search result returned to the Operator Console search bar.
#[derive(Debug, Clone)]
pub enum SearchHit {
    Song(SongSlide),
    Preaching(PreachingSlide),
    Scripture(BibleVerse),
}

impl SearchHit {
    pub fn into_slides(self) -> Vec<SlideContent> {
        match self {
            SearchHit::Song(s) => vec![SlideContent {
                title: format!("{} - {}", s.title, s.section_label),
                body: s.lyrics,
                footer: if s.ccli.is_empty() {
                    format!("{} • {}", s.title, s.section_label)
                } else {
                    format!("{} ({}) • CCLI #{}", s.title, s.section_label, s.ccli)
                },
                source_key: Some(format!("song:{}", s.song_id)),
            }],
            SearchHit::Preaching(p) => vec![SlideContent {
                title: p.heading,
                body: p.body,
                footer: if p.speaker.is_empty() {
                    p.sermon_title
                } else {
                    format!("{} • {}", p.sermon_title, p.speaker)
                },
                source_key: Some(format!("sermon:{}", p.sermon_id)),
            }],
            SearchHit::Scripture(v) => {
                let parts = split_verse_text(&v.text, 220);
                let total = parts.len();
                let source_key = Some(format!("bible:{}", v.id));

                parts
                    .into_iter()
                    .enumerate()
                    .map(|(idx, part_text)| {
                        let part_suffix = if total > 1 {
                            format!(" ({}/{})", idx + 1, total)
                        } else {
                            String::new()
                        };
                        SlideContent {
                            title: format!("{} {}:{}{}", v.book, v.chapter, v.verse, part_suffix),
                            body: part_text,
                            footer: format!(
                                "{} {}:{}{} ({})",
                                v.book, v.chapter, v.verse, part_suffix, v.translation
                            ),
                            source_key: source_key.clone(),
                        }
                    })
                    .collect()
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct LuminaDb {
    pub(crate) pool: SqlitePool,
}

impl LuminaDb {
    /// Opens (or creates) the SQLite database with WAL mode and initializes FTS5 tables.
    pub async fn connect(db_path: impl AsRef<std::path::Path>) -> Result<Self, sqlx::Error> {
        let path = db_path.as_ref();
        tracing::info!("Connecting to SQLite database at {}", path.display());

        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
            .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
            .foreign_keys(true);

        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        let db = Self { pool };
        db.init_schema().await?;
        Ok(db)
    }

    async fn init_schema(&self) -> Result<(), sqlx::Error> {
        sqlx::raw_sql(
            r#"
            -- ==========================================================
            -- 1. SONGS & LYRIC SLIDES
            -- ==========================================================
            CREATE TABLE IF NOT EXISTS songs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                author TEXT NOT NULL DEFAULT '',
                ccli TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS song_slides (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                song_id INTEGER NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
                section_label TEXT NOT NULL DEFAULT 'Verse',
                slide_order INTEGER NOT NULL DEFAULT 0,
                lyrics TEXT NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS song_slides_fts USING fts5(
                title,
                lyrics,
                tokenize = 'porter unicode61'
            );

            CREATE TRIGGER IF NOT EXISTS song_slides_ai AFTER INSERT ON song_slides BEGIN
                INSERT INTO song_slides_fts(rowid, title, lyrics)
                SELECT new.id, s.title, new.lyrics FROM songs s WHERE s.id = new.song_id;
            END;

            CREATE TRIGGER IF NOT EXISTS song_slides_ad AFTER DELETE ON song_slides BEGIN
                DELETE FROM song_slides_fts WHERE rowid = old.id;
            END;

            CREATE TRIGGER IF NOT EXISTS song_slides_au AFTER UPDATE ON song_slides BEGIN
                UPDATE song_slides_fts SET lyrics = new.lyrics WHERE rowid = new.id;
            END;

            DELETE FROM songs WHERE id NOT IN (
                SELECT MAX(id) FROM songs GROUP BY LOWER(TRIM(title))
            );

            CREATE UNIQUE INDEX IF NOT EXISTS idx_songs_title_unique ON songs(title COLLATE NOCASE);

            -- ==========================================================
            -- 2. PREACHINGS / SERMON OUTLINES
            -- ==========================================================
            CREATE TABLE IF NOT EXISTS sermons (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                speaker TEXT NOT NULL DEFAULT '',
                preached_date TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS preaching_slides (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                sermon_id INTEGER NOT NULL REFERENCES sermons(id) ON DELETE CASCADE,
                slide_order INTEGER NOT NULL DEFAULT 0,
                heading TEXT NOT NULL DEFAULT '',
                body TEXT NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS preaching_slides_fts USING fts5(
                sermon_title,
                heading,
                body,
                tokenize = 'porter unicode61'
            );

            CREATE TRIGGER IF NOT EXISTS preaching_slides_ai AFTER INSERT ON preaching_slides BEGIN
                INSERT INTO preaching_slides_fts(rowid, sermon_title, heading, body)
                SELECT new.id, sm.title, new.heading, new.body FROM sermons sm WHERE sm.id = new.sermon_id;
            END;

            CREATE TRIGGER IF NOT EXISTS preaching_slides_ad AFTER DELETE ON preaching_slides BEGIN
                DELETE FROM preaching_slides_fts WHERE rowid = old.id;
            END;

            CREATE TRIGGER IF NOT EXISTS preaching_slides_au AFTER UPDATE ON preaching_slides BEGIN
                UPDATE preaching_slides_fts
                SET heading = new.heading, body = new.body
                WHERE rowid = new.id;
            END;

            -- ==========================================================
            -- 3. BIBLE VERSES (Multi-Translation)
            -- ==========================================================
            CREATE TABLE IF NOT EXISTS bible_verses (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                translation TEXT NOT NULL,
                book TEXT NOT NULL,
                chapter INTEGER NOT NULL,
                verse INTEGER NOT NULL,
                text TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_bible_ref
                ON bible_verses(translation, book COLLATE NOCASE, chapter, verse);

            CREATE VIRTUAL TABLE IF NOT EXISTS bible_verses_fts USING fts5(
                text,
                content = 'bible_verses',
                content_rowid = 'id',
                tokenize = 'porter unicode61'
            );

            CREATE TRIGGER IF NOT EXISTS bible_verses_ai AFTER INSERT ON bible_verses BEGIN
                INSERT INTO bible_verses_fts(rowid, text) VALUES (new.id, new.text);
            END;

            CREATE TRIGGER IF NOT EXISTS bible_verses_ad AFTER DELETE ON bible_verses BEGIN
                INSERT INTO bible_verses_fts(bible_verses_fts, rowid, text)
                VALUES ('delete', old.id, old.text);
            END;

            CREATE TRIGGER IF NOT EXISTS bible_verses_au AFTER UPDATE ON bible_verses BEGIN
                INSERT INTO bible_verses_fts(bible_verses_fts, rowid, text)
                VALUES ('delete', old.id, old.text);
                INSERT INTO bible_verses_fts(rowid, text) VALUES (new.id, new.text);
            END;
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Instant unified search across Songs, Preachings, and Bible Verses.
    /// Automatically detects scripture references (e.g., "John 3:16" or "1 Cor 13:4").
    pub async fn search_all(
        &self,
        raw_query: &str,
        preferred_translation: &str,
        limit: i64,
    ) -> Result<Vec<SearchHit>, sqlx::Error> {
        let trimmed = raw_query.trim();
        if trimmed.is_empty() {
            let mut recent_hits = Vec::new();

            let recent_songs = sqlx::query_as::<_, SongSlide>(
                r#"
                SELECT
                    ss.id, ss.song_id, s.title, s.author, s.ccli,
                    ss.section_label, ss.slide_order, ss.lyrics
                FROM song_slides ss
                JOIN songs s ON s.id = ss.song_id
                WHERE ss.slide_order = 0
                ORDER BY s.id DESC
                LIMIT ?1
                "#,
            )
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;
            recent_hits.extend(recent_songs.into_iter().map(SearchHit::Song));

            let recent_sermons = sqlx::query_as::<_, PreachingSlide>(
                r#"
                SELECT
                    ps.id, ps.sermon_id, sm.title AS sermon_title, sm.speaker,
                    ps.slide_order, ps.heading, ps.body
                FROM preaching_slides ps
                JOIN sermons sm ON sm.id = ps.sermon_id
                WHERE ps.slide_order = 0
                ORDER BY sm.id DESC
                LIMIT ?1
                "#,
            )
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;
            recent_hits.extend(recent_sermons.into_iter().map(SearchHit::Preaching));

            return Ok(recent_hits);
        }

        let mut results = Vec::new();

        // 1. Check if the user typed an exact/partial Bible reference (e.g., "John 3:16")
        if let Some((book_prefix, chapter, verse)) = parse_scripture_reference(trimmed) {
            let verses = self
                .lookup_scripture_ref(&book_prefix, chapter, verse, preferred_translation, limit)
                .await?;
            results.extend(verses.into_iter().map(SearchHit::Scripture));
        }

        // Convert raw user input into a safe FTS5 prefix query
        let Some(fts_query) = sanitize_fts_prefix_query(trimmed) else {
            return Ok(results);
        };

        // 2. Search Songs via FTS5 BM25 ranking (grouped once per unique song)
        let song_hits = sqlx::query_as::<_, SongSlide>(
            r#"
            SELECT
                ss.id, ss.song_id, s.title, s.author, s.ccli,
                ss.section_label, ss.slide_order, ss.lyrics
            FROM song_slides_fts fts
            JOIN song_slides ss ON ss.id = fts.rowid
            JOIN songs s ON s.id = ss.song_id
            WHERE song_slides_fts MATCH ?1
            GROUP BY s.id
            ORDER BY MIN(bm25(song_slides_fts, 2.0, 1.0))
            LIMIT ?2
            "#,
        )
        .bind(&fts_query)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        results.extend(song_hits.into_iter().map(SearchHit::Song));

        // 3. Search Preaching Slides via FTS5 BM25 ranking
        let preaching_hits = sqlx::query_as::<_, PreachingSlide>(
            r#"
            SELECT
                ps.id, ps.sermon_id, sm.title AS sermon_title, sm.speaker,
                ps.slide_order, ps.heading, ps.body
            FROM preaching_slides_fts fts
            JOIN preaching_slides ps ON ps.id = fts.rowid
            JOIN sermons sm ON sm.id = ps.sermon_id
            WHERE preaching_slides_fts MATCH ?1
            ORDER BY bm25(preaching_slides_fts, 1.5, 2.0, 1.0)
            LIMIT ?2
            "#,
        )
        .bind(&fts_query)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        results.extend(preaching_hits.into_iter().map(SearchHit::Preaching));

        // 4. Search Bible Verse text via FTS5
        let bible_hits = sqlx::query_as::<_, BibleVerse>(
            r#"
            SELECT bv.id, bv.translation, bv.book, bv.chapter, bv.verse, bv.text
            FROM bible_verses_fts fts
            JOIN bible_verses bv ON bv.id = fts.rowid
            WHERE bible_verses_fts MATCH ?1
            AND bv.translation = ?2
            ORDER BY bm25(bible_verses_fts)
            LIMIT ?3
            "#,
        )
        .bind(&fts_query)
        .bind(preferred_translation)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        results.extend(bible_hits.into_iter().map(SearchHit::Scripture));

        Ok(results)
    }

    /// Loads every slide of a song in order for adding to the active Service Order.
    pub async fn load_song_slides(&self, song_id: i64) -> Result<Vec<SlideContent>, sqlx::Error> {
        let (title, _author, ccli, sections) = self.load_song_for_edit(song_id).await?;
        let source_key = Some(format!("song:{song_id}"));

        Ok(sections
            .into_iter()
            .map(|(label, lyrics)| {
                let footer = if ccli.is_empty() {
                    format!("{title} • {label}")
                } else {
                    format!("{title} ({label}) • CCLI #{ccli}")
                };
                SlideContent {
                    title: format!("{title} - {label}"),
                    body: lyrics,
                    footer,
                    source_key: source_key.clone(),
                }
            })
            .collect())
    }

    async fn lookup_scripture_ref(
        &self,
        book_prefix: &str,
        chapter: i64,
        verse: Option<i64>,
        translation: &str,
        limit: i64,
    ) -> Result<Vec<BibleVerse>, sqlx::Error> {
        let like_pattern = format!("{}%", book_prefix);
        if let Some(v) = verse {
            sqlx::query_as::<_, BibleVerse>(
                r#"
            SELECT id, translation, book, chapter, verse, text
            FROM bible_verses
            WHERE translation = ?1
            AND book LIKE ?2 COLLATE NOCASE
            AND chapter = ?3
            AND verse >= ?4
            ORDER BY book, verse ASC
            LIMIT ?5
            "#,
            )
            .bind(translation)
            .bind(&like_pattern)
            .bind(chapter)
            .bind(v)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
        } else {
            sqlx::query_as::<_, BibleVerse>(
                r#"
            SELECT id, translation, book, chapter, verse, text
            FROM bible_verses
            WHERE translation = ?1
            AND book LIKE ?2 COLLATE NOCASE
            AND chapter = ?3
            ORDER BY book, verse ASC
            LIMIT ?4
            "#,
            )
            .bind(translation)
            .bind(&like_pattern)
            .bind(chapter)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
        }
    }

    // add the function to create
    /// Saves a manually created song into SQLite (and FTS5 index) and returns its slides.
    pub async fn create_song(
        &self,
        title: &str,
        author: &str,
        ccli: &str,
        sections: &[(String, String)],
    ) -> Result<Vec<SlideContent>, sqlx::Error> {
        let mut tx = self.pool.begin().await?;

        let clean_title = title.trim();

        // Enforce unique song name: update existing song if title already exists
        if let Some(existing_id) = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM songs WHERE title = ?1 COLLATE NOCASE LIMIT 1",
        )
        .bind(clean_title)
        .fetch_optional(&self.pool)
        .await?
        {
            return self
                .update_song(existing_id, clean_title, author, ccli, sections)
                .await;
        }

        let song_id: i64 = sqlx::query_scalar(
            "INSERT INTO songs (title, author, ccli) VALUES (?1, ?2, ?3) RETURNING id",
        )
        .bind(title)
        .bind(author)
        .bind(ccli)
        .fetch_one(&mut *tx)
        .await?;

        let mut created_slides = Vec::with_capacity(sections.len());
        for (order, (label, lyrics)) in sections.iter().enumerate() {
            sqlx::query(
                "INSERT INTO song_slides (song_id, section_label, slide_order, lyrics)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(song_id)
            .bind(label)
            .bind(order as i64)
            .bind(lyrics)
            .execute(&mut *tx)
            .await?;

            let footer = if ccli.is_empty() {
                format!("{title} • {label}")
            } else {
                format!("{title} ({label}) • CCLI #{ccli}")
            };

            created_slides.push(SlideContent {
                title: format!("{title} - {label}"),
                body: lyrics.clone(),
                footer,
                source_key: Some(format!("song:{song_id}")),
            });
        }

        tx.commit().await?;
        Ok(created_slides)
    }

    /// Saves a manually created preaching outline into SQLite (and FTS5 index) and returns its slides.
    pub async fn create_sermon(
        &self,
        sermon_title: &str,
        speaker: &str,
        slides: &[(String, String)],
    ) -> Result<Vec<SlideContent>, sqlx::Error> {
        let mut tx = self.pool.begin().await?;

        let sermon_id: i64 = sqlx::query_scalar(
            "INSERT INTO sermons (title, speaker, preached_date) VALUES (?1, ?2, '') RETURNING id",
        )
        .bind(sermon_title)
        .bind(speaker)
        .fetch_one(&mut *tx)
        .await?;

        let mut created_slides = Vec::with_capacity(slides.len());
        for (order, (heading, body)) in slides.iter().enumerate() {
            sqlx::query(
                "INSERT INTO preaching_slides (sermon_id, slide_order, heading, body)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(sermon_id)
            .bind(order as i64)
            .bind(heading)
            .bind(body)
            .execute(&mut *tx)
            .await?;

            let footer = if speaker.is_empty() {
                sermon_title.to_string()
            } else {
                format!("{sermon_title} • {speaker}")
            };

            created_slides.push(SlideContent {
                title: heading.clone(),
                body: body.clone(),
                footer,
                source_key: Some(format!("sermon:{sermon_id}")),
            });
        }

        tx.commit().await?;
        Ok(created_slides)
    }

    /// Loads a full song (metadata + ordered slides) into the editor.
    pub async fn load_song_for_edit(
        &self,
        song_id: i64,
    ) -> Result<(String, String, String, Vec<(String, String)>), sqlx::Error> {
        let (title, author, ccli): (String, String, String) =
            sqlx::query_as("SELECT title, author, ccli FROM songs WHERE id = ?1")
                .bind(song_id)
                .fetch_one(&self.pool)
                .await?;

        let sections: Vec<(String, String)> = sqlx::query_as(
            "SELECT section_label, lyrics FROM song_slides WHERE song_id = ?1 ORDER BY slide_order ASC",
        )
        .bind(song_id)
        .fetch_all(&self.pool)
        .await?;

        Ok((title, author, ccli, sections))
    }

    /// Updates an existing song and replaces its slides inside a transaction.
    pub async fn update_song(
        &self,
        song_id: i64,
        title: &str,
        author: &str,
        ccli: &str,
        sections: &[(String, String)],
    ) -> Result<Vec<SlideContent>, sqlx::Error> {
        let mut tx = self.pool.begin().await?;

        sqlx::query("UPDATE songs SET title = ?1, author = ?2, ccli = ?3 WHERE id = ?4")
            .bind(title)
            .bind(author)
            .bind(ccli)
            .bind(song_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM song_slides WHERE song_id = ?1")
            .bind(song_id)
            .execute(&mut *tx)
            .await?;

        let source_key = Some(format!("song:{song_id}"));
        let mut updated_slides = Vec::with_capacity(sections.len());

        for (order, (label, lyrics)) in sections.iter().enumerate() {
            sqlx::query(
                "INSERT INTO song_slides (song_id, section_label, slide_order, lyrics)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(song_id)
            .bind(label)
            .bind(order as i64)
            .bind(lyrics)
            .execute(&mut *tx)
            .await?;

            let footer = if ccli.is_empty() {
                format!("{title} • {label}")
            } else {
                format!("{title} ({label}) • CCLI #{ccli}")
            };

            updated_slides.push(SlideContent {
                title: format!("{title} - {label}"),
                body: lyrics.clone(),
                footer,
                source_key: source_key.clone(),
            });
        }

        tx.commit().await?;
        Ok(updated_slides)
    }

    /// Loads every slide of a sermon in order for adding to the active Service Order.
    pub async fn load_sermon_slides(
        &self,
        sermon_id: i64,
    ) -> Result<Vec<SlideContent>, sqlx::Error> {
        let (title, speaker, slides) = self.load_sermon_for_edit(sermon_id).await?;
        let source_key = Some(format!("sermon:{sermon_id}"));
        let footer = if speaker.is_empty() {
            title.clone()
        } else {
            format!("{title} • {speaker}")
        };

        Ok(slides
            .into_iter()
            .map(|(heading, body)| SlideContent {
                title: heading,
                body,
                footer: footer.clone(),
                source_key: source_key.clone(),
            })
            .collect())
    }

    /// Loads a full preaching outline (metadata + ordered slides) into the editor.
    pub async fn load_sermon_for_edit(
        &self,
        sermon_id: i64,
    ) -> Result<(String, String, Vec<(String, String)>), sqlx::Error> {
        let (title, speaker): (String, String) =
            sqlx::query_as("SELECT title, speaker FROM sermons WHERE id = ?1")
                .bind(sermon_id)
                .fetch_one(&self.pool)
                .await?;

        let slides: Vec<(String, String)> = sqlx::query_as(
            "SELECT heading, body FROM preaching_slides WHERE sermon_id = ?1 ORDER BY slide_order ASC",
        )
        .bind(sermon_id)
        .fetch_all(&self.pool)
        .await?;

        Ok((title, speaker, slides))
    }

    /// Updates an existing sermon and replaces its slides inside a transaction.
    pub async fn update_sermon(
        &self,
        sermon_id: i64,
        sermon_title: &str,
        speaker: &str,
        slides: &[(String, String)],
    ) -> Result<Vec<SlideContent>, sqlx::Error> {
        let mut tx = self.pool.begin().await?;

        sqlx::query("UPDATE sermons SET title = ?1, speaker = ?2 WHERE id = ?3")
            .bind(sermon_title)
            .bind(speaker)
            .bind(sermon_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM preaching_slides WHERE sermon_id = ?1")
            .bind(sermon_id)
            .execute(&mut *tx)
            .await?;

        let source_key = Some(format!("sermon:{sermon_id}"));
        let mut updated_slides = Vec::with_capacity(slides.len());

        for (order, (heading, body)) in slides.iter().enumerate() {
            sqlx::query(
                "INSERT INTO preaching_slides (sermon_id, slide_order, heading, body)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(sermon_id)
            .bind(order as i64)
            .bind(heading)
            .bind(body)
            .execute(&mut *tx)
            .await?;

            let footer = if speaker.is_empty() {
                sermon_title.to_string()
            } else {
                format!("{sermon_title} • {speaker}")
            };

            updated_slides.push(SlideContent {
                title: heading.clone(),
                body: body.clone(),
                footer,
                source_key: source_key.clone(),
            });
        }

        tx.commit().await?;
        Ok(updated_slides)
    }

    /// Updates the text of an imported Bible verse by its primary key `id`.
    pub async fn update_bible_verse(
        &self,
        verse_id: i64,
        new_text: &str,
    ) -> Result<Vec<SlideContent>, sqlx::Error> {
        sqlx::query("UPDATE bible_verses SET text = ?1 WHERE id = ?2")
            .bind(new_text)
            .bind(verse_id)
            .execute(&self.pool)
            .await?;

        let verse: BibleVerse = sqlx::query_as(
            "SELECT id, translation, book, chapter, verse, text FROM bible_verses WHERE id = ?1",
        )
        .bind(verse_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(SearchHit::Scripture(verse).into_slides())
    }

    /// Lists all distinct Bible translations and ordered books currently in SQLite.
    pub async fn list_bible_translations_and_books(
        &self,
        preferred_translation: &str,
    ) -> Result<(Vec<String>, Vec<String>), sqlx::Error> {
        let translations: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT translation FROM bible_verses ORDER BY translation ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let active_trans = if translations.iter().any(|t| t == preferred_translation) {
            preferred_translation.to_string()
        } else {
            translations
                .first()
                .cloned()
                .unwrap_or_else(|| preferred_translation.to_string())
        };

        let books: Vec<String> = sqlx::query_scalar(
            "SELECT book FROM bible_verses WHERE translation = ?1 GROUP BY book ORDER BY MIN(id) ASC",
        )
        .bind(&active_trans)
        .fetch_all(&self.pool)
        .await?;

        Ok((translations, books))
    }

    /// Lists all available chapter numbers and verses for a given book & chapter.
    pub async fn load_bible_chapter(
        &self,
        translation: &str,
        book: &str,
        chapter: i64,
    ) -> Result<(Vec<i64>, Vec<BibleVerse>), sqlx::Error> {
        let chapters: Vec<i64> = sqlx::query_scalar(
            "SELECT DISTINCT chapter FROM bible_verses WHERE translation = ?1 AND book = ?2 ORDER BY chapter ASC",
        )
        .bind(translation)
        .bind(book)
        .fetch_all(&self.pool)
        .await?;

        let target_chapter = if chapters.contains(&chapter) {
            chapter
        } else {
            chapters.first().copied().unwrap_or(1)
        };

        let verses: Vec<BibleVerse> = sqlx::query_as(
            "SELECT id, translation, book, chapter, verse, text
             FROM bible_verses
             WHERE translation = ?1 AND book = ?2 AND chapter = ?3
             ORDER BY verse ASC",
        )
        .bind(translation)
        .bind(book)
        .bind(target_chapter)
        .fetch_all(&self.pool)
        .await?;

        Ok((chapters, verses))
    }
}

/// Converts raw user text into a safe FTS5 prefix expression so special characters
/// never cause SQLite FTS syntax errors.
fn sanitize_fts_prefix_query(input: &str) -> Option<String> {
    let tokens: Vec<String> = input
        .split_whitespace()
        .filter_map(|word| {
            let clean: String = word
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '\'')
                .collect();
            if clean.is_empty() { None } else { Some(clean) }
        })
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let last_idx = tokens.len() - 1;
    let formatted: Vec<String> = tokens
        .into_iter()
        .enumerate()
        .map(|(i, tok)| {
            if i == last_idx {
                format!("{}*", tok)
            } else {
                tok
            }
        })
        .collect();
    Some(formatted.join(" "))
}
/// Parses queries like "John 3:16", "1 John 4:8", or "Psalm 23" into (book, chapter, Option).
fn parse_scripture_reference(input: &str) -> Option<(String, i64, Option<i64>)> {
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }
    let ref_part = parts.last()?;
    let book_part = parts[..parts.len() - 1].join(" ");
    if book_part.is_empty() {
        return None;
    }
    if let Some((chap_str, verse_str)) = ref_part.split_once(':') {
        let chapter = chap_str.parse::<i64>().ok()?;
        let verse = if verse_str.is_empty() {
            None
        } else {
            let start_verse = verse_str.split('-').next()?;
            Some(start_verse.parse::<i64>().ok()?)
        };
        Some((book_part, chapter, verse))
    } else {
        let chapter = ref_part.parse::<i64>().ok()?;
        Some((book_part, chapter, None))
    }
}

/// Splits long scripture text either on explicit `---` markers or cleanly at
/// punctuation/word boundaries so every slide stays easy to read from the back row.
pub fn split_verse_text(text: &str, max_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    // 1. Honor explicit operator slide breaks (`---`) if present
    if trimmed.contains("\n---") || trimmed.starts_with("---") {
        let manual: Vec<String> = trimmed
            .split("---")
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .collect();
        if !manual.is_empty() {
            return manual;
        }
    }

    // 2. Short verses stay on a single slide
    if trimmed.chars().count() <= max_chars {
        return vec![trimmed.to_string()];
    }

    // 3. Automatically split long verses into balanced chunks at punctuation/spaces
    let mut slides = Vec::new();
    let mut remaining = trimmed;

    while remaining.chars().count() > max_chars {
        let half_len = remaining.chars().count() / 2;
        let search_limit = max_chars.min(half_len + 40);

        // Convert char index to byte index safely
        let byte_limit = remaining
            .char_indices()
            .nth(search_limit)
            .map(|(idx, _)| idx)
            .unwrap_or(remaining.len());

        let window = &remaining[..byte_limit];

        // Prefer splitting after a sentence or clause punctuation mark, otherwise last space
        let split_byte = window
            .rfind(['.', ';', '!', '?'])
            .map(|i| i + 1)
            .or_else(|| window.rfind([',', ':']).map(|i| i + 1))
            .or_else(|| window.rfind(' '))
            .unwrap_or(byte_limit);

        let (chunk, rest) = remaining.split_at(split_byte);
        let chunk_trimmed = chunk.trim();
        if !chunk_trimmed.is_empty() {
            slides.push(chunk_trimmed.to_string());
        }
        remaining = rest.trim();
    }

    if !remaining.is_empty() {
        slides.push(remaining.to_string());
    }

    slides
}
