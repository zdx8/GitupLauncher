//! Disk caches for release metadata, ETags and repository descriptions.

fn app_support_dir() -> Option<std::path::PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let trimmed = home.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(std::path::PathBuf::from(trimmed).join("Library/Application Support/GitupLauncher"))
}

/// Where the fetched descriptions are kept between runs.
pub(crate) fn descriptions_path() -> Option<std::path::PathBuf> {
    app_support_dir().map(|d| d.join("descriptions.json"))
}

pub(crate) fn load_descriptions() -> std::collections::BTreeMap<String, String> {
    let Some(path) = descriptions_path() else {
        return std::collections::BTreeMap::new();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return std::collections::BTreeMap::new();
    };
    serde_json::from_str::<std::collections::BTreeMap<String, String>>(&text).unwrap_or_default()
}

pub(crate) fn save_descriptions(map: &std::collections::BTreeMap<String, String>) {
    let Some(path) = descriptions_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, serde_json::to_string_pretty(map).unwrap_or_default());
}

/// The last release read for each repository, kept between runs.
pub(crate) fn releases_path() -> Option<std::path::PathBuf> {
    app_support_dir().map(|d| d.join("releases.json"))
}

pub(crate) fn load_releases() -> std::collections::BTreeMap<String, serde_json::Value> {
    let Some(path) = releases_path() else {
        return std::collections::BTreeMap::new();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return std::collections::BTreeMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub(crate) fn save_releases(map: &std::collections::BTreeMap<String, serde_json::Value>) {
    let Some(path) = releases_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, serde_json::to_string_pretty(map).unwrap_or_default());
}

/// Cached HTTP ETags per repository, kept between runs to save GitHub API quota.
pub(crate) fn etags_path() -> Option<std::path::PathBuf> {
    app_support_dir().map(|d| d.join("etags.json"))
}

pub(crate) fn load_etags() -> std::collections::BTreeMap<String, String> {
    let Some(path) = etags_path() else {
        return std::collections::BTreeMap::new();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return std::collections::BTreeMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub(crate) fn save_etags(map: &std::collections::BTreeMap<String, String>) {
    let Some(path) = etags_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, serde_json::to_string_pretty(map).unwrap_or_default());
}
