//! Files by name, from the index Windows already keeps. Only that index is
//! asked: nothing is crawled, and no index of Booki's own exists.
use crate::{util, win};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

const MOST: usize = 6;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct FoundFile {
    pub path: String,
    pub name: String,
    /// The folder it is in.
    pub place: String,
    pub is_dir: bool,
}

/// The words of a query, without anything that means something to the index's
/// query language (quotes, wildcards): only letters, digits and `-_.` stay.
fn words(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect::<String>()
        })
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .take(6)
        .collect()
}

/// Every word starts a word of the name, or the name itself. Start-menu
/// shortcuts are left to the list of apps.
pub(crate) fn statement(query: &str) -> Option<String> {
    let words = words(query);
    if words.is_empty() {
        return None;
    }
    let names: String = words
        .iter()
        .map(|word| {
            // `_` stands for any letter there; brackets make it itself.
            let literal = word.replace('_', "[_]");
            format!(
                " AND (CONTAINS(System.FileName, '\"{word}*\"') OR System.FileName LIKE '{literal}%')"
            )
        })
        .collect();
    Some(format!(
        "SELECT TOP {} System.ItemUrl, System.ItemType FROM SystemIndex WHERE SCOPE='file:'{names} AND System.FileExtension <> '.lnk' AND System.FileExtension <> '.url' ORDER BY System.DateModified DESC",
        MOST * 3
    ))
}

/// One row of the index: `file:C:/Users/me/a.pdf` and `.pdf` (or `Directory`).
/// The address is used because the path meant for people can be translated.
pub(crate) fn found(url: &str, kind: &str) -> Option<FoundFile> {
    let path = url.strip_prefix("file:")?.trim_start_matches('/');
    let path = path.replace('/', "\\");
    let (place, name) = path.trim_end_matches('\\').rsplit_once('\\')?;
    // What programs keep for themselves is not what anyone is looking for.
    let hidden = path.split('\\').any(|part| {
        part.starts_with(['.', '$', '~']) || part == "node_modules" || part == "AppData"
    });
    (!hidden && !name.is_empty()).then(|| FoundFile {
        name: name.to_string(),
        place: place.to_string(),
        is_dir: kind == "Directory",
        path: path.clone(),
    })
}

/// One search at a time; a newer one makes the waiting ones pointless.
static NEWEST: AtomicU64 = AtomicU64::new(0);
static TURN: Mutex<()> = Mutex::new(());

#[tauri::command]
pub(crate) async fn search_files(query: String) -> Vec<FoundFile> {
    let mine = NEWEST.fetch_add(1, Ordering::SeqCst) + 1;
    util::blocking(move || {
        let Some(statement) = statement(&query) else {
            return Vec::new();
        };
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        if NEWEST.load(Ordering::SeqCst) != mine {
            return Vec::new();
        }
        match win::index_rows(&statement) {
            Ok(rows) => rows
                .iter()
                .filter_map(|(url, kind)| found(url, kind))
                .take(MOST)
                .collect(),
            Err(error) => {
                log::debug!("Windows' index did not answer: {error}");
                Vec::new()
            }
        }
    })
    .await
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_can_only_ever_be_words() {
        let sql = statement("Informe'; DROP \"x\" 2026%").unwrap();
        assert!(sql.contains("'\"Informe*\"'") && sql.contains("LIKE '2026%'"));
        assert!(!sql.contains(';') && !sql.contains("''"));
        assert_eq!(sql.matches("CONTAINS").count(), 4);
        assert!(statement("a_b").unwrap().contains("LIKE 'a[_]b%'"));
        assert_eq!(statement("  '\" % "), None);
    }

    #[test]
    fn rows_become_paths_and_hidden_places_do_not() {
        assert_eq!(
            found("file:C:/Users/me/Docs/Año 1.pdf", ".pdf"),
            Some(FoundFile {
                path: "C:\\Users\\me\\Docs\\Año 1.pdf".into(),
                name: "Año 1.pdf".into(),
                place: "C:\\Users\\me\\Docs".into(),
                is_dir: false,
            })
        );
        assert!(found("file:C:/Users/me/Docs", "Directory").unwrap().is_dir);
        assert_eq!(found("file:C:/Users/me/AppData/x.txt", ".txt"), None);
        assert_eq!(found("file:C:/p/node_modules/x.js", ".js"), None);
        assert_eq!(found("mapi://x", ""), None);
    }
}
