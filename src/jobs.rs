//! Background workers: GitHub fetches, downloads, installs, uninstalls and self-update.

use crate::catalog::{self, repos};
use crate::github;
use crate::install;
use crate::self_update;
use crate::state::{self, JobPhase, Msg, State};
use crate::version;
use crate::{Launcher, Picker};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

impl Launcher {
    pub(crate) fn token(&self) -> Option<String> {
        let t = self.settings.github_token.trim();
        (!t.is_empty()).then(|| t.to_string())
    }

    pub(crate) fn bundle_name(&self, idx: usize) -> String {
        let repo = repos()[idx];
        state::effective_bundle(repo.slug, repo.bundle, &self.settings.bundle_overrides).to_string()
    }

    pub(crate) fn toggle_subscription(&mut self, idx: usize) {
        let id = repos()[idx].id;
        let on = !self.settings.disabled.iter().any(|d| d == id);
        if on {
            self.settings.disabled.push(id.to_string());
            self.state.subscribed[idx] = false;
            self.state.status = format!("已取消订阅 {}", repos()[idx].name);
        } else {
            self.settings.disabled.retain(|d| d != id);
            self.state.subscribed[idx] = true;
            self.state.status = format!("已订阅 {}", repos()[idx].name);
        }
        state::save_settings(&self.settings);
    }

    pub(crate) fn discover_bundle_overrides(&mut self) -> bool {
        let mut dirty = false;
        let install_dir = self.settings.install_dir.clone();
        for repo in repos() {
            let bundle = state::effective_bundle(repo.slug, repo.bundle, &self.settings.bundle_overrides);
            if let Some(stem) = install::discover_bundle_stem(bundle, &install_dir, repo.slug) {
                if self.settings.bundle_overrides.get(repo.slug) != Some(&stem) {
                    self.settings.bundle_overrides.insert(repo.slug.to_string(), stem);
                    dirty = true;
                }
            }
        }
        if dirty {
            state::save_settings(&self.settings);
        }
        dirty
    }

    pub(crate) fn spawn_icon_load(&mut self) {
        let _ = self.discover_bundle_overrides();
        self.state.rescan_installed(&self.settings.install_dir, &self.settings.bundle_overrides);
        let bundles: Vec<(usize, String, String)> = repos()
            .iter()
            .enumerate()
            .filter(|(i, _)| self.state.is_installed(*i))
            .map(|(i, r)| (i, state::effective_bundle(r.slug, r.bundle, &self.settings.bundle_overrides).to_string(), r.slug.to_string()))
            .collect();
        self.spawn_icon_batch(bundles);
    }

    pub(crate) fn spawn_icon_load_one(&mut self, idx: usize) {
        let list = repos();
        let Some(r) = list.get(idx) else { return };
        let bundle = state::effective_bundle(r.slug, r.bundle, &self.settings.bundle_overrides).to_string();
        self.spawn_icon_batch(vec![(idx, bundle, r.slug.to_string())]);
    }

    fn spawn_icon_batch(&self, bundles: Vec<(usize, String, String)>) {
        if bundles.is_empty() { return; }
        let (tx, ctx, gen, dir) = (self.tx.clone(), self.ctx.clone(), self.generation, self.settings.install_dir.clone());
        std::thread::spawn(move || {
            for (idx, bundle, slug) in bundles {
                let Some(bytes) = install::bundle_icon_png_for(&bundle, &dir, Some(&slug)) else { continue };
                if let Ok((width, height, mut rgba)) = install::decode_png_rgba(&bytes) {
                    install::clear_white_plate(width, height, &mut rgba);
                    let uv = install::artwork_uv(width, height, &rgba);
                    let _ = tx.send(Msg::Icon { gen, idx, width, height, uv, rgba });
                    ctx.request_repaint();
                }
            }
        });
    }

