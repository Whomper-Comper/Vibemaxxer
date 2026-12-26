//! Reads `library.json` for tools that only need to know where the projects are.
//! `project-library` owns the full schema.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LibraryEntry {
    pub name: String,
    pub path: PathBuf,
    /// The whole entry, for fields such as ports.
    pub raw: Value,
}

/// Every project in the file; empty if it is missing or invalid. Also reads the older format
/// (`projects` with an absolute `path`).
pub fn read_entries(library_json: &Path) -> Vec<LibraryEntry> {
    parse(library_json).unwrap_or_default()
}

fn parse(library_json: &Path) -> Option<Vec<LibraryEntry>> {
    let text = fs::read_to_string(library_json).ok()?;
    let doc: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let root = doc
        .pointer("/settings/root_dir")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .or_else(|| library_json.parent().map(Path::to_path_buf))?;
    let items = doc
        .get("entries")
        .or_else(|| doc.get("projects"))?
        .as_array()?;
    let field = |item: &Value, key: &str| item.get(key).and_then(Value::as_str).map(str::to_string);
    Some(
        items
            .iter()
            .filter_map(|item| {
                let path = field(item, "path")
                    .map(PathBuf::from)
                    .or_else(|| field(item, "relative_path").map(|rel| root.join(rel)))?;
                let name = field(item, "name")
                    .or_else(|| field(item, "id"))
                    .unwrap_or_default();
                Some(LibraryEntry {
                    name: name.trim().to_string(),
                    path,
                    raw: item.clone(),
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_formats_and_survives_bad_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.json");
        fs::write(
            &file,
            "\u{feff}{\"entries\":[{\"name\":\"App\",\"relative_path\":\"web/app\"},{\"name\":\"no path\"}]}",
        )
        .unwrap();
        let entries = read_entries(&file);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "App");
        assert_eq!(entries[0].path, dir.path().join("web/app"));

        fs::write(&file, r#"{"projects":[{"id":"old","path":"D:/old"}]}"#).unwrap();
        assert_eq!(read_entries(&file)[0].path, PathBuf::from("D:/old"));

        fs::write(&file, "not json").unwrap();
        assert!(read_entries(&file).is_empty());
        assert!(read_entries(&dir.path().join("missing.json")).is_empty());
    }
}
