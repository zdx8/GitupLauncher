//! Application state, persistent settings, and disk caches.

use crate::catalog;
use crate::github::{ReleaseFetch, ReleaseInfo};
use crate::version;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Grid,
    List,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Name,
    Updated,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JobPhase {
    Downloading,
    Installing,
}

pub struct Job {
    pub progress: f32,
    pub speed: f32,
    pub last: Option<(u64, std::time::Instant)>,
    pub done: u64,
    pub total: u64,
    pub phase: JobPhase,
    pub cancel: Arc<AtomicBool>,
}

pub enum FetchState {
    Pending,
    Done(Result<ReleaseInfo, String>),
}

pub struct RepoState {
    pub fetch: FetchState,
    pub installed: Option<String>,
    pub job: Option<Job>,
}

pub enum Msg {
    Meta { gen: u64, idx: usize, result: Result<ReleaseFetch, String> },
    Progress { gen: u64, idx: usize, done: u64, total: u64 },
    Installing { gen: u64, idx: usize },
    Done { gen: u64, idx: usize, bundle: Option<String>, result: Result<String, String> },
    Uninstalled { gen: u64, idx: usize, result: Result<(), String> },
    Versions { gen: u64, idx: usize, result: Result<Vec<ReleaseInfo>, String> },
    Description { slug: String, text: String },
    Icon { gen: u64, idx: usize, width: u32, height: u32, uv: (f32, f32, f32, f32), rgba: Vec<u8> },
    SelfUpdateChecked(Result<ReleaseFetch, String>),
    SelfUpdateProgress { done: u64, total: u64 },
    SelfUpdateStaging,
    SelfUpdateReady { version: String, staged_app: PathBuf, staging_dir: PathBuf },
    SelfUpdateError(String),
    PickedInstallDir(String),
}

pub fn effective_bundle<'a>(
    slug: &str,
    default_bundle: &'a str,
    overrides: &'a BTreeMap<String, String>,
) -> &'a str {
    overrides.get(slug).map(String::as_str).filter(|s| !s.is_empty()).unwrap_or(default_bundle)
}

pub struct State {
    pub repos: Vec<RepoState>,
    pub subscribed: Vec<bool>,
    pub layout: Layout,
    pub sort: SortBy,
    pub status: String,
}

impl State {
    pub fn new() -> Self {
        let n = catalog::repos().len();
        Self {
            repos: (0..n).map(|_| RepoState { fetch: FetchState::Pending, installed: None, job: None }).collect(),
            subscribed: vec![true; n],
            layout: Layout::Grid,
            sort: SortBy::Name,
            status: "正在检查更新…".to_string(),
        }
    }

    pub fn rescan_installed(&mut self, install_dir: &str, overrides: &BTreeMap<String, String>) {
        for (i, repo) in catalog::repos().iter().enumerate() {
            if i < self.repos.len() {
                let bundle = effective_bundle(repo.slug, repo.bundle, overrides);
                self.repos[i].installed = crate::install::installed_version_for(bundle, install_dir, Some(repo.slug));
            }
        }
    }

    pub fn set_all_fetching(&mut self) {
        for r in &mut self.repos {
            r.fetch = FetchState::Pending;
        }
    }

    pub fn release(&self, idx: usize) -> Option<&ReleaseInfo> {
        match &self.repos.get(idx)?.fetch {
            FetchState::Done(Ok(rel)) => Some(rel),
            _ => None,
        }
    }

    pub fn fetch_error(&self, idx: usize) -> Option<&str> {
        match &self.repos.get(idx)?.fetch {
            FetchState::Done(Err(e)) => Some(e.as_str()),
            _ => None,
        }
    }

    pub fn is_fetching(&self, idx: usize) -> bool {
        matches!(self.repos[idx].fetch, FetchState::Pending)
    }

    pub fn is_installed(&self, idx: usize) -> bool {
        self.repos[idx].installed.is_some()
    }

    pub fn busy(&self, idx: usize) -> bool {
        self.repos[idx].job.is_some()
    }

    pub fn has_update(&self, idx: usize) -> bool {
        let (Some(inst), Some(rel)) = (self.repos[idx].installed.as_deref(), self.release(idx)) else {
            return false;
        };
        matches!(
            (version::parse_version(inst), version::parse_version(&rel.tag)),
            (Some(a), Some(b)) if a < b
        )
    }

    pub fn apply_meta(&mut self, idx: usize, result: Result<ReleaseInfo, String>) {
        self.repos[idx].fetch = FetchState::Done(result);
        if self.repos.iter().enumerate().all(|(i, r)| !self.subscribed[i] || !matches!(r.fetch, FetchState::Pending)) {
            let n = self.repos.len();
            let total_on = (0..n).filter(|&i| self.subscribed[i]).count();
            let updates = (0..n).filter(|&i| self.subscribed[i] && self.has_update(i)).count();
            let missing = (0..n).filter(|&i| self.subscribed[i] && !self.is_installed(i)).count();
            let failed = (0..n).filter(|&i| self.subscribed[i] && self.fetch_error(i).is_some()).count();
            self.status = if total_on > 0 && failed == total_on {
                "GitHub 连接失败（可能已达匿名限流），可在设置中配置 Token".to_string()
            } else if failed > 0 {
                format!("检查完成：{updates} 个可更新，{missing} 个未安装，{failed} 个获取失败")
            } else if updates + missing == 0 {
                "全部应用均为最新版本".to_string()
            } else {
                format!("检查完成：{updates} 个可更新，{missing} 个未安装")
            };
        }
    }