    pub(crate) fn spawn_meta_fetch_all(&mut self) {
        self.state.set_all_fetching();
        self.state.status = "正在检查更新…".to_string();
        let (include_pre, token, gen) = (self.settings.include_pre, self.token(), self.generation);
        for idx in 0..repos().len() {
            if !self.state.subscribed[idx] {
                continue;
            }
            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
            let slug = repos()[idx].slug.to_string();
            let cached_desc = self.descriptions.contains_key(&slug);
            let etag = self.releases.contains_key(&slug).then(|| self.etags.get(&slug).cloned()).flatten();
            let tok = token.clone();
            std::thread::spawn(move || {
                let result = github::fetch_latest_release(&slug, include_pre, etag.as_deref(), tok.as_deref());
                let _ = tx.send(Msg::Meta { gen, idx, result });
                if !cached_desc {
                    if let Some(text) = github::fetch_repo_description(&slug, tok.as_deref()) {
                        let _ = tx.send(Msg::Description { slug, text });
                    }
                }
                ctx.request_repaint();
            });
        }
    }

    pub(crate) fn rebuild_repos(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.picker = None;
        self.confirm_remove_repo = None;
        self.confirm_uninstall = None;
        for repo in &self.state.repos {
            if let Some(job) = &repo.job {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
        let mut fresh = State::new();
        fresh.layout = self.state.layout;
        fresh.sort = self.state.sort;
        for (i, repo) in repos().iter().enumerate() {
            fresh.subscribed[i] = !self.settings.disabled.iter().any(|d| d == repo.id);
        }
        fresh.rescan_installed(&self.settings.install_dir, &self.settings.bundle_overrides);
        self.state = fresh;
        self.icons = vec![None; repos().len()];
        self.icon_uv = vec![(0.0, 0.0, 1.0, 1.0); repos().len()];
        if self.selected.is_some_and(|i| i >= repos().len()) {
            self.selected = None;
        }
        self.spawn_meta_fetch_all();
        self.spawn_icon_load();
    }

    pub(crate) fn uninstall(&mut self, idx: usize) {
        if let Some(job) = self.state.repos.get(idx).and_then(|r| r.job.as_ref()) {
            job.cancel.store(true, Ordering::SeqCst);
        }
        let name = repos()[idx].name;
        let slug = repos()[idx].slug.to_string();
        let bundle = self.bundle_name(idx);
        let dir = self.settings.install_dir.clone();
        let (tx, ctx, gen) = (self.tx.clone(), self.ctx.clone(), self.generation);
        self.state.status = format!("正在卸载 {name}…");
        std::thread::spawn(move || {
            let result = install::uninstall_app_for(&bundle, &dir, Some(&slug));
            let _ = tx.send(Msg::Uninstalled { gen, idx, result });
            ctx.request_repaint();
        });
    }

    pub(crate) fn delete_subscription(&mut self, idx: usize) {
        let name = repos()[idx].name;
        let removed = if catalog::is_builtin(repos()[idx].slug) {
            self.toggle_subscription(idx);
            true
        } else {
            self.remove_repository(idx)
        };
        if removed {
            self.state.status = format!("已删除订阅 {name}（已安装的 {name}.app 保留）");
        }
    }

    pub(crate) fn remove_repository(&mut self, idx: usize) -> bool {
        let list = repos();
        if idx >= list.len() || catalog::is_builtin(list[idx].slug) {
            return false;
        }
        if self.state.busy(idx) {
            self.state.status = "该仓库正在下载，请稍后再移除".to_string();
            return false;
        }
        let slug = list[idx].slug.to_string();
        let id = list[idx].id.to_string();
        catalog::remove_custom(&slug);
        self.selected = None;
        self.settings.custom.retain(|s| s != &slug);
        self.settings.disabled.retain(|d| d != &id);
        self.settings.bundle_overrides.remove(&slug);
        state::save_settings(&self.settings);
        self.rebuild_repos();
        self.state.status = format!("已移除订阅 {slug}");
        true
    }

    pub(crate) fn update_all(&mut self) {
        let targets: Vec<usize> = (0..repos().len())
            .filter(|&i| self.state.subscribed[i] && self.state.has_update(i) && !self.state.busy(i))
            .collect();
        if targets.is_empty() {
            self.state.status = "所有已安装应用均为最新版本".to_string();
            return;
        }
        let count = targets.len();
        for idx in targets {
            self.start_job(idx);
        }
        if count > 1 {
            self.state.status = format!("正在下载 {count} 个应用的更新…");
        }
    }

    pub(crate) fn handle_messages(&mut self) {
        let (mut done_idxs, mut rel_dirty, mut etag_dirty, mut desc_dirty, mut set_dirty) =
            (Vec::new(), false, false, false, false);
        let cur_gen = self.generation;
        while let Ok(msg) = self.rx.try_recv() {
            let ok = |gen: u64, idx: usize, len: usize| gen == cur_gen && idx < len;
            match msg {
                Msg::Meta { gen, idx, result } if ok(gen, idx, self.state.repos.len()) => {
                    let slug = repos()[idx].slug.to_string();
                    match result {
                        Ok(github::ReleaseFetch::Fresh { info, etag }) => {
                            self.releases.insert(slug.clone(), github::to_json(&info));
                            rel_dirty = true;
                            if let Some(tag) = etag {
                                self.etags.insert(slug, tag);
                                etag_dirty = true;
                            }
                            self.state.apply_meta(idx, Ok(info));
                        }
                        Ok(github::ReleaseFetch::NotModified) => {
                            if let Some(rel) = self.releases.get(&slug).and_then(github::from_json) {
                                self.state.apply_meta(idx, Ok(rel));
                            } else {
                                self.etags.remove(&slug);
                                etag_dirty = true;
                            }
                        }
                        Err(e) => match self.releases.get(&slug).and_then(github::from_json) {
                            Some(rel) => {
                                self.state.apply_meta(idx, Ok(rel));
                                self.state.status = format!("{}：{}，已显示缓存", repos()[idx].name, e.chars().take(48).collect::<String>());
                            }
                            None => self.state.apply_meta(idx, Err(e)),
                        },
                    }
                }
                Msg::Progress { gen, idx, done, total } if ok(gen, idx, self.state.repos.len()) => {
                    self.state.apply_progress(idx, done, total);
                }
                Msg::Installing { gen, idx } if ok(gen, idx, self.state.repos.len()) => {
                    self.state.apply_installing(idx);
                }
                Msg::Done { gen, idx, bundle, result } if ok(gen, idx, self.state.repos.len()) => {
                    let name = repos()[idx].name;
                    match result {
                        Ok(ver) => {
                            if let Some(actual) = bundle.filter(|a| a != repos()[idx].bundle) {
                                self.settings.bundle_overrides.insert(repos()[idx].slug.to_string(), actual);
                                set_dirty = true;
                            }
                            let was_inst = self.state.repos[idx].installed.is_some();
                            if !ver.is_empty() {
                                self.state.repos[idx].installed = Some(ver);
                            }
                            self.state.repos[idx].job = None;
                            let shown = self.state.repos[idx].installed.clone().unwrap_or_default();
                            self.state.status = format!("{} {name} {shown}", if was_inst { "已更新" } else { "已安装" });
                            done_idxs.push(idx);
                        }
                        Err(e) => {
                            self.state.repos[idx].job = None;
                            self.state.status = if e == "cancelled" { format!("已取消下载 {name}") } else { format!("安装失败: {e}") };
                        }
                    }
                }
                Msg::Uninstalled { gen, idx, result } if ok(gen, idx, self.state.repos.len()) => {
                    let name = repos()[idx].name;
                    match result {
                        Ok(()) => {
                            self.state.rescan_installed(&self.settings.install_dir, &self.settings.bundle_overrides);
                            self.state.status = format!("已卸载 {name}（订阅保留）");
                        }
                        Err(e) => self.state.status = format!("卸载 {name} 失败: {e}"),
                    }
                }
                Msg::Icon { gen, idx, width, height, uv, rgba } if ok(gen, idx, self.icons.len()) => {
                    let img = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
                    self.icons[idx] = Some(self.ctx.load_texture(format!("icon-{}", repos()[idx].id), img, egui::TextureOptions::LINEAR));
                    self.icon_uv[idx] = uv;
                }
                Msg::Versions { gen, idx, result } if gen == cur_gen => {
                    if let Some(p) = self.picker.as_mut().filter(|p| p.idx == idx) {
                        p.loading = false;
                        match result {
                            Ok(list) => { p.list = list; p.chosen = 0; }
                            Err(e) => p.error = Some(e),
                        }
                    }
                }
                Msg::Description { slug, text } => {
                    self.descriptions.insert(slug, text);
                    desc_dirty = true;
                }
                Msg::SelfUpdateChecked(res) => match res {
                    Ok(github::ReleaseFetch::Fresh { info, .. }) => {
                        let cur = version::parse_version(self_update::current_version());
                        let latest = version::parse_version(&info.tag);
                        if matches!((cur, latest), (Some(a), Some(b)) if a < b) && info.asset.is_some() {
                            let tag = version::clean_tag(&info.tag).to_uppercase();
                            self.self_update = self_update::SelfUpdateState::Available(info);
                            if self.settings.self_auto_update && self_update::current_app_bundle().is_some() {
                                self.start_self_update_download();
                            } else {
                                self.state.status = format!("发现 Gitup Launcher 新版本 V{tag}");
                            }
                        } else {
                            self.self_update = self_update::SelfUpdateState::UpToDate;
                        }
                    }
                    Ok(github::ReleaseFetch::NotModified) => self.self_update = self_update::SelfUpdateState::UpToDate,
                    Err(e) => self.self_update = self_update::SelfUpdateState::Error(e),
                },
                Msg::SelfUpdateProgress { done, total } => {
                    if let self_update::SelfUpdateState::Downloading { done: d, total: t, .. } = &mut self.self_update {
                        *d = done;
                        *t = total;
                    }
                }
                Msg::SelfUpdateStaging => {
                    if matches!(self.self_update, self_update::SelfUpdateState::Downloading { .. }) {
                        self.self_update = self_update::SelfUpdateState::Staging;
                    }
                }
                Msg::SelfUpdateReady { version, staged_app, staging_dir } => {
                    self.state.status = format!("Gitup Launcher V{} 已就绪，点击即可重启更新", version.to_uppercase());
                    self.self_update = self_update::SelfUpdateState::Ready { version, staged_app, staging_dir };
                }
                Msg::SelfUpdateError(e) => {
                    self.state.status = if e == "cancelled" { "已取消启动器更新".to_string() } else { format!("启动器更新失败: {e}") };
                    self.self_update = if e == "cancelled" { self_update::SelfUpdateState::Idle } else { self_update::SelfUpdateState::Error(e) };
                }
                Msg::PickedInstallDir(dir) => {
                    if !dir.is_empty() {
                        self.settings.install_dir = dir;
                        set_dirty = true;
                        self.state.rescan_installed(&self.settings.install_dir, &self.settings.bundle_overrides);
                        self.spawn_icon_load();
                    }
                }
                _ => {}
            }
        }
        if rel_dirty { state::save_val_map("releases.json", &self.releases); }
        if etag_dirty { state::save_str_map("etags.json", &self.etags); }
        if desc_dirty { state::save_str_map("descriptions.json", &self.descriptions); }
        if set_dirty { state::save_settings(&self.settings); }
        if !done_idxs.is_empty() {
            self.state.rescan_installed(&self.settings.install_dir, &self.settings.bundle_overrides);
            for idx in done_idxs {
                self.spawn_icon_load_one(idx);
            }
        }
    }

    pub(crate) fn pick_install_dir(&self) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let out = std::process::Command::new("osascript")
                .args(["-e", "POSIX path of (choose folder with prompt \"选择默认安装目录\")"])
                .output();
            if let Ok(output) = out {
                if output.status.success() {
                    let raw = String::from_utf8_lossy(&output.stdout).trim().trim_end_matches('/').to_string();
                    if !raw.is_empty() {
                        let _ = tx.send(Msg::PickedInstallDir(raw));
                        ctx.request_repaint();
                    }
                }
            }
        });
    }

    pub(crate) fn check_self_update(&mut self) {
        if self.self_update.is_busy() { return; }
        self.self_update = self_update::SelfUpdateState::Checking;
        let (slug, pre, tok, tx, ctx) = (self_update::self_repo_slug(), self.settings.include_pre, self.token(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::SelfUpdateChecked(github::fetch_latest_release(&slug, pre, None, tok.as_deref())));
            ctx.request_repaint();
        });
    }

    pub(crate) fn start_self_update_download(&mut self) {
        let self_update::SelfUpdateState::Available(rel) = &self.self_update else { return };
        let Some(asset) = rel.asset.clone() else {
            self.self_update = self_update::SelfUpdateState::Error("该版本未提供 macOS 安装包".to_string());
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let version = version::clean_tag(&rel.tag);
        self.self_update = self_update::SelfUpdateState::Downloading { done: 0, total: asset.size, cancel: cancel.clone() };
        let (tok, tx, ctx) = (self.token(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let dir = std::env::temp_dir().join("gitup-launcher/self-update");
            let _ = std::fs::create_dir_all(&dir);
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            let file = dir.join(format!("self-{stamp}-{}", install::sanitize_filename(&asset.name)));
            let mut urls = vec![asset.url.clone()];
            if asset.browser_url != asset.url { urls.push(asset.browser_url.clone()); }
            let outcome = github::download_file(&urls, &file, tok.as_deref(), &cancel, |done, total| {
                let _ = tx.send(Msg::SelfUpdateProgress { done, total });
                ctx.request_repaint();
            })
            .and_then(|_| {
                let _ = tx.send(Msg::SelfUpdateStaging);
                ctx.request_repaint();
                self_update::stage_update(&file, asset.kind)
            });
            let _ = std::fs::remove_file(&file);
            let msg = match outcome {
                Ok((staged_app, staging_dir)) => Msg::SelfUpdateReady { version, staged_app, staging_dir },
                Err(e) => Msg::SelfUpdateError(e),
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub(crate) fn apply_self_update_and_relaunch(&mut self) {
        let self_update::SelfUpdateState::Ready { staged_app, staging_dir, .. } = &self.self_update else { return };
        match self_update::apply_and_relaunch(staged_app, staging_dir, &self.settings.install_dir) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                self.state.status = format!("重启更新失败: {e}");
                self.self_update = self_update::SelfUpdateState::Error(e);
            }
        }
    }

    pub(crate) fn start_job(&mut self, idx: usize) {
        if self.state.busy(idx) { return; }
        let Some(rel) = self.state.release(idx) else {
            self.state.status = if self.state.is_fetching(idx) {
                "正在获取版本信息，请稍候…".to_string()
            } else {
                format!("未能获取 {} 的版本信息：{}", repos()[idx].name, self.state.fetch_error(idx).unwrap_or("无可用安装包"))
            };
            return;
        };
        let Some(asset) = rel.asset.clone() else {
            self.state.status = format!("{} 的最新发布里没有 macOS 安装包", repos()[idx].name);
            return;
        };
        self.start_download(idx, asset);
    }

    pub(crate) fn start_download(&mut self, idx: usize, asset: github::MacAsset) {
        if self.state.busy(idx) { return; }
        let cancel = Arc::new(AtomicBool::new(false));
        self.state.repos[idx].job = Some(state::Job {
            progress: 0.0, speed: 0.0, last: None, done: 0, total: 0,
            phase: JobPhase::Downloading, cancel: cancel.clone(),
        });
        self.state.status = format!("正在下载 {}…", repos()[idx].name);
        let (tx, ctx, gen) = (self.tx.clone(), self.ctx.clone(), self.generation);
        let bundle = self.bundle_name(idx);
        let dir = self.settings.install_dir.clone();
        let preserve = !catalog::is_builtin(repos()[idx].slug);
        let tok = self.token();
        std::thread::spawn(move || {
            let tmp_dir = std::env::temp_dir().join("gitup-launcher/download");
            let _ = std::fs::create_dir_all(&tmp_dir);
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            let file = tmp_dir.join(format!("{idx}-{stamp}-{}", install::sanitize_filename(&asset.name)));
            let _ = std::fs::remove_file(&file);
            let mut urls = vec![asset.url.clone()];
            if asset.browser_url != asset.url { urls.push(asset.browser_url.clone()); }
            let installed = github::download_file(&urls, &file, tok.as_deref(), &cancel, |done, total| {
                let _ = tx.send(Msg::Progress { gen, idx, done, total });
                ctx.request_repaint();
            })
            .and_then(|_| {
                let _ = tx.send(Msg::Installing { gen, idx });
                ctx.request_repaint();
                install::install_asset(&file, asset.kind, &bundle, &dir, preserve)
            });
            let _ = std::fs::remove_file(&file);
            let (actual, result) = match installed {
                Ok(b) => (Some(b.clone()), Ok(install::installed_version(&b, &dir).unwrap_or_default())),
                Err(e) => (None, Err(e)),
            };
            let _ = tx.send(Msg::Done { gen, idx, bundle: actual, result });
            ctx.request_repaint();
        });
    }

    pub(crate) fn open_app(&mut self, idx: usize) {
        let bundle = self.bundle_name(idx);
        match install::open_app_for(&bundle, &self.settings.install_dir, Some(repos()[idx].slug)) {
            Ok(()) => self.state.status = format!("已打开 {}", repos()[idx].name),
            Err(e) => self.state.status = format!("打开失败: {e}"),
        }
    }

    pub(crate) fn reveal_in_finder(&mut self, idx: usize) {
        let bundle = self.bundle_name(idx);
        match install::reveal_in_finder_for(&bundle, &self.settings.install_dir, Some(repos()[idx].slug)) {
            Ok(()) => self.state.status = format!("已在 Finder 中显示 {}", repos()[idx].name),
            Err(e) => self.state.status = format!("显示失败: {e}"),
        }
    }

    pub(crate) fn open_repo_page(&mut self, idx: usize) {
        let url = format!("https://github.com/{}", repos()[idx].slug);
        let _ = crate::open_https_url(&url);
        self.state.status = format!("已在浏览器打开 {}", repos()[idx].slug);
    }

    pub(crate) fn act(&mut self, idx: usize) {
        if self.state.busy(idx) {
            if let Some(cancel) = self.state.repos[idx].job.as_ref().filter(|j| j.phase == JobPhase::Downloading).map(|j| j.cancel.clone()) {
                cancel.store(true, Ordering::SeqCst);
                self.state.status = format!("正在取消下载 {}…", repos()[idx].name);
            }
        } else if self.state.has_update(idx) || !self.state.is_installed(idx) {
            self.start_job(idx);
        } else {
            self.open_app(idx);
        }
    }

    pub(crate) fn load_versions(&mut self, idx: usize) {
        if self.picker.as_ref().is_some_and(|p| p.idx == idx && p.loading) {
            return;
        }
        self.picker = Some(Picker { idx, loading: true, error: None, list: Vec::new(), chosen: 0 });
        let (slug, pre, tok, tx, ctx, gen) = (
            repos()[idx].slug.to_string(),
            self.settings.include_pre,
            self.token(),
            self.tx.clone(),
            self.ctx.clone(),
            self.generation,
        );
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Versions { gen, idx, result: github::fetch_release_list(&slug, pre, tok.as_deref()) });
            ctx.request_repaint();
        });
    }

    pub(crate) fn import_repositories(&mut self, text: &str) -> bool {
        let (mut added, mut restored, mut known, mut bad) = (0usize, 0usize, 0usize, 0usize);
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some(idx) = catalog::lookup(line) {
                let id = repos()[idx].id.to_string();
                if self.settings.disabled.iter().any(|d| d == &id) {
                    self.settings.disabled.retain(|d| d != &id);
                    self.state.subscribed[idx] = true;
                    restored += 1;
                } else {
                    known += 1;
                }
                continue;
            }
            match catalog::add_custom(line) {
                Ok(idx) => {
                    let (id, slug) = (repos()[idx].id.to_string(), repos()[idx].slug.to_string());
                    if !self.settings.custom.iter().any(|s| s == &slug) {
                        self.settings.custom.push(slug);
                    }
                    self.settings.disabled.retain(|d| d != &id);
                    added += 1;
                }
                Err(e) if e.contains("已经在订阅") => known += 1,
                Err(_) => bad += 1,
            }
        }
        state::save_settings(&self.settings);
        if added + restored > 0 {
            self.rebuild_repos();
            self.selected = (!repos().is_empty()).then(|| repos().len() - 1);
        }
        self.state.status = if added + restored + known + bad == 0 {
            "没有可添加的地址".to_string()
        } else {
            format!("订阅导入：新增 {added}，恢复 {restored}，已有 {known}，无效 {bad}")
        };
        added + restored > 0
    }
}
