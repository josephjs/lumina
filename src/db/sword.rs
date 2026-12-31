use crate::db::LuminaDb;
use flate2::read::ZlibDecoder;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwordModuleInfo {
    pub code: String,
    pub description: String,
    pub data_dir: PathBuf,
    pub is_compressed: bool,
}

/// Scans BibleTime / CrossWire SWORD directories (`~/.sword` and `/usr/share/sword`)
/// for installed Bible modules (`zText` and `RawText`).
pub fn discover_sword_modules() -> Vec<SwordModuleInfo> {
    let mut base_dirs = vec![PathBuf::from("/usr/share/sword")];
    if let Some(home) = dirs::home_dir() {
        base_dirs.push(home.join(".sword"));
    }

    let mut modules = Vec::new();

    for base in base_dirs {
        let mods_d = base.join("mods.d");
        let Ok(entries) = std::fs::read_dir(&mods_d) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("conf") {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };

            let mut code = String::new();
            let mut description = String::new();
            let mut rel_data_path = String::new();
            let mut mod_drv = String::new();

            for line in content.lines() {
                let t = line.trim();
                if t.starts_with('[') && t.ends_with(']') && code.is_empty() {
                    code = t[1..t.len() - 1].trim().to_string();
                } else if let Some(val) = t.strip_prefix("Description=") {
                    description = val.trim().to_string();
                } else if let Some(val) = t.strip_prefix("DataPath=") {
                    rel_data_path = val.trim().trim_start_matches("./").to_string();
                } else if let Some(val) = t.strip_prefix("ModDrv=") {
                    mod_drv = val.trim().to_string();
                }
            }

            let is_compressed = mod_drv.starts_with("zText");
            let is_raw = mod_drv.starts_with("RawText");

            if (is_compressed || is_raw) && !code.is_empty() && !rel_data_path.is_empty() {
                let data_dir = base.join(&rel_data_path);
                if data_dir.exists() && !modules.iter().any(|m: &SwordModuleInfo| m.code == code) {
                    modules.push(SwordModuleInfo {
                        code,
                        description,
                        data_dir,
                        is_compressed,
                    });
                }
            }
        }
    }

    modules.sort_by(|a, b| a.code.cmp(&b.code));
    modules
}

