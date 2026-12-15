use crate::model::{FileSymbols, SymbolEntry};
use std::fs;
use std::path::Path;

const MAX_SYMBOL_FILE_BYTES: u64 = 256 * 1024;
const MAX_SYMBOLS_PER_FILE: usize = 12;
const MAX_FILES_WITH_SYMBOLS: usize = 40;

pub fn extract_repo_symbols(root: &Path, rel_files: &[String]) -> Vec<FileSymbols> {
    let mut out = Vec::new();
    for rel in rel_files {
        if out.len() >= MAX_FILES_WITH_SYMBOLS {
            break;
        }
        let Some(lang) = detect_lang(rel) else {
            continue;
        };
        let abs = root.join(rel);
        let Ok(meta) = fs::symlink_metadata(&abs) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_SYMBOL_FILE_BYTES {
            continue;
        }
        let Ok(content) = fs::read_to_string(&abs) else {
            continue;
        };
        let symbols = scan_symbols(&content, lang);
        if !symbols.is_empty() {
            out.push(FileSymbols {
                path: rel.clone(),
                symbols,
            });
        }
    }
    out
}

#[derive(Clone, Copy)]
enum Lang {
    Rust,
    JsTs,
    Python,
}

fn detect_lang(rel: &str) -> Option<Lang> {
    let lc = rel.to_ascii_lowercase();
    if lc.ends_with(".rs") {
        Some(Lang::Rust)
    } else if lc.ends_with(".ts")
        || lc.ends_with(".tsx")
        || lc.ends_with(".js")
        || lc.ends_with(".mjs")
        || lc.ends_with(".cjs")
    {
        Some(Lang::JsTs)
    } else if lc.ends_with(".py") {
        Some(Lang::Python)
    } else {
        None
    }
}

fn scan_symbols(content: &str, lang: Lang) -> Vec<SymbolEntry> {
    let mut found = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        if found.len() >= MAX_SYMBOLS_PER_FILE {
            break;
        }
        let line_no = idx + 1;
        let trimmed = raw_line.trim_start();
        let indent = raw_line.len() - trimmed.len();

        let matched = match lang {
            Lang::Rust => match_rust(trimmed),
            Lang::JsTs => match_jsts(trimmed),
            Lang::Python => {
                if indent == 0 {
                    match_python(trimmed)
                } else {
                    None
                }
            }
        };

        if let Some((kind, sig)) = matched {
            found.push(SymbolEntry {
                line: line_no,
                kind: kind.to_string(),
                signature: truncate_sig(&sig, 84),
            });
        }
    }
    found
}

fn match_rust(line: &str) -> Option<(&'static str, String)> {
    let prefixes = [
        ("pub async fn ", "fn"),
        ("pub fn ", "fn"),
        ("pub struct ", "struct"),
        ("pub enum ", "enum"),
        ("pub trait ", "trait"),
        ("pub type ", "type"),
        ("pub const ", "const"),
    ];
    for (prefix, kind) in prefixes {
        if let Some(rest) = line.strip_prefix(prefix) {
            let clean = rest
                .split('{')
                .next()
                .unwrap_or(rest)
                .trim_end_matches(';')
                .trim();
            if !clean.is_empty() {
                return Some((kind, format!("{prefix}{clean}")));
            }
        }
    }
    None
}

fn match_jsts(line: &str) -> Option<(&'static str, String)> {
    let prefixes = [
        ("export async function ", "fn"),
        ("export function ", "fn"),
        ("export class ", "class"),
        ("export interface ", "interface"),
        ("export type ", "type"),
        ("export const ", "const"),
        ("export default function ", "fn"),
        ("export default class ", "class"),
    ];
    for (prefix, kind) in prefixes {
        if let Some(rest) = line.strip_prefix(prefix) {
            let clean = rest
                .split('{')
                .next()
                .unwrap_or(rest)
                .split(" = ")
                .next()
                .unwrap_or(rest)
                .trim_end_matches(';')
                .trim();
            if !clean.is_empty() {
                return Some((kind, format!("{prefix}{clean}")));
            }
        }
    }
    None
}

fn match_python(line: &str) -> Option<(&'static str, String)> {
    let prefixes = [
        ("async def ", "fn"),
        ("def ", "fn"),
        ("class ", "class"),
    ];
    for (prefix, kind) in prefixes {
        if let Some(rest) = line.strip_prefix(prefix) {
            let clean = rest.trim_end_matches(':').trim();
            if !clean.is_empty() && !clean.starts_with('_') {
                return Some((kind, format!("{prefix}{clean}")));
            }
        }
    }
    None
}

fn truncate_sig(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut cut: String = chars[..max_chars.saturating_sub(3)].iter().collect();
        cut.push_str("...");
        cut
    }
}