    pub fn apply_progress(&mut self, idx: usize, done: u64, total: u64) {
        let Some(job) = self.repos[idx].job.as_mut() else { return };
        job.progress = if total > 0 { done as f32 / total as f32 } else { 0.5 };
        job.done = done;
        job.total = total;
        if let Some((last_done, last_at)) = job.last {
            let secs = last_at.elapsed().as_secs_f32();
            if secs > 0.05 && done >= last_done {
                let inst = (done - last_done) as f32 / secs;
                job.speed = if job.speed > 0.0 { job.speed * 0.6 + inst * 0.4 } else { inst };
            }
        }
        job.last = Some((done, std::time::Instant::now()));
    }

    pub fn apply_installing(&mut self, idx: usize) {
        if let Some(job) = self.repos[idx].job.as_mut() {
            job.phase = JobPhase::Installing;
            job.progress = 1.0;
        }
    }
}

// ------------------------------------------------------------ settings & cache

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

impl ThemeMode {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "system" => Some(Self::System),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

pub struct Settings {
    pub theme: ThemeMode,
    pub auto_check: bool,
    pub self_auto_update: bool,
    pub include_pre: bool,
    pub install_dir: String,
    pub github_token: String,
    pub bundle_overrides: BTreeMap<String, String>,
    pub disabled: Vec<String>,
    pub custom: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            auto_check: true,
            self_auto_update: true,
            include_pre: false,
            install_dir: "/Applications".to_string(),
            github_token: String::new(),
            bundle_overrides: BTreeMap::new(),
            disabled: Vec::new(),
            custom: Vec::new(),
        }
    }
}

pub fn app_support_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let trimmed = home.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed).join("Library/Application Support/GitupLauncher"))
}

pub fn load_str_map(file: &str) -> BTreeMap<String, String> {
    app_support_dir()
        .and_then(|d| std::fs::read_to_string(d.join(file)).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_str_map(file: &str, value: &BTreeMap<String, String>) {
    if let Some(dir) = app_support_dir().filter(|d| std::fs::create_dir_all(d).is_ok()) {
        let _ = std::fs::write(dir.join(file), serde_json::to_string_pretty(value).unwrap_or_default());
    }
}

pub fn load_val_map(file: &str) -> BTreeMap<String, serde_json::Value> {
    app_support_dir()
        .and_then(|d| std::fs::read_to_string(d.join(file)).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_val_map(file: &str, value: &BTreeMap<String, serde_json::Value>) {
    if let Some(dir) = app_support_dir().filter(|d| std::fs::create_dir_all(d).is_ok()) {
        let _ = std::fs::write(dir.join(file), serde_json::to_string_pretty(value).unwrap_or_default());
    }
}

pub fn load_settings() -> Settings {
    let v: serde_json::Value = app_support_dir()
        .and_then(|d| std::fs::read_to_string(d.join("settings.json")).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    let mut s = Settings::default();
    if let Some(m) = v["theme"].as_str().and_then(ThemeMode::from_name) {
        s.theme = m;
    }
    if let Some(b) = v["auto_check"].as_bool() { s.auto_check = b; }
    if let Some(b) = v["self_auto_update"].as_bool() { s.self_auto_update = b; }
    if let Some(b) = v["include_pre"].as_bool() { s.include_pre = b; }
    if let Some(d) = v["install_dir"].as_str().filter(|d| !d.is_empty()) {
        s.install_dir = d.to_string();
    }
    if let Some(t) = v["github_token"].as_str() { s.github_token = t.to_string(); }
    if let Some(map) = v["bundle_overrides"].as_object() {
        for (k, val) in map {
            if let Some(b) = val.as_str().filter(|b| !b.is_empty()) {
                s.bundle_overrides.insert(k.clone(), b.to_string());
            }
        }
    }
    if let Some(arr) = v["disabled"].as_array() {
        s.disabled = arr.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    }
    if let Some(arr) = v["custom"].as_array() {
        s.custom = arr.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    }
    s
}

pub fn save_settings(settings: &Settings) {
    let Some(dir) = app_support_dir() else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let payload = serde_json::to_string_pretty(&serde_json::json!({
        "theme": settings.theme.name(),
        "auto_check": settings.auto_check,
        "self_auto_update": settings.self_auto_update,
        "include_pre": settings.include_pre,
        "install_dir": settings.install_dir,
        "github_token": settings.github_token,
        "bundle_overrides": settings.bundle_overrides,
        "disabled": settings.disabled,
        "custom": settings.custom,
    }))
    .unwrap_or_default();
    let tmp = dir.join(format!(".settings.json.tmp.{}", std::process::id()));
    let write_ok = {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        opts.open(&tmp).and_then(|mut f| f.write_all(payload.as_bytes())).is_ok()
    };
    if write_ok {
        let _ = std::fs::rename(&tmp, dir.join("settings.json"));
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}