/// Canonical KJV 66-book versification table `(BookName, &[verse_count_per_chapter])`.
const KJV_BOOKS: &[(&str, &[u16])] = &[
    // Old Testament (39 books)
    (
        "Genesis",
        &[
            31, 25, 24, 26, 32, 22, 24, 22, 29, 32, 32, 20, 18, 24, 21, 16, 27, 33, 38, 18, 34, 24,
            20, 67, 34, 35, 46, 22, 35, 43, 55, 32, 20, 31, 29, 43, 36, 30, 23, 23, 57, 38, 34, 34,
            28, 34, 31, 22, 33, 26,
        ],
    ),
    (
        "Exodus",
        &[
            22, 25, 22, 31, 23, 30, 25, 32, 35, 29, 10, 51, 22, 31, 27, 36, 16, 27, 25, 26, 36, 31,
            33, 18, 40, 37, 21, 43, 46, 38, 18, 35, 23, 35, 35, 38, 29, 31, 43, 38,
        ],
    ),
    (
        "Leviticus",
        &[
            17, 16, 17, 35, 19, 30, 38, 36, 24, 20, 47, 8, 59, 57, 33, 34, 16, 30, 37, 27, 24, 33,
            44, 23, 55, 46, 34,
        ],
    ),
    (
        "Numbers",
        &[
            54, 34, 51, 49, 31, 27, 89, 26, 23, 36, 35, 16, 33, 45, 41, 50, 13, 32, 22, 29, 35, 41,
            30, 25, 18, 65, 23, 31, 40, 16, 54, 42, 56, 29, 34, 13,
        ],
    ),
    (
        "Deuteronomy",
        &[
            46, 37, 29, 49, 33, 25, 26, 20, 29, 22, 32, 32, 18, 29, 23, 22, 20, 22, 21, 20, 23, 30,
            25, 22, 19, 19, 26, 68, 29, 20, 30, 52, 29, 12,
        ],
    ),
    (
        "Joshua",
        &[
            18, 24, 17, 24, 15, 27, 26, 35, 27, 43, 23, 24, 33, 15, 63, 10, 18, 28, 51, 9, 45, 34,
            16, 33,
        ],
    ),
    (
        "Judges",
        &[
            36, 23, 31, 24, 31, 40, 25, 35, 57, 18, 40, 15, 25, 20, 20, 31, 13, 31, 30, 48, 25,
        ],
    ),
    ("Ruth", &[22, 23, 18, 22]),
    (
        "1 Samuel",
        &[
            28, 36, 21, 22, 12, 21, 17, 22, 27, 27, 15, 25, 23, 52, 35, 23, 58, 30, 24, 42, 15, 23,
            29, 22, 44, 25, 12, 25, 11, 31, 13,
        ],
    ),
    (
        "2 Samuel",
        &[
            27, 32, 39, 12, 25, 23, 29, 18, 13, 19, 27, 31, 39, 33, 37, 23, 29, 33, 43, 26, 22, 51,
            39, 25,
        ],
    ),
    (
        "1 Kings",
        &[
            53, 46, 28, 34, 18, 38, 51, 66, 28, 29, 43, 33, 34, 31, 34, 34, 24, 46, 21, 43, 29, 53,
        ],
    ),
    (
        "2 Kings",
        &[
            18, 25, 27, 44, 27, 33, 20, 29, 37, 36, 21, 21, 25, 29, 38, 20, 41, 37, 37, 21, 26, 20,
            37, 20, 30,
        ],
    ),
    (
        "1 Chronicles",
        &[
            54, 55, 24, 43, 26, 81, 40, 40, 44, 14, 47, 40, 14, 17, 29, 43, 27, 17, 19, 8, 30, 19,
            32, 31, 31, 32, 34, 21, 30,
        ],
    ),
    (
        "2 Chronicles",
        &[
            17, 18, 17, 22, 14, 42, 22, 18, 31, 19, 23, 16, 22, 15, 19, 14, 19, 34, 11, 37, 20, 12,
            21, 27, 28, 23, 9, 27, 36, 27, 21, 33, 25, 33, 27, 23,
        ],
    ),
    ("Ezra", &[11, 70, 13, 24, 17, 22, 28, 36, 15, 44]),
    (
        "Nehemiah",
        &[11, 20, 32, 23, 19, 19, 73, 18, 38, 39, 36, 47, 31],
    ),
    ("Esther", &[22, 23, 15, 17, 14, 14, 10, 17, 32, 3]),
    (
        "Job",
        &[
            22, 13, 26, 21, 27, 30, 21, 22, 35, 22, 20, 25, 28, 22, 35, 22, 16, 21, 29, 29, 34, 30,
            17, 25, 6, 14, 23, 28, 25, 31, 40, 22, 33, 37, 16, 33, 24, 41, 30, 24, 34, 17,
        ],
    ),
    (
        "Psalms",
        &[
            6, 12, 8, 8, 12, 10, 17, 9, 20, 18, 7, 8, 6, 7, 5, 11, 15, 50, 14, 9, 13, 31, 6, 10,
            22, 12, 14, 9, 11, 12, 24, 11, 22, 22, 28, 12, 40, 22, 13, 17, 13, 11, 5, 26, 17, 11,
            9, 14, 20, 23, 19, 9, 6, 7, 23, 13, 11, 11, 17, 12, 8, 12, 11, 10, 13, 20, 7, 35, 36,
            5, 24, 20, 28, 23, 10, 12, 20, 72, 13, 19, 16, 8, 18, 12, 13, 17, 7, 18, 52, 17, 16,
            15, 5, 23, 11, 13, 12, 9, 9, 5, 8, 28, 22, 35, 45, 48, 43, 13, 31, 7, 10, 10, 9, 8, 18,
            19, 2, 29, 176, 7, 8, 9, 4, 8, 5, 6, 5, 6, 8, 8, 3, 18, 3, 3, 21, 26, 9, 8, 24, 13, 10,
            7, 12, 15, 21, 10, 20, 14, 9, 6,
        ],
    ),
    (
        "Proverbs",
        &[
            33, 22, 35, 27, 23, 35, 27, 36, 18, 32, 31, 28, 25, 35, 33, 33, 28, 24, 29, 30, 31, 29,
            35, 34, 28, 28, 27, 28, 27, 33, 31,
        ],
    ),
    (
        "Ecclesiastes",
        &[18, 26, 22, 16, 20, 12, 29, 17, 18, 20, 10, 14],
    ),
    ("Song of Solomon", &[17, 17, 11, 16, 16, 13, 13, 14]),
    (
        "Isaiah",
        &[
            31, 22, 26, 6, 30, 13, 25, 22, 21, 34, 16, 6, 22, 32, 9, 14, 14, 7, 25, 6, 17, 25, 18,
            23, 12, 21, 13, 29, 24, 33, 9, 20, 24, 17, 10, 22, 38, 22, 8, 31, 29, 25, 28, 28, 25,
            13, 15, 22, 26, 11, 23, 15, 12, 17, 13, 12, 21, 14, 21, 22, 11, 12, 19, 12, 25, 24,
        ],
    ),
    (
        "Jeremiah",
        &[
            19, 37, 25, 31, 31, 30, 34, 22, 26, 25, 23, 17, 27, 22, 21, 21, 27, 23, 15, 18, 14, 30,
            40, 10, 38, 24, 22, 17, 32, 24, 40, 44, 26, 22, 19, 32, 21, 28, 18, 16, 18, 22, 13, 30,
            5, 28, 7, 47, 39, 46, 64, 34,
        ],
    ),
    ("Lamentations", &[22, 22, 66, 22, 22]),
    (
        "Ezekiel",
        &[
            28, 10, 27, 17, 17, 14, 27, 18, 11, 22, 25, 28, 23, 23, 8, 63, 24, 32, 14, 49, 32, 31,
            49, 27, 17, 21, 36, 26, 21, 26, 18, 32, 33, 31, 15, 38, 28, 23, 29, 49, 26, 20, 27, 31,
            25, 24, 23, 35,
        ],
    ),
    ("Daniel", &[21, 49, 30, 37, 31, 28, 28, 27, 27, 21, 45, 13]),
    (
        "Hosea",
        &[11, 23, 5, 19, 15, 11, 16, 14, 17, 15, 12, 14, 16, 9],
    ),
    ("Joel", &[20, 32, 21]),
    ("Amos", &[15, 16, 15, 13, 27, 14, 17, 14, 15]),
    ("Obadiah", &[21]),
    ("Jonah", &[17, 10, 10, 11]),
    ("Micah", &[16, 13, 12, 13, 15, 16, 20]),
    ("Nahum", &[15, 13, 19]),
    ("Habakkuk", &[17, 20, 19]),
    ("Zephaniah", &[18, 15, 20]),
    ("Haggai", &[15, 23]),
    (
        "Zechariah",
        &[21, 13, 10, 14, 11, 15, 14, 23, 17, 12, 17, 14, 9, 21],
    ),
    ("Malachi", &[14, 17, 18, 6]),
    // New Testament (27 books)
    (
        "Matthew",
        &[
            25, 23, 17, 25, 48, 34, 29, 34, 38, 42, 30, 50, 58, 36, 39, 28, 27, 35, 30, 34, 46, 46,
            39, 51, 46, 75, 66, 20,
        ],
    ),
    (
        "Mark",
        &[
            45, 28, 35, 41, 43, 56, 37, 38, 50, 52, 33, 44, 37, 72, 47, 20,
        ],
    ),
    (
        "Luke",
        &[
            80, 52, 38, 44, 39, 49, 50, 56, 62, 42, 54, 59, 35, 35, 32, 31, 37, 43, 48, 47, 38, 71,
            56, 53,
        ],
    ),
    (
        "John",
        &[
            51, 25, 36, 54, 47, 71, 53, 59, 41, 42, 57, 50, 38, 31, 27, 33, 26, 40, 42, 31, 25,
        ],
    ),
    (
        "Acts",
        &[
            26, 47, 26, 37, 42, 15, 60, 40, 43, 48, 30, 25, 52, 28, 41, 40, 34, 28, 41, 38, 40, 30,
            35, 27, 27, 32, 44, 31,
        ],
    ),
    (
        "Romans",
        &[
            32, 29, 31, 25, 21, 23, 25, 39, 33, 21, 36, 21, 14, 23, 33, 27,
        ],
    ),
    (
        "1 Corinthians",
        &[
            31, 16, 23, 21, 13, 20, 40, 13, 27, 33, 34, 31, 13, 40, 58, 24,
        ],
    ),
    (
        "2 Corinthians",
        &[24, 17, 18, 18, 21, 18, 16, 24, 15, 18, 33, 21, 14],
    ),
    ("Galatians", &[24, 21, 29, 31, 26, 18]),
    ("Ephesians", &[23, 22, 21, 32, 33, 24]),
    ("Philippians", &[30, 30, 21, 23]),
    ("Colossians", &[29, 23, 25, 18]),
    ("1 Thessalonians", &[10, 20, 13, 18, 28]),
    ("2 Thessalonians", &[12, 17, 18]),
    ("1 Timothy", &[20, 15, 16, 16, 25, 21]),
    ("2 Timothy", &[18, 26, 17, 22]),
    ("Titus", &[16, 15, 15]),
    ("Philemon", &[25]),
    (
        "Hebrews",
        &[14, 18, 19, 16, 14, 20, 28, 13, 28, 39, 40, 29, 25],
    ),
    ("James", &[27, 26, 18, 17, 20]),
    ("1 Peter", &[25, 25, 22, 19, 14]),
    ("2 Peter", &[21, 22, 18]),
    ("1 John", &[10, 29, 24, 21, 21]),
    ("2 John", &[13]),
    ("3 John", &[14]),
    ("Jude", &[25]),
    (
        "Revelation",
        &[
            20, 29, 22, 11, 14, 17, 17, 13, 21, 11, 19, 17, 18, 20, 8, 21, 18, 24, 21, 15, 27, 21,
        ],
    ),
];

