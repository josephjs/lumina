use crate::db::schema::LuminaDb;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("I/O error reading file: {0}")]
    Io(#[from] std::io::Error),
    #[error("XML parsing error: {0}")]
    Xml(#[from] quick_xml::Error),
    #[error("Database transaction error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("Unsupported or empty content in file")]
    EmptyContent,
}

#[derive(Debug, Clone, Default)]
pub struct ImportSummary {
    pub songs_imported: usize,
    pub sermons_imported: usize,
    pub verses_imported: usize,
}

struct ParsedSong {
    title: String,
    author: String,
    ccli: String,
    slides: Vec<(String, String)>,
}

struct ParsedVerse {
    book: String,
    chapter: i64,
    verse: i64,
    text: String,
}

impl LuminaDb {
    /// Imports a single OpenLyrics XML file inside a single database transaction.
    pub async fn import_openlyrics_file(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<ImportSummary, ImportError> {
        let xml = tokio::fs::read_to_string(path).await?;
        let parsed = parse_openlyrics(&xml)?;

        let mut tx = self.pool.begin().await?;

        let song_id: i64 = sqlx::query_scalar(
            "INSERT INTO songs (title, author, ccli) VALUES (?1, ?2, ?3) RETURNING id",
        )
        .bind(&parsed.title)
        .bind(&parsed.author)
        .bind(&parsed.ccli)
        .fetch_one(&mut *tx)
        .await?;

        for (order, (label, lyrics)) in parsed.slides.into_iter().enumerate() {
            sqlx::query(
                "INSERT INTO song_slides (song_id, section_label, slide_order, lyrics)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(song_id)
            .bind(&label)
            .bind(order as i64)
            .bind(&lyrics)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        Ok(ImportSummary {
            songs_imported: 1,
            ..Default::default()
        })
    }

    /// Imports an entire OSIS or USFX Bible XML file in one atomic batch transaction.
    /// Replaces existing verses for the same `translation` code if re-imported.
    pub async fn import_bible_xml(
        &self,
        path: impl AsRef<Path>,
        translation: &str,
    ) -> Result<ImportSummary, ImportError> {
        let xml = tokio::fs::read_to_string(path).await?;
        let verses = parse_bible_xml(&xml)?;
        if verses.is_empty() {
            return Err(ImportError::EmptyContent);
        }

        let count = verses.len();
        let mut tx = self.pool.begin().await?;

        sqlx::query("DELETE FROM bible_verses WHERE translation = ?1")
            .bind(translation)
            .execute(&mut *tx)
            .await?;

        for v in verses {
            sqlx::query(
                "INSERT INTO bible_verses (translation, book, chapter, verse, text)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(translation)
            .bind(&v.book)
            .bind(v.chapter)
            .bind(v.verse)
            .bind(&v.text)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        Ok(ImportSummary {
            verses_imported: count,
            ..Default::default()
        })
    }

    /// Imports a Markdown sermon outline (`.md`).
    /// Splits slides on `---` dividers or `#` / `##` headings.
    pub async fn import_markdown_sermon(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<ImportSummary, ImportError> {
        let path_ref = path.as_ref();
        let fallback_title = path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled Message")
            .to_string();

        let content = tokio::fs::read_to_string(path_ref).await?;
        let (title, speaker, date, slides) = parse_markdown_sermon(&content, &fallback_title);

        if slides.is_empty() {
            return Err(ImportError::EmptyContent);
        }

        let mut tx = self.pool.begin().await?;

        let sermon_id: i64 = sqlx::query_scalar(
            "INSERT INTO sermons (title, speaker, preached_date) VALUES (?1, ?2, ?3) RETURNING id",
        )
        .bind(&title)
        .bind(&speaker)
        .bind(&date)
        .fetch_one(&mut *tx)
        .await?;

        for (order, (heading, body)) in slides.into_iter().enumerate() {
            sqlx::query(
                "INSERT INTO preaching_slides (sermon_id, slide_order, heading, body)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(sermon_id)
            .bind(order as i64)
            .bind(&heading)
            .bind(&body)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        Ok(ImportSummary {
            sermons_imported: 1,
            ..Default::default()
        })
    }
}

// ============================================================================
// 1. OpenLyrics XML Parser
// ============================================================================
fn parse_openlyrics(xml: &str) -> Result<ParsedSong, ImportError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut title = String::new();
    let mut authors = Vec::new();
    let mut ccli = String::new();
    let mut slides = Vec::new();

    let mut in_title = false;
    let mut in_author = false;
    let mut in_ccli = false;
    let mut in_lines = false;
    let mut current_verse_name = String::from("Verse");
    let mut current_lyrics = String::new();

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(ref e) => match e.name().as_ref() {
                b"title" => in_title = true,
                b"author" => in_author = true,
                b"ccliNo" => in_ccli = true,
                b"verse" => {
                    current_verse_name = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == b"name")
                        .and_then(|a| String::from_utf8(a.value.to_vec()).ok())
                        .map(|raw| format_verse_label(&raw))
                        .unwrap_or_else(|| "Verse".into());
                }
                b"lines" => {
                    in_lines = true;
                    current_lyrics.clear();
                }
                b"br" if in_lines => current_lyrics.push('\n'),
                _ => {}
            },
            Event::Empty(ref e) => {
                if e.name().as_ref() == b"br" && in_lines {
                    current_lyrics.push('\n');
                }
            }
            Event::Text(e) => {
                let text = e.unescape()?.into_owned();
                if in_title && title.is_empty() {
                    title = text;
                } else if in_author {
                    authors.push(text);
                } else if in_ccli {
                    ccli = text;
                } else if in_lines {
                    if !current_lyrics.is_empty() && !current_lyrics.ends_with('\n') {
                        current_lyrics.push('\n');
                    }
                    current_lyrics.push_str(&text);
                }
            }
            Event::End(ref e) => match e.name().as_ref() {
                b"title" => in_title = false,
                b"author" => in_author = false,
                b"ccliNo" => in_ccli = false,
                b"lines" => {
                    in_lines = false;
                    let cleaned = current_lyrics.trim().to_string();
                    if !cleaned.is_empty() {
                        slides.push((current_verse_name.clone(), cleaned));
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    if slides.is_empty() {
        return Err(ImportError::EmptyContent);
    }

    Ok(ParsedSong {
        title: if title.is_empty() {
            "Untitled Song".into()
        } else {
            title
        },
        author: authors.join(", "),
        ccli,
        slides,
    })
}

fn format_verse_label(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if let Some(num) = lower.strip_prefix('v') {
        format!("Verse {}", num)
    } else if let Some(num) = lower.strip_prefix('c') {
        if num.is_empty() {
            "Chorus".into()
        } else {
            format!("Chorus {}", num)
        }
    } else if let Some(num) = lower.strip_prefix('b') {
        if num.is_empty() {
            "Bridge".into()
        } else {
            format!("Bridge {}", num)
        }
    } else {
        raw.to_string()
    }
}

// ============================================================================
// 2. Unified OSIS & USFX Bible XML Parser
// ============================================================================
fn parse_bible_xml(xml: &str) -> Result<Vec<ParsedVerse>, ImportError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut verses = Vec::with_capacity(31_200);
    let mut current_book = String::new();
    let mut current_chapter: i64 = 0;
    let mut current_verse: i64 = 0;
    let mut current_text = String::new();
    let mut capturing_verse = false;

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(ref e) | Event::Empty(ref e) => match e.name().as_ref() {
                b"book" | b"div" => {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"id" || attr.key.as_ref() == b"osisID" {
                            if let Ok(code) = String::from_utf8(attr.value.to_vec()) {
                                current_book = expand_osis_book_code(&code);
                            }
                        }
                    }
                }
                b"c" | b"chapter" => {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"id" || attr.key.as_ref() == b"n" {
                            if let Ok(val) = String::from_utf8(attr.value.to_vec()) {
                                if let Ok(ch) = val.parse::<i64>() {
                                    current_chapter = ch;
                                }
                            }
                        } else if attr.key.as_ref() == b"osisID" {
                            if let Ok(val) = String::from_utf8(attr.value.to_vec()) {
                                if let Some((_, ch_str)) = val.split_once('.') {
                                    if let Ok(ch) = ch_str.parse::<i64>() {
                                        current_chapter = ch;
                                    }
                                }
                            }
                        }
                    }
                }
                b"v" | b"verse" => {
                    if capturing_verse && !current_text.trim().is_empty() {
                        verses.push(ParsedVerse {
                            book: current_book.clone(),
                            chapter: current_chapter,
                            verse: current_verse,
                            text: current_text.trim().to_string(),
                        });
                        current_text.clear();
                    }
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"id" || attr.key.as_ref() == b"n" {
                            if let Ok(val) = String::from_utf8(attr.value.to_vec()) {
                                if let Ok(v) = val.parse::<i64>() {
                                    current_verse = v;
                                    capturing_verse = true;
                                    current_text.clear();
                                }
                            }
                        } else if attr.key.as_ref() == b"osisID" {
                            if let Ok(val) = String::from_utf8(attr.value.to_vec()) {
                                let parts: Vec<&str> = val.split('.').collect();
                                if parts.len() == 3 {
                                    current_book = expand_osis_book_code(parts[0]);
                                    current_chapter =
                                        parts[1].parse::<i64>().unwrap_or(current_chapter);
                                    current_verse = parts[2].parse::<i64>().unwrap_or(0);
                                    capturing_verse = true;
                                    current_text.clear();
                                }
                            }
                        }
                    }
                }
                b"ve" => {
                    if capturing_verse && !current_text.trim().is_empty() {
                        verses.push(ParsedVerse {
                            book: current_book.clone(),
                            chapter: current_chapter,
                            verse: current_verse,
                            text: current_text.trim().to_string(),
                        });
                    }
                    capturing_verse = false;
                    current_text.clear();
                }
                _ => {}
            },
            Event::Text(e) if capturing_verse => {
                let txt = e.unescape()?.into_owned();
                if !current_text.is_empty() && !current_text.ends_with(' ') {
                    current_text.push(' ');
                }
                current_text.push_str(txt.trim());
            }
            Event::End(ref e) if e.name().as_ref() == b"verse" => {
                if capturing_verse && !current_text.trim().is_empty() {
                    verses.push(ParsedVerse {
                        book: current_book.clone(),
                        chapter: current_chapter,
                        verse: current_verse,
                        text: current_text.trim().to_string(),
                    });
                }
                capturing_verse = false;
                current_text.clear();
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(verses)
}
fn expand_osis_book_code(code: &str) -> String {
    match code.to_uppercase().as_str() {
        "GEN" => "Genesis",
        "EXO" | "EXOD" => "Exodus",
        "LEV" => "Leviticus",
        "NUM" => "Numbers",
        "DEU" | "DEUT" => "Deuteronomy",
        "PSA" | "PS" => "Psalms",
        "PRO" | "PROV" => "Proverbs",
        "ISA" => "Isaiah",
        "MAT" | "MATT" => "Matthew",
        "MRK" | "MARK" => "Mark",
        "LUK" | "LUKE" => "Luke",
        "JHN" | "JOHN" => "John",
        "ACT" | "ACTS" => "Acts",
        "ROM" => "Romans",
        "1CO" | "1COR" => "1 Corinthians",
        "2CO" | "2COR" => "2 Corinthians",
        "GAL" => "Galatians",
        "EPH" => "Ephesians",
        "PHP" | "PHIL" => "Philippians",
        "COL" => "Colossians",
        "HEB" => "Hebrews",
        "JAS" => "James",
        "1PE" | "1PET" => "1 Peter",
        "2PE" | "2PET" => "2 Peter",
        "1JN" | "1JOHN" => "1 John",
        "REV" => "Revelation",
        other => other,
    }
    .to_string()
}
// ============================================================================
// 3. Markdown Sermon Notes Parser
// ============================================================================
fn parse_markdown_sermon(
    content: &str,
    fallback_title: &str,
) -> (String, String, String, Vec<(String, String)>) {
    let mut title = fallback_title.to_string();
    let mut speaker = String::new();
    let mut date = String::new();
    let mut body_start = 0;
    if let Some(stripped) = content.strip_prefix("---\n") {
        if let Some(end_idx) = stripped.find("\n---") {
            let frontmatter = &stripped[..end_idx];
            for line in frontmatter.lines() {
                if let Some((k, v)) = line.split_once(':') {
                    let val = v.trim().trim_matches('"').to_string();
                    match k.trim().to_lowercase().as_str() {
                        "title" => title = val,
                        "speaker" | "preacher" => speaker = val,
                        "date" => date = val,
                        _ => {}
                    }
                }
            }
            body_start = 4 + end_idx + 4;
        }
    }
    let markdown_body = &content[body_start..];
    let mut slides = Vec::new();
    let mut current_heading = title.clone();
    let mut current_lines = Vec::new();
    for line in markdown_body.lines() {
        let trimmed = line.trim();
        if trimmed == "---" {
            if !current_lines.is_empty() {
                slides.push((current_heading.clone(), current_lines.join("\n")));
                current_lines.clear();
            }
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            if !current_lines.is_empty() {
                slides.push((current_heading.clone(), current_lines.join("\n")));
                current_lines.clear();
            }
            title = h.trim().to_string();
            current_heading = title.clone();
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            if !current_lines.is_empty() {
                slides.push((current_heading.clone(), current_lines.join("\n")));
                current_lines.clear();
            }
            current_heading = h.trim().to_string();
        } else if !trimmed.is_empty() {
            current_lines.push(trimmed.to_string());
        }
    }
    if !current_lines.is_empty() {
        slides.push((current_heading, current_lines.join("\n")));
    }
    (title, speaker, date, slides)
}
