use crate::db::LuminaDb;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct TransferReport {
    pub songs_processed: usize,
    pub sermons_processed: usize,
    pub verses_processed: usize,
}

impl LuminaDb {
    /// Exports every Song as an OpenLyrics `.xml` file and every Sermon as a `.md` file
    /// into `target_dir`, producing files that `import_files` can re-import directly.
    pub async fn export_library_to_dir(&self, target_dir: &Path) -> Result<TransferReport, String> {
        tokio::fs::create_dir_all(target_dir)
            .await
            .map_err(|e| format!("Failed to create export folder: {e}"))?;

        let mut report = TransferReport::default();

        // 1. Export all Songs as OpenLyrics XML (`<title>.xml`)
        let songs: Vec<(i64, String, String, String)> =
            sqlx::query_as("SELECT id, title, author, ccli FROM songs ORDER BY title ASC")
                .fetch_all(&self.pool)
                .await
                .map_err(|e| format!("Failed to query songs: {e}"))?;

        for (song_id, title, author, ccli) in songs {
            let slides: Vec<(String, String)> = sqlx::query_as(
                "SELECT section_label, lyrics FROM song_slides WHERE song_id = ?1 ORDER BY slide_order ASC",
            )
            .bind(song_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to query song slides: {e}"))?;

            let xml = format_openlyrics_xml(&title, &author, &ccli, &slides);
            let filename = format!("{}.xml", sanitize_filename(&title));
            let file_path = target_dir.join(filename);

            tokio::fs::write(&file_path, xml)
                .await
                .map_err(|e| format!("Failed to write {}: {e}", file_path.display()))?;

            report.songs_processed += 1;
        }

        // 2. Export all Sermons as Markdown with YAML frontmatter (`<title>.md`)
        let sermons: Vec<(i64, String, String)> =
            sqlx::query_as("SELECT id, title, speaker FROM sermons ORDER BY title ASC")
                .fetch_all(&self.pool)
                .await
                .map_err(|e| format!("Failed to query sermons: {e}"))?;

        for (sermon_id, title, speaker) in sermons {
            let slides: Vec<(String, String)> = sqlx::query_as(
                "SELECT heading, body FROM preaching_slides WHERE sermon_id = ?1 ORDER BY slide_order ASC",
            )
            .bind(sermon_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to query sermon slides: {e}"))?;

            let md = format_sermon_markdown(&title, &speaker, &slides);
            let filename = format!("{}.md", sanitize_filename(&title));
            let file_path = target_dir.join(filename);

            tokio::fs::write(&file_path, md)
                .await
                .map_err(|e| format!("Failed to write {}: {e}", file_path.display()))?;

            report.sermons_processed += 1;
        }

        Ok(report)
    }

    /// Imports one or more `.xml` (OpenLyrics or Bible XML) and `.md` (Sermon Markdown) files
    /// into SQLite, preserving full multi-slide structure.
    pub async fn import_files(
        &self,
        paths: &[PathBuf],
        default_translation: &str,
    ) -> Result<TransferReport, String> {
        let mut report = TransferReport::default();

        for path in paths {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_lowercase();

            if ext == "md" || ext == "markdown" {
                let summary = self
                    .import_markdown_sermon(path)
                    .await
                    .map_err(|e| format!("Failed importing {}: {e}", path.display()))?;
                report.sermons_processed += summary.sermons_imported;
            } else if ext == "xml" {
                match self.import_openlyrics_file(path).await {
                    Ok(summary) => {
                        report.songs_processed += summary.songs_imported;
                    }
                    Err(_) => {
                        let summary = self
                            .import_bible_xml(path, default_translation)
                            .await
                            .map_err(|e| format!("Failed importing {}: {e}", path.display()))?;
                        report.verses_processed += summary.verses_imported;
                    }
                }
            }
        }

        Ok(report)
    }
}

fn format_openlyrics_xml(
    title: &str,
    author: &str,
    ccli: &str,
    slides: &[(String, String)],
) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<song xmlns=\"http://openlyrics.info\" version=\"0.9\">\n  <properties>\n    <titles>\n",
    );
    xml.push_str(&format!("      <title>{}</title>\n", escape_xml(title)));
    xml.push_str("    </titles>\n");

    if !author.trim().is_empty() {
        xml.push_str("    <authors>\n");
        xml.push_str(&format!("      <author>{}</author>\n", escape_xml(author)));
        xml.push_str("    </authors>\n");
    }

    if !ccli.trim().is_empty() {
        xml.push_str(&format!("    <ccliNo>{}</ccliNo>\n", escape_xml(ccli)));
    }

    xml.push_str("  </properties>\n  <lyrics>\n");

    for (idx, (label, lyrics)) in slides.iter().enumerate() {
        let verse_name = if label.trim().is_empty() {
            format!("v{}", idx + 1)
        } else {
            label.trim().to_string()
        };
        let lines_joined = lyrics
            .lines()
            .map(escape_xml)
            .collect::<Vec<_>>()
            .join("<br/>");
        xml.push_str(&format!(
            "    <verse name=\"{}\">\n      <lines>{}</lines>\n    </verse>\n",
            escape_xml(&verse_name),
            lines_joined
        ));
    }

    xml.push_str("  </lyrics>\n</song>\n");
    xml
}

fn format_sermon_markdown(title: &str, speaker: &str, slides: &[(String, String)]) -> String {
    let mut md = format!("---\ntitle: \"{}\"\n", title.replace('"', "\\\""));
    if !speaker.trim().is_empty() {
        md.push_str(&format!("speaker: \"{}\"\n", speaker.replace('"', "\\\"")));
    }
    md.push_str("---\n\n");

    for (idx, (heading, body)) in slides.iter().enumerate() {
        if idx > 0 {
            md.push_str("\n---\n\n");
        }
        if !heading.trim().is_empty() {
            md.push_str(&format!("# {}\n\n", heading.trim()));
        }
        md.push_str(body.trim());
        md.push('\n');
    }

    md
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();

    if clean.is_empty() {
        "untitled".to_string()
    } else {
        clean
    }
}