/// Strips OSIS/ThML/GBF XML tags from SWORD verse entries to leave clean readable text.
fn strip_sword_markup(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads all verses from a compressed `zText` SWORD testament (`ot` or `nt`).
fn read_ztext_testament(dir: &Path, prefix: &str) -> Result<Vec<String>, String> {
    let bzs_path = dir.join(format!("{prefix}.bzs"));
    let bzv_path = dir.join(format!("{prefix}.bzv"));
    let bzz_path = dir.join(format!("{prefix}.bzz"));

    if !bzs_path.exists() || !bzv_path.exists() || !bzz_path.exists() {
        return Ok(Vec::new());
    }

    let bzs_bytes = std::fs::read(&bzs_path).map_err(|e| e.to_string())?;
    let bzv_bytes = std::fs::read(&bzv_path).map_err(|e| e.to_string())?;
    let mut bzz_file = File::open(&bzz_path).map_err(|e| e.to_string())?;

    // Each block entry in .bzs is 12 bytes: (comp_offset: u32, comp_size: u32, uncomp_size: u32)
    let mut blocks: Vec<Option<Vec<u8>>> = vec![None; bzs_bytes.len() / 12];

    let mut verses = Vec::with_capacity(bzv_bytes.len() / 10);
    // Each verse entry in .bzv is 10 bytes: (block_num: u32, verse_offset: u32, verse_size: u16)
    for chunk in bzv_bytes.chunks_exact(10) {
        let block_num = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
        let verse_offset = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as usize;
        let verse_size = u16::from_le_bytes([chunk[8], chunk[9]]) as usize;

        if verse_size == 0 || block_num >= blocks.len() {
            verses.push(String::new());
            continue;
        }

        if blocks[block_num].is_none() {
            let b_off = block_num * 12;
            let comp_offset = u32::from_le_bytes([
                bzs_bytes[b_off],
                bzs_bytes[b_off + 1],
                bzs_bytes[b_off + 2],
                bzs_bytes[b_off + 3],
            ]) as u64;
            let comp_size = u32::from_le_bytes([
                bzs_bytes[b_off + 4],
                bzs_bytes[b_off + 5],
                bzs_bytes[b_off + 6],
                bzs_bytes[b_off + 7],
            ]) as usize;
            bzz_file
                .seek(SeekFrom::Start(comp_offset))
                .map_err(|e| e.to_string())?;
            let mut comp_buf = vec![0u8; comp_size];
            bzz_file
                .read_exact(&mut comp_buf)
                .map_err(|e| e.to_string())?;
            let mut decoder = ZlibDecoder::new(&comp_buf[..]);
            let mut decompressed = Vec::new();
            decoder
                .read_to_end(&mut decompressed)
                .map_err(|e| format!("Zlib error in {prefix}: {e}"))?;
            blocks[block_num] = Some(decompressed);
        }
        if let Some(ref block_data) = blocks[block_num] {
            let end = (verse_offset + verse_size).min(block_data.len());
            if verse_offset < end {
                let raw_str = String::from_utf8_lossy(&block_data[verse_offset..end]);
                verses.push(strip_sword_markup(&raw_str));
            } else {
                verses.push(String::new());
            }
        }
    }
    Ok(verses)
}
/// Reads all verses from an uncompressed RawText SWORD testament (ot or nt).
fn read_rawtext_testament(dir: &Path, prefix: &str) -> Result<Vec<String>, String> {
    let vss_path = dir.join(format!("{prefix}.vss"));
    let dat_path = dir.join(prefix);
    if !vss_path.exists() || !dat_path.exists() {
        return Ok(Vec::new());
    }
    let vss_bytes = std::fs::read(&vss_path).map_err(|e| e.to_string())?;
    let dat_bytes = std::fs::read(&dat_path).map_err(|e| e.to_string())?;
    let mut verses = Vec::with_capacity(vss_bytes.len() / 6);
    // Each entry in .vss is 6 bytes: (offset: u32, size: u16)
    for chunk in vss_bytes.chunks_exact(6) {
        let offset = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
        let size = u16::from_le_bytes([chunk[4], chunk[5]]) as usize;

        let end = (offset + size).min(dat_bytes.len());
        if size > 0 && offset < end {
            let raw_str = String::from_utf8_lossy(&dat_bytes[offset..end]);
            verses.push(strip_sword_markup(&raw_str));
        } else {
            verses.push(String::new());
        }
    }
    Ok(verses)
}
impl LuminaDb {
    /// Imports a BibleTime SWORD module into SQLite if not already cached, and returns
    /// the number of verses available for that translation.
    pub async fn ensure_sword_module_loaded(
        &self,
        module: &SwordModuleInfo,
    ) -> Result<usize, String> {
        let existing_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM bible_verses WHERE translation = ?1")
                .bind(&module.code)
                .fetch_one(&self.pool)
                .await
                .map_err(|e| e.to_string())?;
        if existing_count > 0 {
            return Ok(existing_count as usize);
        }
        let (ot_entries, nt_entries) = if module.is_compressed {
            (
                read_ztext_testament(&module.data_dir, "ot")?,
                read_ztext_testament(&module.data_dir, "nt")?,
            )
        } else {
            (
                read_rawtext_testament(&module.data_dir, "ot")?,
                read_rawtext_testament(&module.data_dir, "nt")?,
            )
        };
        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;
        let mut inserted = 0usize;
        // SWORD versification layout:
        // Index 0 = Module header, Index 1 = OT header, Index 2 = Genesis header,
        // Index 3 = Genesis 1 header, Index 4 = Genesis 1:1 ...
        let mut cursor = 4usize;
        for (book_idx, (book_name, chapters)) in KJV_BOOKS.iter().enumerate() {
            if book_idx == 39 {
                // Switch to New Testament stream (Index 0 = NT header, 1 = Matt header, 2 = Matt 1 header, 3 = Matt 1:1)
                cursor = 3;
            }
            let stream = if book_idx < 39 {
                &ot_entries
            } else {
                &nt_entries
            };
            if book_idx > 0 && book_idx != 39 {
                cursor += 1; // Book intro slot
            }
            for (ch_idx, &verse_count) in chapters.iter().enumerate() {
                if ch_idx > 0 {
                    cursor += 1; // Chapter intro slot
                }
                let chapter_num = (ch_idx + 1) as i64;
                for v in 1..=verse_count {
                    if let Some(text) = stream.get(cursor) {
                        let clean = text.trim();
                        if !clean.is_empty() {
                            sqlx::query(
                "INSERT OR IGNORE INTO bible_verses (translation, book, chapter, verse, text)
                VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .bind(&module.code)
                .bind(*book_name)
                .bind(chapter_num)
                .bind(v as i64)
                .bind(clean)
                .execute(&mut *tx)
                .await
                .map_err(|e| e.to_string())?;
                            inserted += 1;
                        }
                    }
                    cursor += 1;
                }
            }
        }
        tx.commit().await.map_err(|e| e.to_string())?;
        let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);")
            .execute(&self.pool)
            .await;
        Ok(inserted)
    }
}
