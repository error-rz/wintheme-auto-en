use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Deserialize)]
pub struct TranslationFile {
    pub language_code: String,
    pub language_name: String,
    pub strings: HashMap<String, String>,
}

static CURRENT: OnceLock<RwLock<TranslationFile>> = OnceLock::new();
static LANGUAGES: OnceLock<Vec<TranslationFile>> = OnceLock::new();
static ENGLISH: OnceLock<TranslationFile> = OnceLock::new();

fn english() -> &'static TranslationFile {
    ENGLISH.get_or_init(|| {
        serde_json::from_str(include_str!(r"..\translations\en.json"))
            .expect("bundled English translations are invalid")
    })
}

fn current() -> &'static RwLock<TranslationFile> {
    CURRENT.get_or_init(|| RwLock::new(english().clone()))
}

fn translation_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        dirs.push(parent.join("translations"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        let path = cwd.join("translations");
        if !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    dirs
}

fn bundled_languages() -> Vec<TranslationFile> {
    vec![
        english().clone(),
        serde_json::from_str(include_str!(r"..\translations\zh.json"))
            .expect("bundled Chinese translations are invalid"),
    ]
}

fn read_external_file(path: &std::path::Path) -> Option<TranslationFile> {
    match fs::read_to_string(path) {
        Ok(contents) => match serde_json::from_str(&contents) {
            Ok(file) => Some(file),
            Err(error) => {
                crate::state::log(&format!(
                    "Translation file {} is invalid: {error}",
                    path.display()
                ));
                None
            }
        },
        Err(error) => {
            crate::state::log(&format!(
                "Could not read translation file {}: {error}",
                path.display()
            ));
            None
        }
    }
}

fn discover_languages() -> Vec<TranslationFile> {
    let mut languages = bundled_languages();
    let mut dirs = translation_dirs();
    dirs.reverse();
    for dir in dirs {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                crate::state::log(&format!(
                    "Could not list translations directory {}: {error}",
                    dir.display()
                ));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    crate::state::log(&format!(
                        "Could not read an entry in translations directory {}: {error}",
                        dir.display()
                    ));
                    continue;
                }
            };
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let Some(language) = read_external_file(&path) else {
                continue;
            };
            if language.language_code.is_empty()
                || !language
                    .language_code
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
            {
                crate::state::log(&format!(
                    "Ignoring translation file with invalid language_code: {}",
                    path.display()
                ));
                continue;
            }
            if let Some(existing) = languages
                .iter_mut()
                .find(|existing| existing.language_code == language.language_code)
            {
                *existing = language;
            } else {
                languages.push(language);
            }
        }
    }
    languages.sort_by(|a, b| a.language_name.cmp(&b.language_name));
    languages
}

pub fn available_languages() -> Vec<TranslationFile> {
    LANGUAGES.get_or_init(discover_languages).clone()
}

pub fn select_language(code: &str) -> Result<(), String> {
    let language = available_languages()
        .into_iter()
        .find(|language| language.language_code == code)
        .ok_or_else(|| format!("No translation file found for language '{code}'"))?;
    *current()
        .write()
        .map_err(|error| format!("Could not update selected language: {error}"))? = language;
    Ok(())
}

pub fn selected_language() -> String {
    current()
        .read()
        .map(|language| language.language_code.clone())
        .unwrap_or_else(|_| "en".into())
}

pub fn language_code_at(index: usize) -> Option<String> {
    available_languages()
        .get(index)
        .map(|language| language.language_code.clone())
}

pub fn text(key: &str) -> String {
    let fallback = english();
    current()
        .read()
        .ok()
        .and_then(|language| language.strings.get(key).cloned())
        .or_else(|| fallback.strings.get(key).cloned())
        .unwrap_or_else(|| key.to_string())
}

pub fn format(key: &str, values: &[(&str, &str)]) -> String {
    let mut output = text(key);
    for (name, value) in values {
        output = output.replace(&format!("{{{name}}}"), value);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn bundled_languages_have_matching_keys() {
        let english_keys: HashSet<_> = english().strings.keys().collect();
        let chinese: TranslationFile =
            serde_json::from_str(include_str!(r"..\translations\zh.json")).unwrap();
        let chinese_keys: HashSet<_> = chinese.strings.keys().collect();
        assert_eq!(english_keys, chinese_keys);
    }

    #[test]
    fn translation_templates_replace_placeholders() {
        assert_eq!(
            format("app.title", &[("version", "1.2.3"), ("build", "abc123")]),
            "WinTheme Auto v1.2.3-abc123"
        );
    }
}
