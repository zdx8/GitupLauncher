//! Gitup Launcher — macOS GitHub Releases app manager.

mod catalog;
mod github;
mod install;
mod jobs;
mod self_update;
mod state;
mod theme;
mod ui;
mod version;

use catalog::repos;
use eframe::egui;
use state::{FetchState, Msg, State};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Apps,
    Tasks,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Filter {
    All,
    Installed,
    Updatable,
    Available,
}

pub(crate) struct Picker {
    pub(crate) idx: usize,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
    pub(crate) list: Vec<github::ReleaseInfo>,
    pub(crate) chosen: usize,
}

pub(crate) struct Launcher {
    pub(crate) state: State,
    pub(crate) generation: u64,
    pub(crate) page: Page,
    pub(crate) filter: Filter,
    pub(crate) selected: Option<usize>,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) subscribe_open: bool,
    pub(crate) subscribe_focus: bool,
    pub(crate) search_focus: bool,
    pub(crate) search: String,
    pub(crate) composer: String,
    pub(crate) composer_error: Option<String>,
    pub(crate) tx: std::sync::mpsc::Sender<Msg>,
    pub(crate) rx: std::sync::mpsc::Receiver<Msg>,
    pub(crate) ctx: egui::Context,
    pub(crate) brand_icon: Option<egui::TextureHandle>,
    pub(crate) icons: Vec<Option<egui::TextureHandle>>,
    pub(crate) icon_uv: Vec<(f32, f32, f32, f32)>,
    pub(crate) settings: state::Settings,
    pub(crate) self_update: self_update::SelfUpdateState,
    pub(crate) descriptions: std::collections::BTreeMap<String, String>,
    pub(crate) releases: std::collections::BTreeMap<String, serde_json::Value>,
    pub(crate) etags: std::collections::BTreeMap<String, String>,
    pub(crate) picker: Option<Picker>,
    pub(crate) confirm_remove_repo: Option<usize>,
    pub(crate) confirm_uninstall: Option<usize>,
    pub(crate) last_dark: Option<bool>,
}

impl Launcher {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let settings = state::load_settings();
        cc.egui_ctx.set_theme(theme::theme_preference(settings.theme));

        catalog::init_builtin();
        for slug in &settings.custom {
            let _ = catalog::add_custom(slug);
        }

        let brand_icon = install::decode_png_rgba(include_bytes!("../assets/icon.png")).ok().map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx.load_texture("brand_icon", img, egui::TextureOptions::LINEAR)
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let mut state = State::new();
        state.rescan_installed(&settings.install_dir, &settings.bundle_overrides);
        let n = repos().len();
        let mut launcher = Self {
            state,
            generation: 0,
            page: Page::Apps,
            filter: Filter::All,
            selected: None,
            sidebar_collapsed: false,
            subscribe_open: false,
            subscribe_focus: false,
            search_focus: false,
            search: String::new(),
            composer: String::new(),
            composer_error: None,
            tx,
            rx,
            ctx: cc.egui_ctx.clone(),
            brand_icon,
            icons: vec![None; n],
            icon_uv: vec![(0.0, 0.0, 1.0, 1.0); n],
            settings,
            self_update: self_update::SelfUpdateState::Idle,
            descriptions: state::load_str_map("descriptions.json"),
            releases: state::load_val_map("releases.json"),
            etags: state::load_str_map("etags.json"),
            picker: None,
            confirm_remove_repo: None,
            confirm_uninstall: None,
            last_dark: None,
        };
        std::thread::spawn(install::cleanup_stale_temp);
        let custom = launcher.settings.custom.clone();
        launcher.settings.disabled.retain(|d| !custom.iter().any(|c| c == d));
        for (i, repo) in repos().iter().enumerate() {
            launcher.state.subscribed[i] = !launcher.settings.disabled.iter().any(|d| d == repo.id);
            if let Some(rel) = launcher.releases.get(repo.slug).and_then(github::from_json) {
                launcher.state.repos[i].fetch = FetchState::Done(Ok(rel));
            }
        }
        if launcher.settings.auto_check {
            launcher.spawn_meta_fetch_all();
            launcher.check_self_update();
        } else {
            launcher.state.status = "未自动检查更新，点击「刷新」立即检查".to_string();
        }
        launcher.spawn_icon_load();
        launcher
    }
}

impl eframe::App for Launcher {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dark = ctx.theme() == egui::Theme::Dark;
        if self.last_dark != Some(dark) {
            self.last_dark = Some(dark);
            theme::apply_theme(&ctx, dark);
        }
        self.handle_messages();
        self.render_ui(ui);
    }
}

pub(crate) fn open_https_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with("https://")
        && !trimmed.chars().any(|c| c.is_control())
        && std::process::Command::new("open").arg(trimmed).spawn().is_ok()
}

fn main() -> eframe::Result<()> {
    let mut args = std::env::args().skip(1);
    if let Some(arg) = args.next() {
        if arg == "--fetch-test" {
            if let Some(slug) = args.next() {
                match github::fetch_latest_release(&slug, false, None, None) {
                    Ok(github::ReleaseFetch::Fresh { info: rel, .. }) => {
                        println!("tag: {}", rel.tag);
                        if let Some(asset) = rel.asset {
                            let dest = std::env::temp_dir().join("gitup-fetch-test.bin");
                            let cancel = AtomicBool::new(false);
                            let res = github::download_file(&[asset.url, asset.browser_url], &dest, None, &cancel, |_, _| {});
                            let bytes = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
                            let _ = std::fs::remove_file(&dest);
                            println!("download: {:?} ({bytes} bytes)", res);
                        }
                    }
                    Ok(github::ReleaseFetch::NotModified) => println!("304 not modified"),
                    Err(e) => println!("failed: {e}"),
                }
                return Ok(());
            }
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Gitup Launcher")
        .with_inner_size(egui::vec2(1260.0, 780.0))
        .with_min_inner_size(egui::vec2(960.0, 620.0));
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    eframe::run_native(
        "Gitup Launcher",
        eframe::NativeOptions { viewport, ..Default::default() },
        Box::new(|cc| Ok(Box::new(Launcher::new(cc)))),
    )
}
