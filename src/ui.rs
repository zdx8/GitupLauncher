//! macOS Airy Store UI (v2.2) — SF-style vector icons, soft card shadows & responsive hover
//! animations, capsule search bar, custom macOS sheet modals, inset list dividers,
//! and polished empty states.

use crate::catalog::{self, repos};
use crate::github;
use crate::self_update::{self, SelfUpdateState};
use crate::state::{self, JobPhase, Layout as View, SortBy, ThemeMode};
use crate::theme::{self, tint, Palette};
use crate::version;
use crate::{open_https_url, Filter, Launcher, Page};
use eframe::egui::{self, Align, Color32, ComboBox, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2};

#[derive(Clone, Copy)]
enum Icon {
    Grid,
    List,
    CheckCircle,
    ArrowUpCircle,
    Download,
    Tasks,
    Settings,
    Sidebar,
    Search,
    Refresh,
    Close,
    Plus,
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}


fn draw_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = Stroke::new((s * 0.11).clamp(1.4, 2.2), color);
    let r = s * 0.38;
    match icon {
        Icon::Grid => {
            let gap = s * 0.08;
            let cell = (s * 0.72 - gap) * 0.5;
            let x0 = c.x - cell - gap * 0.5;
            let y0 = c.y - cell - gap * 0.5;
            for gx in 0..2 {
                for gy in 0..2 {
                    let bx = x0 + gx as f32 * (cell + gap);
                    let by = y0 + gy as f32 * (cell + gap);
                    let br = Rect::from_min_size(Pos2::new(bx, by), Vec2::splat(cell));
                    painter.rect_stroke(br, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
                }
            }
        }
        Icon::List => {
            let left_dot = c.x - r * 0.78;
            let line_x0 = c.x - r * 0.34;
            let line_x1 = c.x + r * 0.88;
            for dy in [-r * 0.62, 0.0, r * 0.62] {
                let y = c.y + dy;
                painter.circle_filled(Pos2::new(left_dot, y), (stroke.width * 0.72).max(1.2), color);
                painter.line_segment([Pos2::new(line_x0, y), Pos2::new(line_x1, y)], stroke);
            }
        }
        Icon::CheckCircle => {
            painter.circle_stroke(c, r, stroke);
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(c.x - r * 0.42, c.y + r * 0.04),
                    Pos2::new(c.x - r * 0.10, c.y + r * 0.36),
                    Pos2::new(c.x + r * 0.46, c.y - r * 0.28),
                ],
                stroke,
            ));
        }
        Icon::ArrowUpCircle => {
            painter.circle_stroke(c, r, stroke);
            painter.line_segment([Pos2::new(c.x, c.y + r * 0.44), Pos2::new(c.x, c.y - r * 0.40)], stroke);
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(c.x - r * 0.36, c.y - r * 0.06),
                    Pos2::new(c.x, c.y - r * 0.42),
                    Pos2::new(c.x + r * 0.36, c.y - r * 0.06),
                ],
                stroke,
            ));
        }
        Icon::Download => {
            painter.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r * 0.35)], stroke);
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(c.x - r * 0.45, c.y - r * 0.08),
                    Pos2::new(c.x, c.y + r * 0.38),
                    Pos2::new(c.x + r * 0.45, c.y - r * 0.08),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(c.x - r * 0.85, c.y + r * 0.45),
                    Pos2::new(c.x - r * 0.85, c.y + r * 0.85),
                    Pos2::new(c.x + r * 0.85, c.y + r * 0.85),
                    Pos2::new(c.x + r * 0.85, c.y + r * 0.45),
                ],
                stroke,
            ));
        }
        Icon::Tasks => {
            for i in 0..8 {
                let ang = i as f32 * std::f32::consts::FRAC_PI_4;
                let (sin, cos) = ang.sin_cos();
                painter.line_segment(
                    [
                        Pos2::new(c.x + cos * r * 0.52, c.y + sin * r * 0.52),
                        Pos2::new(c.x + cos * r * 0.96, c.y + sin * r * 0.96),
                    ],
                    stroke,
                );
            }
        }
        Icon::Settings => {
            painter.circle_stroke(c, r * 0.42, stroke);
            painter.circle_stroke(c, r * 0.82, Stroke::new(stroke.width * 0.85, tint(color, 185)));
            for i in 0..6 {
                let ang = i as f32 * std::f32::consts::FRAC_PI_3;
                let (sin, cos) = ang.sin_cos();
                painter.line_segment(
                    [
                        Pos2::new(c.x + cos * r * 0.72, c.y + sin * r * 0.72),
                        Pos2::new(c.x + cos * r * 1.06, c.y + sin * r * 1.06),
                    ],
                    stroke,
                );
            }
        }
        Icon::Sidebar => {
            let box_r = Rect::from_center_size(c, Vec2::new(s * 0.78, s * 0.64));
            painter.rect_stroke(box_r, CornerRadius::same(3), stroke, egui::StrokeKind::Inside);
            let split_x = box_r.left() + box_r.width() * 0.34;
            painter.line_segment([Pos2::new(split_x, box_r.top() + 1.0), Pos2::new(split_x, box_r.bottom() - 1.0)], stroke);
        }
        Icon::Search => {
            let lens_c = Pos2::new(c.x - r * 0.18, c.y - r * 0.18);
            painter.circle_stroke(lens_c, r * 0.68, stroke);
            painter.line_segment(
                [Pos2::new(lens_c.x + r * 0.48, lens_c.y + r * 0.48), Pos2::new(c.x + r * 0.92, c.y + r * 0.92)],
                stroke,
            );
        }
        Icon::Refresh => {
            let mut pts = Vec::with_capacity(14);
            for i in 0..=12 {
                let ang = -0.55 + (i as f32 / 12.0) * 5.0;
                pts.push(Pos2::new(c.x + ang.cos() * r * 0.84, c.y + ang.sin() * r * 0.84));
            }
            painter.add(egui::Shape::line(pts, stroke));
            let tip = Pos2::new(c.x + (-0.55f32).cos() * r * 0.84, c.y + (-0.55f32).sin() * r * 0.84);
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(tip.x - r * 0.46, tip.y - r * 0.04),
                    tip,
                    Pos2::new(tip.x - r * 0.06, tip.y - r * 0.48),
                ],
                stroke,
            ));
        }
        Icon::Close => {
            let d = r * 0.72;
            painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
            painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
        }
        Icon::Plus => {
            let d = r * 0.82;
            painter.line_segment([Pos2::new(c.x - d, c.y), Pos2::new(c.x + d, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - d), Pos2::new(c.x, c.y + d)], stroke);
        }
    }
}

impl Launcher {
    pub(crate) fn render_ui(&mut self, ui: &mut Ui) {
        let dark = ui.ctx().theme() == egui::Theme::Dark;
        let p = theme::palette(dark);

        // Global macOS keyboard shortcuts
        if ui.input(|i| i.modifiers.command && i.modifiers.alt && i.key_pressed(egui::Key::S)) {
            self.sidebar_collapsed = !self.sidebar_collapsed;
        } else if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Comma)) {
            self.page = if self.page == Page::Settings { Page::Apps } else { Page::Settings };
            self.confirm_remove_repo = None;
            self.confirm_uninstall = None;
        } else if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::N)) {
            self.subscribe_open = true;
            self.subscribe_focus = true;
            self.composer_error = None;
        } else if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::R)) {
            self.spawn_meta_fetch_all();
        } else if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K)) {
            if self.page != Page::Apps {
                self.page = Page::Apps;
            }
            self.search_focus = true;
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.subscribe_open {
                self.subscribe_open = false;
                self.composer_error = None;
            } else if self.confirm_uninstall.is_some() {
                self.confirm_uninstall = None;
            } else if self.selected.is_some() {
                self.selected = None;
            } else if self.page == Page::Settings {
                self.page = Page::Apps;
                self.confirm_remove_repo = None;
            } else if !self.search.is_empty() {
                self.search.clear();
            }
        }

        // Collapsible Left Sidebar (224px)
        if !self.sidebar_collapsed {
            egui::Panel::left("sidebar")
                .exact_size(224.0)
                .resizable(false)
                .frame(Frame::new().fill(p.sidebar).inner_margin(Margin::symmetric(12, 14)).stroke(Stroke::new(1.0, p.border)))
                .show(ui, |ui| self.draw_sidebar(ui, &p));
        }

        // Center Stage
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.canvas).inner_margin(Margin::same(0)))
            .show(ui, |ui| self.draw_center(ui, &p, dark));

        // App Detail Sheet Modal
        if self.page == Page::Apps && !self.subscribe_open {
            if let Some(idx) = self.selected.filter(|&i| i < repos().len()) {
                self.draw_detail_modal(ui.ctx(), idx, &p, dark);
            }
        }

        // Add Subscription Sheet Modal (⌘N)
        if self.subscribe_open {
            self.draw_subscribe_modal(ui.ctx(), &p, dark);
        }
    }

    fn icon_button(ui: &mut Ui, p: &Palette, _id_salt: &str, icon: Icon, tooltip: &str) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(7), p.chip);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let col = if resp.hovered() { p.text } else { p.muted };
        draw_icon(ui.painter(), rect.shrink(6.0), icon, col);
        resp.on_hover_text(tooltip).clicked()
    }

    fn icon_segment_button(ui: &mut Ui, p: &Palette, active: bool, icon: Icon, tooltip: &str) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 24.0), Sense::click());
        if active {
            ui.painter().rect_filled(rect, CornerRadius::same(6), p.surface);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let col = if active || resp.hovered() { p.text } else { p.muted };
        draw_icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(14.0)), icon, col);
        resp.on_hover_text(tooltip).clicked()
    }

    fn overflow_menu_button(ui: &mut Ui, p: &Palette, add_contents: impl FnOnce(&mut Ui)) -> bool {
        ui.scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            w.inactive.bg_fill = Color32::TRANSPARENT;
            w.inactive.bg_stroke = Stroke::NONE;
            w.hovered.weak_bg_fill = p.chip;
            w.hovered.bg_fill = p.chip;
            w.hovered.bg_stroke = Stroke::NONE;
            w.open.weak_bg_fill = p.chip;
            w.open.bg_fill = p.chip;
            w.open.bg_stroke = Stroke::NONE;
            let m = ui.menu_button(RichText::new("···").size(13.0).strong().color(p.muted), add_contents);
            m.response.hovered() || m.response.clicked() || m.inner.is_some()
        })
        .inner
    }

    fn draw_progress_bar(ui: &mut Ui, p: &Palette, progress: f32, width: f32, height: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let radius = CornerRadius::same(255);
        ui.painter().rect_filled(rect, radius, p.chip);
        let clamped = progress.clamp(0.0, 1.0);
        if clamped > 0.0 {
            let fill_w = (rect.width() * clamped).max(height).min(rect.width());
            let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, height));
            ui.painter().rect_filled(fill_rect, radius, p.accent);
        }
    }

    fn draw_release_notes(ui: &mut Ui, p: &Palette, body: &str) {
        enum NoteRow { Heading(String), Bullet(String) }
        let mut rows: Vec<NoteRow> = Vec::new();
        for raw in body.lines() {
            let t = raw.trim();
            if t.is_empty() || t.starts_with('|') || t.starts_with("<!--") || t.starts_with("---") {
                continue;
            }
            if let Some(h) = t.strip_prefix("### ").or_else(|| t.strip_prefix("## ")).or_else(|| t.strip_prefix("# ")) {
                let clean = h.replace("**", "").trim().to_string();
                if !clean.is_empty() {
                    rows.push(NoteRow::Heading(clean));
                }
            } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("· ")) {
                let clean = b.replace("**", "").trim().to_string();
                if !clean.is_empty() && !clean.starts_with('[') {
                    rows.push(NoteRow::Bullet(clean));
                }
            }
            if rows.len() >= 18 {
                break;
            }
        }
        if rows.is_empty() {
            for line in github::changelog_lines(body).into_iter().take(12) {
                rows.push(NoteRow::Bullet(line));
            }
        }
        if rows.is_empty() {
            return;
        }
        ui.add_space(14.0);
        ui.label(RichText::new("更新日志").size(12.0).strong().color(p.faint));
        ui.add_space(6.0);
        Frame::new()
            .fill(p.canvas)
            .corner_radius(CornerRadius::same(11))
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 5.0;
                for (i, row) in rows.iter().enumerate() {
                    match row {
                        NoteRow::Heading(h) => {
                            if i > 0 {
                                ui.add_space(4.0);
                            }
                            ui.label(RichText::new(h).size(12.5).strong().color(p.text));
                        }
                        NoteRow::Bullet(b) => {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                let (dr, _) = ui.allocate_exact_size(Vec2::new(6.0, 16.0), Sense::hover());
                                ui.painter().circle_filled(Pos2::new(dr.center().x, dr.center().y), 2.3, p.accent);
                                ui.add(egui::Label::new(RichText::new(b).size(12.5).color(p.muted)).wrap());
                            });
                        }
                    }
                }
            });
    }

    fn draw_sidebar(&mut self, ui: &mut Ui, p: &Palette) {
        // Brand Header (real embedded app icon with fallback)
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
            if let Some(tex) = &self.brand_icon {
                ui.painter().image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            } else {
                ui.painter().rect_filled(rect, CornerRadius::same(7), p.accent);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "G", egui::FontId::proportional(13.0), p.on_accent);
            }
            ui.label(RichText::new("Gitup Launcher").size(14.0).strong().color(p.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("v{}", self_update::current_version())).monospace().size(11.0).color(p.faint));
            });
        });

        ui.add_space(12.0);
        ui.label(RichText::new("应用库").size(11.0).strong().color(p.faint));
        ui.add_space(3.0);

        let list = repos();
        let total_sub = (0..list.len()).filter(|&i| self.state.subscribed[i]).count();
        let total_inst = (0..list.len()).filter(|&i| self.state.subscribed[i] && self.state.is_installed(i)).count();
        let total_upd = (0..list.len()).filter(|&i| self.state.subscribed[i] && self.state.has_update(i)).count();
        let total_avail = (0..list.len()).filter(|&i| self.state.subscribed[i] && !self.state.is_installed(i)).count();
        let total_jobs = (0..list.len()).filter(|&i| self.state.busy(i)).count();

        for (filter, icon, label, count, accent_badge) in [
            (Filter::All, Icon::Grid, "全部应用", total_sub, false),
            (Filter::Installed, Icon::CheckCircle, "已安装", total_inst, false),
            (Filter::Updatable, Icon::ArrowUpCircle, "可更新", total_upd, total_upd > 0),
            (Filter::Available, Icon::Download, "未安装", total_avail, false),
        ] {
            let active = self.page == Page::Apps && self.filter == filter;
            if self.nav_row(ui, p, active, icon, label, Some((count.to_string(), accent_badge))) {
                self.page = Page::Apps;
                self.filter = filter;
                self.confirm_remove_repo = None;
                self.confirm_uninstall = None;
            }
        }

        ui.add_space(10.0);
        ui.label(RichText::new("队列").size(11.0).strong().color(p.faint));
        ui.add_space(3.0);
        if self.nav_row(ui, p, self.page == Page::Tasks, Icon::Tasks, "活动任务", Some((total_jobs.to_string(), total_jobs > 0))) {
            self.page = Page::Tasks;
            self.confirm_remove_repo = None;
            self.confirm_uninstall = None;
        }

        // Bottom Pinned Actions: + 添加订阅 (⌘N) & 设置 (⌘,)
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            if self.nav_row(ui, p, self.page == Page::Settings, Icon::Settings, "设置", Some(("⌘,".to_string(), false))) {
                self.page = Page::Settings;
                self.confirm_remove_repo = None;
                self.confirm_uninstall = None;
            }
            ui.add_space(5.0);

            let sub_resp = Frame::new()
                .fill(p.pill_blue_bg)
                .corner_radius(CornerRadius::same(9))
                .stroke(Stroke::new(1.0, tint(p.accent, 60)))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        draw_icon(ui.painter(), ir, Icon::Plus, p.pill_blue_fg);
                        ui.label(RichText::new("添加订阅").size(13.0).strong().color(p.pill_blue_fg));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("⌘N").monospace().size(11.0).color(p.pill_blue_fg));
                        });
                    });
                })
                .response
                .interact(Sense::click());
            if sub_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if sub_resp.clicked() {
                self.subscribe_open = true;
                self.subscribe_focus = true;
                self.composer_error = None;
            }

            ui.add_space(6.0);
            ui.separator();
            if !self.state.status.is_empty() {
                let st = &self.state.status;
                let dot_col = if st.contains("失败") || st.contains("错误") || st.contains("限流") || st.contains("无效") {
                    p.amber
                } else if total_jobs > 0 || st.contains("正在") || st.contains("检查中") || st.contains("同步") {
                    p.accent
                } else {
                    p.green
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (dr, _) = ui.allocate_exact_size(Vec2::new(7.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.0, dot_col);
                    ui.add(egui::Label::new(RichText::new(st).size(11.0).color(p.muted)).truncate());
                });
            }
        });
    }

    fn nav_row(&self, ui: &mut Ui, p: &Palette, active: bool, icon: Icon, label: &str, badge: Option<(String, bool)>) -> bool {
        let fill = if active { p.surface } else { Color32::TRANSPARENT };
        let stroke = if active { Stroke::new(1.0, p.border) } else { Stroke::NONE };
        let resp = Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(8))
            .stroke(stroke)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let fg = if active { p.accent } else { p.text };
                    let ico_col = if active { p.accent } else { p.muted };
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                    draw_icon(ui.painter(), ir, icon, ico_col);
                    let text = if active { RichText::new(label).size(13.0).strong().color(fg) } else { RichText::new(label).size(13.0).color(fg) };
                    ui.label(text);
                    if let Some((badge_txt, is_accent)) = badge {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (bg, fg) = if is_accent {
                                (p.accent, p.on_accent)
                            } else {
                                (p.chip, p.muted)
                            };
                            Frame::new()
                                .fill(bg)
                                .corner_radius(CornerRadius::same(255))
                                .inner_margin(Margin::symmetric(7, 1))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(badge_txt).monospace().size(11.0).color(fg));
                                });
                        });
                    }
                });
            })
            .response
            .interact(Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    fn tab_button(ui: &mut Ui, p: &Palette, active: bool, label: &str) -> bool {
        let fill = if active { p.surface } else { Color32::TRANSPARENT };
        let fg = if active { p.text } else { p.muted };
        let btn = egui::Button::new(RichText::new(label).size(12.5).color(fg))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 24.0));
        ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    fn pill_button(ui: &mut Ui, label: &str, fill: Color32, fg: Color32, min_w: f32) -> egui::Response {
        let btn = egui::Button::new(RichText::new(label).size(12.0).strong().color(fg))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(255))
            .min_size(Vec2::new(min_w, 27.0));
        ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn secondary_button(ui: &mut Ui, p: &Palette, label: &str) -> egui::Response {
        let btn = egui::Button::new(RichText::new(label).size(12.0).color(p.text))
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 27.0));
        ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn styled_text_input(ui: &mut Ui, p: &Palette, value: &mut String, width: f32, hint: &str, password: bool) -> egui::Response {
        Frame::new()
            .fill(p.canvas)
            .corner_radius(CornerRadius::same(9))
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                let mut edit = TextEdit::singleline(value).frame(Frame::NONE).desired_width(width).password(password);
                if !hint.is_empty() {
                    edit = edit.hint_text(hint);
                }
                ui.add(edit)
            })
            .inner
    }

    fn toggle_switch(ui: &mut Ui, p: &Palette, on: &mut bool, label: &str) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 20.0), Sense::click());
            let track_fill = if *on { p.accent } else { p.chip };
            ui.painter().rect_filled(rect, CornerRadius::same(255), track_fill);
            if !*on {
                ui.painter().rect_stroke(rect, CornerRadius::same(255), Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
            }
            let knob_r = 7.5;
            let knob_x = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
            let knob_c = Pos2::new(knob_x, rect.center().y);
            ui.painter().circle_filled(Pos2::new(knob_c.x, knob_c.y + 0.8), knob_r, Color32::from_black_alpha(36));
            ui.painter().circle_filled(knob_c, knob_r, Color32::WHITE);
            let lbl_resp = ui.add(egui::Label::new(RichText::new(label).size(12.5).color(p.text)).sense(Sense::click()));
            if resp.hovered() || lbl_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() || lbl_resp.clicked() {
                *on = !*on;
                changed = true;
            }
        });
        changed
    }

    fn draw_center(&mut self, ui: &mut Ui, p: &Palette, dark: bool) {
        let visible = if self.page == Page::Apps { self.visible() } else { Vec::new() };
        let avail_w = ui.available_width();
        let compact = avail_w < 640.0;

        // Unified Top Toolbar
        Frame::new()
            .fill(p.canvas)
            .inner_margin(Margin::symmetric(20, 10))
            .stroke(Stroke::new(1.0, p.border))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let sb_tip = if self.sidebar_collapsed { "展开侧边栏 (⌥⌘S)" } else { "折叠侧边栏 (⌥⌘S)" };
                    if Self::icon_button(ui, p, "toolbar_sidebar_btn", Icon::Sidebar, sb_tip) {
                        self.sidebar_collapsed = !self.sidebar_collapsed;
                    }

                    let title = match (self.page, self.filter) {
                        (Page::Settings, _) => "设置",
                        (Page::Tasks, _) => "活动任务",
                        (Page::Apps, Filter::All) => "全部应用",
                        (Page::Apps, Filter::Installed) => "已安装",
                        (Page::Apps, Filter::Updatable) => "可更新",
                        (Page::Apps, Filter::Available) => "未安装",
                    };
                    ui.heading(RichText::new(title).size(17.5).strong());

                    if !compact {
                        let sub = match self.page {
                            Page::Settings => "修改即时生效".to_string(),
                            Page::Tasks => {
                                let n = (0..repos().len()).filter(|&i| self.state.busy(i)).count();
                                if n > 0 { format!("{n} 个进行中") } else { "队列空闲".to_string() }
                            }
                            Page::Apps => format!("{} 个应用", visible.len()),
                        };
                        ui.label(RichText::new(sub).size(12.0).color(p.muted));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.draw_self_update_pill(ui, p);

                        if self.page == Page::Apps {
                            if Self::icon_button(ui, p, "toolbar_refresh_btn", Icon::Refresh, "刷新全部仓库 (⌘R)") {
                                self.spawn_meta_fetch_all();
                            }

                            Frame::new().fill(p.chip).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(2)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if Self::icon_segment_button(ui, p, self.state.layout == View::List, Icon::List, "列表视图") {
                                        self.state.layout = View::List;
                                    }
                                    if Self::icon_segment_button(ui, p, self.state.layout == View::Grid, Icon::Grid, "网格视图") {
                                        self.state.layout = View::Grid;
                                    }
                                });
                            });

                            let sort_label = if self.state.sort == SortBy::Name {
                                if compact { "名称 ↕" } else { "排序：名称" }
                            } else if compact {
                                "更新 ↕"
                            } else {
                                "排序：最近更新"
                            };
                            let sort_btn = egui::Button::new(RichText::new(sort_label).size(12.0).color(p.text))
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0, p.border))
                                .corner_radius(CornerRadius::same(255))
                                .min_size(Vec2::new(0.0, 27.0));
                            if ui.add(sort_btn).on_hover_text("点击切换排序方式（名称 A-Z / 最近更新）").clicked() {
                                self.state.sort = if self.state.sort == SortBy::Name { SortBy::Updated } else { SortBy::Name };
                            }

                            // Capsule macOS Search Bar
                            let search_w = if compact { 132.0 } else { 206.0 };
                            Frame::new()
                                .fill(p.surface)
                                .corner_radius(CornerRadius::same(255))
                                .stroke(Stroke::new(1.0, p.border))
                                .inner_margin(Margin::symmetric(10, 4))
                                .show(ui, |ui| {
                                    ui.set_width(search_w);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                                        draw_icon(ui.painter(), ir, Icon::Search, p.faint);
                                        let input_w = (search_w - 50.0).max(60.0);
                                        let search_resp = ui.add(
                                            TextEdit::singleline(&mut self.search)
                                                .frame(Frame::NONE)
                                                .hint_text(if compact { "搜索…" } else { "搜索应用或仓库…" })
                                                .desired_width(input_w),
                                        );
                                        if std::mem::take(&mut self.search_focus) {
                                            search_resp.request_focus();
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if !self.search.is_empty() {
                                                let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::click());
                                                draw_icon(ui.painter(), cr.shrink(2.0), Icon::Close, p.muted);
                                                if cresp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if cresp.on_hover_text("清空搜索 (Esc)").clicked() {
                                                    self.search.clear();
                                                }
                                            } else {
                                                ui.label(RichText::new("⌘K").monospace().size(10.5).color(p.faint));
                                            }
                                        });
                                    });
                                });
                        } else if Self::pill_button(ui, "返回应用库", p.surface, p.text, 88.0).clicked() {
                            self.page = Page::Apps;
                            self.confirm_remove_repo = None;
                            self.confirm_uninstall = None;
                        }
                    });
                });
            });

        // Main Scrollable Body
        ScrollArea::vertical().id_salt("center_scroll").auto_shrink([false, false]).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(24, 20)).show(ui, |ui| {
                match self.page {
                    Page::Apps => self.draw_apps_view(ui, &visible, p, dark),
                    Page::Tasks => self.draw_tasks_view(ui, p, dark),
                    Page::Settings => self.draw_settings_view(ui, p, dark),
                }
            });
        });
    }

    fn draw_self_update_pill(&mut self, ui: &mut Ui, p: &Palette) {
        match &self.self_update {
            SelfUpdateState::Ready { version, .. } => {
                if Self::pill_button(ui, &format!("重启更新 V{}", version.to_uppercase()), p.green, p.on_accent, 96.0).clicked() {
                    self.apply_self_update_and_relaunch();
                }
            }
            SelfUpdateState::Available(rel) => {
                let cap = format!("新版 V{}", version::clean_tag(&rel.tag).to_uppercase());
                if Self::pill_button(ui, &cap, p.pill_blue_bg, p.pill_blue_fg, 76.0).clicked() {
                    self.start_self_update_download();
                }
            }
            SelfUpdateState::Downloading { cancel, .. } => {
                let pct = self.self_update.progress_pct().unwrap_or(0);
                if Self::pill_button(ui, &format!("取消 {pct}%"), tint(p.danger, 36), p.danger, 76.0).clicked() {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            SelfUpdateState::Error(err) => {
                ui.label(RichText::new("更新失败").color(p.amber).size(11.5)).on_hover_text(err);
            }
            _ => {}
        }
    }

    fn visible(&self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        let list = repos();
        let mut out: Vec<usize> = (0..list.len())
            .filter(|&i| self.state.subscribed[i])
            .filter(|&i| match self.filter {
                Filter::All => true,
                Filter::Installed => self.state.is_installed(i),
                Filter::Updatable => self.state.has_update(i),
                Filter::Available => !self.state.is_installed(i),
            })
            .filter(|&i| {
                let r = &list[i];
                q.is_empty() || r.name.to_lowercase().contains(&q) || r.slug.to_lowercase().contains(&q) || r.tagline.to_lowercase().contains(&q)
            })
            .collect();
        match self.state.sort {
            SortBy::Name => out.sort_by(|&a, &b| list[a].name.cmp(list[b].name)),
            SortBy::Updated => out.sort_by(|&a, &b| {
                let da = self.state.release(a).map(|r| r.published.as_str()).unwrap_or("");
                let db = self.state.release(b).map(|r| r.published.as_str()).unwrap_or("");
                db.cmp(da)
            }),
        }
        out
    }

    fn draw_empty_state(ui: &mut Ui, p: &Palette, icon: Icon, title: &str, subtitle: &str, action_label: Option<&str>) -> bool {
        let mut clicked = false;
        ui.vertical_centered(|ui| {
            ui.add_space(76.0);
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
            ui.painter().circle_filled(badge_rect.center(), 26.0, p.chip);
            draw_icon(ui.painter(), badge_rect.shrink(14.0), icon, p.faint);
            ui.add_space(12.0);
            ui.label(RichText::new(title).size(15.0).strong().color(p.text));
            ui.add_space(4.0);
            ui.label(RichText::new(subtitle).size(12.5).color(p.muted));
            if let Some(cap) = action_label {
                ui.add_space(14.0);
                if Self::pill_button(ui, cap, p.pill_blue_bg, p.pill_blue_fg, 108.0).clicked() {
                    clicked = true;
                }
            }
        });
        clicked
    }

    fn draw_apps_view(&mut self, ui: &mut Ui, apps: &[usize], p: &Palette, dark: bool) {
        let list = repos();
        // Single-row Update Spotlight on All view when updates exist
        if self.filter == Filter::All && self.search.trim().is_empty() {
            let upd_idxs: Vec<usize> = (0..list.len()).filter(|&i| self.state.subscribed[i] && self.state.has_update(i)).collect();
            if !upd_idxs.is_empty() {
                let names: String = upd_idxs.iter().take(3).map(|&i| list[i].name).collect::<Vec<_>>().join("、");
                Frame::new()
                    .fill(p.pill_blue_bg)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.0, tint(p.accent, 65)))
                    .inner_margin(Margin::symmetric(16, 11))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            draw_icon(ui.painter(), ir, Icon::ArrowUpCircle, p.pill_blue_fg);
                            ui.label(RichText::new(format!("有 {} 个应用可更新", upd_idxs.len())).size(13.0).strong().color(p.text));
                            for &uidx in upd_idxs.iter().take(3) {
                                self.draw_tile(ui, uidx, 20.0, dark);
                            }
                            ui.label(RichText::new(names).size(12.5).color(p.muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if Self::pill_button(ui, "一键全部更新", p.accent, p.on_accent, 96.0).clicked() {
                                    self.update_all();
                                }
                                if Self::pill_button(ui, "仅看可更新", p.surface, p.text, 82.0).clicked() {
                                    self.filter = Filter::Updatable;
                                }
                            });
                        });
                    });
                ui.add_space(16.0);
            }
        }

        if apps.is_empty() {
            let has_filter = self.filter != Filter::All || !self.search.is_empty();
            let sub = if !self.search.is_empty() {
                "换个关键词试试，或清空搜索查看全部订阅。"
            } else {
                "当前分类下暂无应用，点击左下角「添加订阅」即可追踪更多 GitHub 仓库。"
            };
            if Self::draw_empty_state(ui, p, Icon::Search, "没有找到匹配的应用", sub, has_filter.then_some("查看全部应用")) {
                self.filter = Filter::All;
                self.search.clear();
            }
            return;
        }

        let mut pending_delete: Option<usize> = None;
        if self.filter == Filter::All {
            let installed: Vec<usize> = apps.iter().copied().filter(|&i| self.state.is_installed(i)).collect();
            let missing: Vec<usize> = apps.iter().copied().filter(|&i| !self.state.is_installed(i)).collect();
            for (title, group) in [("已安装", installed), ("未安装", missing)] {
                if group.is_empty() {
                    continue;
                }
                self.draw_section_header(ui, p, title, group.len());
                self.draw_app_collection(ui, &group, p, dark, &mut pending_delete);
                ui.add_space(14.0);
            }
        } else {
            self.draw_app_collection(ui, apps, p, dark, &mut pending_delete);
        }
        if let Some(del_idx) = pending_delete {
            if self.selected == Some(del_idx) {
                self.selected = None;
            }
            self.delete_subscription(del_idx);
        }
    }

    fn draw_section_header(&self, ui: &mut Ui, p: &Palette, title: &str, count: usize) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(13.0).strong().color(p.muted));
            Frame::new().fill(p.chip).corner_radius(CornerRadius::same(255)).inner_margin(Margin::symmetric(7, 1)).show(ui, |ui| {
                ui.label(RichText::new(count.to_string()).monospace().size(11.0).color(p.faint));
            });
        });
        ui.add_space(8.0);
    }

    fn draw_app_collection(&mut self, ui: &mut Ui, group: &[usize], p: &Palette, dark: bool, pending_delete: &mut Option<usize>) {
        match self.state.layout {
            View::Grid => {
                const CARD_GAP: f32 = 14.0;
                const CARD_H: f32 = 176.0;
                let avail = ui.available_width().max(260.0);
                let cols = ((avail + CARD_GAP) / 292.0).floor().max(1.0) as usize;
                let card_w = ((avail - CARD_GAP * (cols.saturating_sub(1)) as f32) / cols as f32).floor();
                for chunk in group.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = CARD_GAP;
                        for &idx in chunk {
                            self.draw_grid_card(ui, idx, p, dark, Vec2::new(card_w, CARD_H), pending_delete);
                        }
                    });
                    ui.add_space(CARD_GAP);
                }
            }
            View::List => self.draw_list_table(ui, group, p, dark, pending_delete),
        }
    }

    fn draw_tile(&self, ui: &mut Ui, idx: usize, size: f32, dark: bool) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let painter = ui.painter();
        let radius = CornerRadius::same((size * 0.24).round() as u8);
        let shadow = egui::epaint::Shadow {
            offset: [0, 2],
            blur: 6,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 70 } else { 24 }),
        };
        painter.add(shadow.as_shape(rect, radius));
        if let Some(tex) = self.icons.get(idx).and_then(|t| t.as_ref()) {
            let (u0, v0, u1, v1) = self.icon_uv[idx];
            painter.image(tex.id(), rect, Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1)), Color32::WHITE);
        } else {
            let repo = repos()[idx];
            let (r, g, b) = catalog::tile_color(repo.id);
            let base = Color32::from_rgb(r, g, b);
            painter.rect_filled(rect, radius, base);
            // Soft top highlight sheen for native squircle depth
            let top_half = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.center().y));
            painter.rect_filled(top_half, CornerRadius { nw: radius.nw, ne: radius.ne, sw: 0, se: 0 }, Color32::from_white_alpha(24));
            painter.rect_stroke(rect, radius, Stroke::new(1.0, Color32::from_white_alpha(40)), egui::StrokeKind::Inside);
            let ch = repo.name.chars().next().unwrap_or('?').to_string();
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::proportional(size * 0.44), Color32::WHITE);
        }
    }

    fn summary_text(&self, idx: usize) -> String {
        let repo = repos()[idx];
        self.descriptions.get(repo.slug).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| repo.summary.to_string())
    }

    /// Returns true if the pointer is over or clicked the action pill (prevents card click conflict).
    fn draw_action_pill(&mut self, ui: &mut Ui, idx: usize, p: &Palette, min_w: f32) -> bool {
        if let Some(job) = &self.state.repos[idx].job {
            let label = if job.phase == JobPhase::Installing {
                "安装中…".to_string()
            } else if job.total > 0 {
                format!("{}%", (job.progress * 100.0).round() as u8)
            } else {
                "下载中".to_string()
            };
            let btn = egui::Button::new(RichText::new(label).monospace().size(11.5).strong().color(p.pill_blue_fg))
                .fill(p.pill_blue_bg)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(255))
                .min_size(Vec2::new(min_w.max(68.0), 27.0));
            let resp = ui.add(btn).on_hover_text("点击取消下载");
            if resp.clicked() {
                self.act(idx);
            }
            resp.hovered() || resp.clicked()
        } else {
            let (cap, fill, fg) = if self.state.has_update(idx) {
                ("更新", p.accent, p.on_accent)
            } else if self.state.is_installed(idx) {
                ("打开", p.chip, p.text)
            } else {
                ("安装", p.pill_blue_bg, p.pill_blue_fg)
            };
            let resp = Self::pill_button(ui, cap, fill, fg, min_w);
            if resp.clicked() {
                self.act(idx);
            }
            resp.hovered() || resp.clicked()
        }
    }

    fn select_app(&mut self, _ctx: &egui::Context, idx: usize) {
        self.selected = Some(idx);
        self.confirm_uninstall = None;
    }

    fn draw_context_menu_items(&mut self, ui: &mut Ui, idx: usize, p: &Palette, pending_delete: &mut Option<usize>) {
        let inst = self.state.is_installed(idx);
        let busy = self.state.busy(idx);
        if ui.button("查看详情与更新日志").clicked() {
            self.select_app(ui.ctx(), idx);
            ui.close();
        }
        if ui.button("打开 GitHub 仓库").clicked() {
            self.open_repo_page(idx);
            ui.close();
        }
        if ui.button("所有 Release").clicked() {
            let _ = open_https_url(&format!("https://github.com/{}/releases", repos()[idx].slug));
            ui.close();
        }
        if inst && ui.button("在 Finder 中显示").clicked() {
            self.reveal_in_finder(idx);
            ui.close();
        }
        ui.separator();
        if inst && !busy && ui.button(RichText::new("卸载软件（移入废纸篓）").color(p.danger)).clicked() {
            self.uninstall(idx);
            ui.close();
        }
        if ui.button(RichText::new("取消订阅").color(p.danger)).clicked() {
            *pending_delete = Some(idx);
            ui.close();
        }
    }

    fn draw_grid_card(&mut self, ui: &mut Ui, idx: usize, p: &Palette, dark: bool, card_size: Vec2, pending_delete: &mut Option<usize>) {
        let selected = self.selected == Some(idx);
        let (card_rect, resp) = ui.allocate_exact_size(card_size, Sense::hover());
        let over = resp.contains_pointer();

        let stroke = if selected {
            Stroke::new(1.8, p.accent)
        } else if over {
            Stroke::new(1.0, tint(p.accent, 120))
        } else {
            Stroke::new(1.0, p.border)
        };
        let radius = CornerRadius::same(14);
        let shadow = egui::epaint::Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 64 } else { 14 }),
        };
        ui.painter().add(shadow.as_shape(card_rect, radius));
        ui.painter().rect(card_rect, radius, p.surface, stroke, egui::StrokeKind::Inside);
        if dark {
            ui.painter().hline(
                (card_rect.left() + 14.0)..=(card_rect.right() - 14.0),
                card_rect.top() + 1.0,
                Stroke::new(1.0, Color32::from_white_alpha(16)),
            );
        }

        let inner_rect = card_rect.shrink2(Vec2::new(15.0, 14.0));
        let inner_w = inner_rect.width().max(100.0);
        let mut control_hit = false;

        // Unique id_salt per card prevents child buttons/menus across the same row from colliding
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("grid_card", idx))
                .max_rect(inner_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        child.set_clip_rect(inner_rect.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing.y = 0.0;

        // 1. Top Row (48px): icon + truncated title/version + overflow menu
        let (top_rect, _) = child.allocate_exact_size(Vec2::new(inner_w, 48.0), Sense::hover());
        let mut top_ui = child.new_child(
            egui::UiBuilder::new()
                .id_salt("top")
                .max_rect(top_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        top_ui.set_clip_rect(top_rect.intersect(child.clip_rect()));
        self.draw_tile(&mut top_ui, idx, 48.0, dark);
        top_ui.add_space(4.0);
        let title_w = (inner_w - 48.0 - 4.0 - 38.0).max(60.0);
        top_ui.allocate_ui_with_layout(Vec2::new(title_w, 48.0), Layout::top_down(Align::Min), |ui| {
            ui.set_max_width(title_w);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(repos()[idx].name).size(14.5).strong().color(p.text)).truncate());
            let owner = repos()[idx].slug.split('/').next().unwrap_or("");
            let (ver_txt, ver_col) = match self.state.release(idx) {
                Some(rel) => {
                    let latest = format!("v{}", version::clean_tag(&rel.tag));
                    if self.state.has_update(idx) {
                        (format!("v{} → {latest} · {owner}", self.state.repos[idx].installed.as_deref().unwrap_or("")), p.pill_blue_fg)
                    } else {
                        (format!("{latest} · {owner}"), p.muted)
                    }
                }
                None => (format!("检查中… · {owner}"), p.faint),
            };
            if self.state.has_update(idx) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let (dr, _) = ui.allocate_exact_size(Vec2::new(6.0, 12.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.0, p.accent);
                    ui.add(egui::Label::new(RichText::new(ver_txt).monospace().size(11.0).color(ver_col)).truncate());
                });
            } else {
                ui.add(egui::Label::new(RichText::new(ver_txt).monospace().size(11.0).color(ver_col)).truncate());
            }
        });
        top_ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
            if Self::overflow_menu_button(ui, p, |ui| self.draw_context_menu_items(ui, idx, p, pending_delete)) {
                control_hit = true;
            }
        });

        // 2. Description (8px gap + 36px exact 2-line clip)
        child.add_space(8.0);
        let (desc_rect, _) = child.allocate_exact_size(Vec2::new(inner_w, 36.0), Sense::hover());
        let mut desc_ui = child.new_child(
            egui::UiBuilder::new()
                .id_salt("desc")
                .max_rect(desc_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        desc_ui.set_clip_rect(desc_rect.intersect(child.clip_rect()));
        desc_ui.add(egui::Label::new(RichText::new(self.summary_text(idx)).size(12.2).color(p.muted)).wrap());

        // 3. Progress bar slot (6px gap + 4px height)
        child.add_space(6.0);
        let (prog_rect, _) = child.allocate_exact_size(Vec2::new(inner_w, 4.0), Sense::hover());
        if let Some(job) = &self.state.repos[idx].job {
            let mut prog_ui = child.new_child(egui::UiBuilder::new().id_salt("prog").max_rect(prog_rect));
            Self::draw_progress_bar(&mut prog_ui, p, job.progress, inner_w, 4.0);
        }

        // 4. Hairline divider (8px gap + 1px line + 8px gap)
        child.add_space(8.0);
        let (line_rect, _) = child.allocate_exact_size(Vec2::new(inner_w, 1.0), Sense::hover());
        child.painter().hline(line_rect.x_range(), line_rect.center().y, Stroke::new(1.0, p.border));
        child.add_space(8.0);

        // 5. Footer row (29px exact: date/speed on left, Open/Update/Install pill on right)
        let (foot_rect, _) = child.allocate_exact_size(Vec2::new(inner_w, 29.0), Sense::hover());
        let mut foot_ui = child.new_child(
            egui::UiBuilder::new()
                .id_salt("foot")
                .max_rect(foot_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let foot_left = if let Some(job) = &self.state.repos[idx].job {
            if job.phase == JobPhase::Installing {
                ("正在安装…".to_string(), p.pill_blue_fg)
            } else {
                (format!("{:.1} MB/s", job.speed / 1_048_576.0), p.pill_blue_fg)
            }
        } else if let Some(rel) = self.state.release(idx) {
            (version::fmt_date(&rel.published), p.faint)
        } else {
            ("等待同步".to_string(), p.faint)
        };
        foot_ui.label(RichText::new(foot_left.0).size(11.5).color(foot_left.1));
        foot_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if self.draw_action_pill(ui, idx, p, 64.0) {
                control_hit = true;
            }
        });

        if over && !control_hit {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.context_menu(|ui| self.draw_context_menu_items(ui, idx, p, pending_delete));
        if over && !control_hit && ui.input(|i| i.pointer.primary_clicked()) {
            self.select_app(ui.ctx(), idx);
        }
    }

    fn draw_list_table(&mut self, ui: &mut Ui, group: &[usize], p: &Palette, dark: bool, pending_delete: &mut Option<usize>) {
        let show_date = ui.available_width() >= 640.0;
        let right_cols_w = if show_date { 420.0 } else { 320.0 };

        Frame::new()
            .fill(p.surface)
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                // Table Header
                Frame::new()
                    .fill(p.surface_hover)
                    .inner_margin(Margin::symmetric(16, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("应用").size(11.5).strong().color(p.faint));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_sized([104.0, 16.0], egui::Label::new(RichText::new("操作").size(11.5).strong().color(p.faint)));
                                ui.add_sized([74.0, 16.0], egui::Label::new(RichText::new("状态").size(11.5).strong().color(p.faint)));
                                if show_date {
                                    ui.add_sized([92.0, 16.0], egui::Label::new(RichText::new("更新日期").size(11.5).strong().color(p.faint)));
                                }
                                ui.add_sized([124.0, 16.0], egui::Label::new(RichText::new("版本").size(11.5).strong().color(p.faint)));
                            });
                        });
                    });

                for (pos, &idx) in group.iter().enumerate() {
                    ui.push_id(("list_row", idx), |ui| {
                        let selected = self.selected == Some(idx);
                        let row_fill = if selected { p.selected_bg } else { Color32::TRANSPARENT };

                        let mut control_hit = false;
                        let resp = Frame::new()
                            .fill(row_fill)
                            .inner_margin(Margin::symmetric(16, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    self.draw_tile(ui, idx, 36.0, dark);
                                    ui.add_space(4.0);
                                    let info_w = (ui.available_width() - right_cols_w).max(110.0);
                                    ui.allocate_ui_with_layout(Vec2::new(info_w, 36.0), Layout::top_down(Align::Min), |ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.add(egui::Label::new(RichText::new(repos()[idx].name).size(13.5).strong().color(p.text)).truncate());
                                        ui.add(egui::Label::new(RichText::new(self.summary_text(idx)).size(12.0).color(p.muted)).truncate());
                                    });

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if Self::overflow_menu_button(ui, p, |ui| self.draw_context_menu_items(ui, idx, p, pending_delete)) {
                                            control_hit = true;
                                        }
                                        if self.draw_action_pill(ui, idx, p, 64.0) {
                                            control_hit = true;
                                        }
                                        ui.add_space(8.0);

                                        let (st_txt, st_fg, st_bg) = if self.state.has_update(idx) {
                                            ("可更新", p.pill_blue_fg, p.pill_blue_bg)
                                        } else if self.state.is_installed(idx) {
                                            ("已安装", p.green, tint(p.green, 24))
                                        } else {
                                            ("未安装", p.muted, p.chip)
                                        };
                                        ui.allocate_ui_with_layout(Vec2::new(70.0, 24.0), Layout::left_to_right(Align::Center), |ui| {
                                            Frame::new().fill(st_bg).corner_radius(CornerRadius::same(255)).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
                                                ui.label(RichText::new(st_txt).size(11.0).strong().color(st_fg));
                                            });
                                        });

                                        if show_date {
                                            let date = self.state.release(idx).map(|r| version::fmt_date(&r.published)).unwrap_or_else(|| "—".into());
                                            ui.add_sized([92.0, 18.0], egui::Label::new(RichText::new(date).monospace().size(11.5).color(p.muted)));
                                        }

                                        let (ver_txt, ver_col) = match self.state.release(idx) {
                                            Some(r) => {
                                                let latest = format!("v{}", version::clean_tag(&r.tag));
                                                if self.state.has_update(idx) {
                                                    (format!("v{} → {latest}", self.state.repos[idx].installed.as_deref().unwrap_or("")), p.pill_blue_fg)
                                                } else {
                                                    (latest, p.muted)
                                                }
                                            }
                                            None => ("—".into(), p.faint),
                                        };
                                        ui.add_sized([124.0, 18.0], egui::Label::new(RichText::new(ver_txt).monospace().size(11.5).color(ver_col)).truncate());
                                    });
                                });
                            })
                            .response;

                        // macOS inset hairline divider (16px left/right inset)
                        if pos > 0 {
                            ui.painter().hline(
                                (resp.rect.left() + 16.0)..=(resp.rect.right() - 16.0),
                                resp.rect.top(),
                                Stroke::new(1.0, p.border),
                            );
                        }

                        let over = resp.contains_pointer();
                        if over && !control_hit {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        resp.context_menu(|ui| self.draw_context_menu_items(ui, idx, p, pending_delete));
                        if over && !control_hit && ui.input(|i| i.pointer.primary_clicked()) {
                            self.select_app(ui.ctx(), idx);
                        }
                    });
                }
            });
    }

    fn draw_tasks_view(&mut self, ui: &mut Ui, p: &Palette, dark: bool) {
        let active: Vec<usize> = (0..repos().len()).filter(|&i| self.state.busy(i)).collect();
        if active.is_empty() {
            if Self::draw_empty_state(
                ui,
                p,
                Icon::Tasks,
                "当前没有活动任务",
                "点击任意应用的「更新」或「安装」后，实时下载进度与速率会显示在这里。",
                Some("返回全部应用"),
            ) {
                self.page = Page::Apps;
            }
            return;
        }

        for idx in active {
            Frame::new()
                .fill(p.surface)
                .corner_radius(CornerRadius::same(13))
                .stroke(Stroke::new(1.0, p.border))
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        self.draw_tile(ui, idx, 42.0, dark);
                        ui.add_space(6.0);
                        let bar_w = (ui.available_width() - 100.0).max(160.0);
                        ui.allocate_ui_with_layout(Vec2::new(bar_w, 42.0), Layout::top_down(Align::Min), |ui| {
                            if let Some(job) = &self.state.repos[idx].job {
                                let meta = if job.phase == JobPhase::Installing {
                                    "正在解包安装…".to_string()
                                } else if job.total > 0 {
                                    format!("{:.1} / {:.1} MB · {:.1} MB/s", job.done as f32 / 1_048_576.0, job.total as f32 / 1_048_576.0, job.speed / 1_048_576.0)
                                } else {
                                    format!("{:.1} MB/s", job.speed / 1_048_576.0)
                                };
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(repos()[idx].name).size(14.0).strong());
                                    ui.label(RichText::new(meta).monospace().size(11.5).color(p.muted));
                                });
                                ui.add_space(6.0);
                                Self::draw_progress_bar(ui, p, job.progress, bar_w, 6.0);
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if Self::pill_button(ui, "取消", tint(p.danger, 36), p.danger, 64.0).clicked() {
                                self.act(idx);
                            }
                        });
                    });
                });
            ui.add_space(10.0);
        }
    }

    fn draw_detail_modal(&mut self, ctx: &egui::Context, idx: usize, p: &Palette, dark: bool) {
        // Translucent backdrop scrim (click outside to dismiss)
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("detail_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(if dark { 155 } else { 72 }));
                if resp.clicked() {
                    self.selected = None;
                    self.confirm_uninstall = None;
                }
            });

        let repo = &repos()[idx];
        let inst = self.state.repos[idx].installed.clone();
        let rel = self.state.release(idx).cloned();
        let (tr, tg, tb) = catalog::tile_color(repo.id);
        let hero_tint = lerp_color(p.canvas, Color32::from_rgb(tr, tg, tb), if dark { 0.10 } else { 0.055 });
        let mut close_now = false;

        let shadow = egui::epaint::Shadow {
            offset: [0, 14],
            blur: 36,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 190 } else { 60 }),
        };

        egui::Window::new("app_detail_modal_win")
            .id(egui::Id::unique("app_detail_modal"))
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new((screen.width() - 96.0).clamp(560.0, 920.0), (screen.height() - 84.0).clamp(500.0, 740.0)))
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .corner_radius(CornerRadius::same(16))
                    .stroke(Stroke::new(1.0, p.border))
                    .shadow(shadow)
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                // Custom macOS Sheet Header
                ui.horizontal(|ui| {
                    ui.label(RichText::new("应用详情").size(15.0).strong().color(p.text));
                    ui.label(RichText::new(format!("· {}", repo.name)).size(13.0).color(p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if Self::icon_button(ui, p, "detail_modal_close", Icon::Close, "关闭 (Esc)") {
                            close_now = true;
                        }
                        ui.label(RichText::new("Esc").monospace().size(10.5).color(p.faint));
                    });
                });
                ui.add_space(10.0);

                ScrollArea::vertical().id_salt("detail_modal_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    // Ambient-tinted Hero Card
                    Frame::new()
                        .fill(hero_tint)
                        .corner_radius(CornerRadius::same(13))
                        .stroke(Stroke::new(1.0, p.border))
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                self.draw_tile(ui, idx, 54.0, dark);
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(repo.name).size(17.5).strong());
                                        let (st_txt, st_fg, st_bg) = if self.state.has_update(idx) {
                                            ("可更新".to_string(), p.pill_blue_fg, p.pill_blue_bg)
                                        } else if let Some(v) = &inst {
                                            (format!("已安装 v{v}"), p.green, tint(p.green, 24))
                                        } else {
                                            ("未安装".to_string(), p.muted, p.chip)
                                        };
                                        Frame::new()
                                            .fill(st_bg)
                                            .corner_radius(CornerRadius::same(255))
                                            .inner_margin(Margin::symmetric(8, 2))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(st_txt).size(11.0).strong().color(st_fg));
                                            });
                                    });
                                    ui.label(RichText::new(repo.slug).monospace().size(11.5).color(p.muted));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let _ = self.draw_action_pill(ui, idx, p, 92.0);
                                    if inst.is_some() {
                                        if Self::pill_button(ui, "Finder 显示", p.surface, p.text, 90.0).clicked() {
                                            self.reveal_in_finder(idx);
                                        }
                                    }
                                });
                            });
                            ui.add_space(10.0);
                            ui.label(RichText::new(self.summary_text(idx)).size(12.5).color(p.muted));
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if Self::pill_button(ui, "GitHub 仓库", p.surface, p.muted, 84.0).clicked() {
                                    self.open_repo_page(idx);
                                }
                                if Self::pill_button(ui, "所有 Release", p.surface, p.muted, 86.0).clicked() {
                                    let _ = open_https_url(&format!("https://github.com/{}/releases", repo.slug));
                                }
                                if let Some(r) = &rel {
                                    if r.html_url.starts_with("https://") && Self::pill_button(ui, "网页说明", p.surface, p.muted, 72.0).clicked() {
                                        let _ = open_https_url(&r.html_url);
                                    }
                                }
                            });
                        });

                    ui.add_space(14.0);
                    ui.label(RichText::new("发布信息").size(12.0).strong().color(p.faint));
                    ui.add_space(6.0);

                    let (ver, date, size, plat) = match &rel {
                        Some(r) => (
                            if let Some(local) = inst.as_deref().filter(|_| self.state.has_update(idx)) {
                                format!("v{local} → v{}", version::clean_tag(&r.tag))
                            } else {
                                format!("v{}", version::clean_tag(&r.tag))
                            },
                            version::fmt_date(&r.published),
                            r.asset.as_ref().map(|a| format!("{:.1} MB", a.size as f32 / 1_048_576.0)).unwrap_or_else(|| "—".into()),
                            match r.asset.as_ref().map(|a| a.name.to_lowercase()) {
                                Some(n) if n.contains("universal") => "macOS 通用",
                                Some(n) if n.contains("arm64") || n.contains("aarch64") => "macOS arm64",
                                _ => "macOS",
                            },
                        ),
                        None => ("—".into(), "—".into(), "—".into(), "—"),
                    };
                    ui.columns(4, |cols| {
                        for (col, (k, v)) in cols.iter_mut().zip([
                            ("版本状态", ver.as_str()),
                            ("发布日期", date.as_str()),
                            ("安装包大小", size.as_str()),
                            ("架构平台", plat),
                        ]) {
                            Frame::new().fill(p.canvas).corner_radius(CornerRadius::same(10)).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::symmetric(12, 10)).show(col, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(RichText::new(k).size(10.5).color(p.faint));
                                ui.add(egui::Label::new(RichText::new(v).monospace().size(13.0).strong().color(p.text)).truncate());
                            });
                        }
                    });

                    // Release Notes (structured card)
                    if let Some(r) = &rel {
                        Self::draw_release_notes(ui, p, &r.body);
                    }

                    // Version Picker Card
                    ui.add_space(14.0);
                    ui.label(RichText::new("历史版本").size(12.0).strong().color(p.faint));
                    ui.add_space(6.0);
                    let mut install_picked: Option<github::MacAsset> = None;
                    Frame::new()
                        .fill(p.canvas)
                        .corner_radius(CornerRadius::same(11))
                        .stroke(Stroke::new(1.0, p.border))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("可回滚或切换到任意历史 Release 版本").size(12.0).color(p.muted));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if Self::secondary_button(ui, p, "拉取历史").clicked() {
                                        self.load_versions(idx);
                                    }
                                });
                            });
                            if let Some(picker) = self.picker.as_mut().filter(|pk| pk.idx == idx) {
                                ui.add_space(8.0);
                                if picker.loading {
                                    ui.label(RichText::new("正在获取历史版本…").size(12.0).color(p.muted));
                                } else if let Some(err) = &picker.error {
                                    ui.label(RichText::new(err).size(12.0).color(p.amber));
                                } else if !picker.list.is_empty() {
                                    let chosen = picker.chosen.min(picker.list.len() - 1);
                                    let cap = format!("v{}", version::clean_tag(&picker.list[chosen].tag));
                                    ui.horizontal(|ui| {
                                        ComboBox::from_id_salt("insp_ver_combo").width(240.0).selected_text(&cap).show_ui(ui, |ui| {
                                            for (i, r) in picker.list.iter().enumerate() {
                                                let t = format!("v{}", version::clean_tag(&r.tag));
                                                ui.selectable_value(&mut picker.chosen, i, t);
                                            }
                                        });
                                        if let Some(asset) = picker.list[chosen].asset.clone() {
                                            if Self::pill_button(ui, "安装此版本", p.pill_blue_bg, p.pill_blue_fg, 88.0).clicked() {
                                                install_picked = Some(asset);
                                            }
                                        }
                                    });
                                }
                            }
                        });
                    if let Some(asset) = install_picked {
                        self.start_download(idx, asset);
                    }

                    // Install Path & Two-Step Safe Uninstall
                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("安装位置").size(11.5).strong().color(p.faint));
                            let app_path = inst.as_ref().map(|_| format!("{}/{}.app", self.settings.install_dir, self.bundle_name(idx))).unwrap_or_else(|| "尚未安装".into());
                            ui.label(RichText::new(app_path).monospace().size(11.5).color(p.muted));
                        });
                        if inst.is_some() && !self.state.busy(idx) {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if self.confirm_uninstall == Some(idx) {
                                    if Self::pill_button(ui, "取消", p.chip, p.text, 60.0).clicked() {
                                        self.confirm_uninstall = None;
                                    }
                                    if Self::pill_button(ui, "确认移入废纸篓", p.danger, Color32::WHITE, 118.0).clicked() {
                                        self.confirm_uninstall = None;
                                        self.uninstall(idx);
                                    }
                                } else if Self::pill_button(ui, "卸载软件", tint(p.danger, 28), p.danger, 84.0).clicked() {
                                    self.confirm_uninstall = Some(idx);
                                }
                            });
                        }
                    });
                });
            });

        if close_now {
            self.selected = None;
            self.confirm_uninstall = None;
        }
    }

    fn draw_subscribe_modal(&mut self, ctx: &egui::Context, p: &Palette, dark: bool) {
        // Translucent backdrop scrim
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("subscribe_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(if dark { 155 } else { 72 }));
                if resp.clicked() {
                    self.subscribe_open = false;
                    self.composer_error = None;
                }
            });

        let shadow = egui::epaint::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 180 } else { 55 }),
        };
        egui::Window::new("subscribe_modal_win")
            .id(egui::Id::unique("subscribe_modal"))
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(436.0, 0.0))
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .corner_radius(CornerRadius::same(16))
                    .stroke(Stroke::new(1.0, p.border))
                    .shadow(shadow)
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("添加 GitHub 订阅").size(15.5).strong().color(p.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if Self::icon_button(ui, p, "sub_modal_close", Icon::Close, "关闭 (Esc)") {
                            self.subscribe_open = false;
                            self.composer_error = None;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new("粘贴 GitHub 仓库链接或 owner/repo 短格式，自动识别 macOS 安装包。").size(12.5).color(p.muted));
                ui.add_space(10.0);
                let resp = Frame::new()
                    .fill(p.canvas)
                    .corner_radius(CornerRadius::same(9))
                    .stroke(Stroke::new(1.0, if self.composer_error.is_some() { p.danger } else { p.border }))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.composer)
                                .frame(Frame::NONE)
                                .hint_text("例如：zdx8/NetScope 或 https://github.com/owner/repo")
                                .desired_width(ui.available_width()),
                        )
                    })
                    .inner;
                if std::mem::take(&mut self.subscribe_focus) {
                    resp.request_focus();
                }
                if resp.changed() {
                    self.composer_error = None;
                }
                if let Some(err) = &self.composer_error {
                    ui.add_space(4.0);
                    ui.label(RichText::new(err).size(11.5).color(p.danger));
                }
                ui.add_space(14.0);
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let submit = Self::pill_button(ui, "添加订阅", p.accent, p.on_accent, 88.0).clicked() || enter;
                    if submit && !self.composer.trim().is_empty() {
                        let text = self.composer.clone();
                        if self.import_repositories(&text) {
                            self.composer.clear();
                            self.composer_error = None;
                            self.subscribe_open = false;
                            self.page = Page::Apps;
                        } else {
                            self.composer_error = Some(self.state.status.clone());
                        }
                    }
                    if Self::pill_button(ui, "取消", p.chip, p.text, 68.0).clicked() {
                        self.subscribe_open = false;
                        self.composer_error = None;
                    }
                });
            });
    }

    fn validate_install_dir(raw: &str) -> (bool, &'static str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return (false, "请输入有效的安装目录");
        }
        let expanded = if let Some(rest) = trimmed.strip_prefix("~/") {
            std::env::var("HOME").map(|h| std::path::PathBuf::from(h).join(rest)).unwrap_or_else(|_| std::path::PathBuf::from(trimmed))
        } else if trimmed == "~" {
            std::env::var("HOME").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::PathBuf::from(trimmed))
        } else {
            std::path::PathBuf::from(trimmed)
        };
        match std::fs::metadata(&expanded) {
            Ok(meta) if meta.is_dir() && !meta.permissions().readonly() => (true, "目录可用"),
            Ok(meta) if meta.is_dir() => (false, "目录只读，无写入权限"),
            Ok(_) => (false, "路径不是文件夹"),
            Err(_) => (false, "目录不存在，安装时可能失败"),
        }
    }

    fn settings_row(ui: &mut Ui, p: &Palette, label: &str, divider: bool, body: impl FnOnce(&mut Ui)) {
        if divider {
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().hline((r.left() + 16.0)..=(r.right() - 16.0), r.center().y, Stroke::new(1.0, p.border));
        }
        Frame::new().inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.allocate_ui_with_layout(Vec2::new(116.0, 22.0), Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(label).size(13.0).color(p.text));
                });
                ui.vertical(body);
            });
        });
    }

    fn draw_settings_view(&mut self, ui: &mut Ui, p: &Palette, dark: bool) {
        let mut save = false;
        let form_w = ui.available_width().min(1080.0);
        let input_w = (form_w - 280.0).clamp(320.0, 560.0);
        let side_pad = ((ui.available_width() - form_w) * 0.5).max(0.0);

        ui.horizontal(|ui| {
            ui.add_space(side_pad);
            ui.allocate_ui_with_layout(Vec2::new(form_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(form_w);

                // Section 1: General Settings (macOS Inset Grouped List)
                ui.label(RichText::new("通用").size(13.5).strong().color(p.muted));
                ui.add_space(6.0);
                Frame::new()
                    .fill(p.surface)
                    .corner_radius(CornerRadius::same(14))
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::same(0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 0.0;

                        Self::settings_row(ui, p, "外观", false, |ui| {
                            Frame::new().fill(p.chip).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(2)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for (name, mode) in [("跟随系统", ThemeMode::System), ("浅色", ThemeMode::Light), ("深色", ThemeMode::Dark)] {
                                        if Self::tab_button(ui, p, self.settings.theme == mode, name) {
                                            self.settings.theme = mode;
                                            self.ctx.set_theme(theme::theme_preference(mode));
                                            save = true;
                                        }
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.label(RichText::new("选择「跟随系统」时自动响应 macOS 系统深浅色切换").size(11.5).color(p.muted));
                        });

                        Self::settings_row(ui, p, "安装目录", true, |ui| {
                            Frame::new().fill(p.chip).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(2)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for preset in ["/Applications", "~/Applications"] {
                                        if Self::tab_button(ui, p, self.settings.install_dir == preset, preset) {
                                            self.settings.install_dir = preset.to_string();
                                            self.state.rescan_installed(&self.settings.install_dir, &self.settings.bundle_overrides);
                                            self.spawn_icon_load();
                                            save = true;
                                        }
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let dir_resp = Self::styled_text_input(ui, p, &mut self.settings.install_dir, input_w, "/Applications", false);
                                if dir_resp.changed() {
                                    save = true;
                                }
                                if dir_resp.lost_focus() {
                                    self.state.rescan_installed(&self.settings.install_dir, &self.settings.bundle_overrides);
                                    self.spawn_icon_load();
                                }
                                if Self::secondary_button(ui, p, "选择文件夹…").clicked() {
                                    self.pick_install_dir();
                                }
                            });
                            ui.add_space(3.0);
                            let (dir_ok, dir_msg) = Self::validate_install_dir(&self.settings.install_dir);
                            ui.label(RichText::new(dir_msg).size(11.5).color(if dir_ok { p.green } else { p.amber }));
                        });

                        Self::settings_row(ui, p, "GitHub Token", true, |ui| {
                            ui.horizontal(|ui| {
                                if Self::styled_text_input(ui, p, &mut self.settings.github_token, input_w, "ghp_xxx / github_pat_xxx", true).changed() {
                                    self.settings.github_token = self.settings.github_token.trim().to_string();
                                    save = true;
                                }
                                if !self.settings.github_token.is_empty() && Self::secondary_button(ui, p, "清除").clicked() {
                                    self.settings.github_token.clear();
                                    save = true;
                                }
                            });
                            ui.add_space(3.0);
                            let (hint, hint_col) = if self.settings.github_token.is_empty() {
                                ("当前为匿名请求（60 次/小时）", p.muted)
                            } else {
                                ("已填入 Token（有效时限额提升至 5000 次/小时）", p.green)
                            };
                            ui.label(RichText::new(hint).size(11.5).color(hint_col));
                            ui.label(RichText::new("仅发往 GitHub REST API 主机，下载安装包时不透传凭据，本地以 0600 权限保存。").size(11.5).color(p.muted));
                        });

                        Self::settings_row(ui, p, "更新", true, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            if Self::toggle_switch(ui, p, &mut self.settings.auto_check, "启动时自动检查应用更新") { save = true; }
                            if Self::toggle_switch(ui, p, &mut self.settings.include_pre, "包含预发布版本 (Beta / RC)") {
                                self.etags.clear();
                                state::save_str_map("etags.json", &self.etags);
                                self.spawn_meta_fetch_all();
                                save = true;
                            }
                            if Self::toggle_switch(ui, p, &mut self.settings.self_auto_update, "启动器自动后台下载更新") { save = true; }
                        });

                        Self::settings_row(ui, p, "网络代理", true, |ui| {
                            ui.label(RichText::new("自动遵循 macOS 系统网络代理设置").size(12.5).color(p.muted));
                        });
                    });

                ui.add_space(16.0);

                // Section 2: Self Update
                ui.label(RichText::new("启动器自更新").size(13.5).strong().color(p.muted));
                ui.add_space(6.0);
                Frame::new().fill(p.surface).corner_radius(CornerRadius::same(14)).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(format!("Gitup Launcher V{}", self_update::current_version())).size(13.5).strong());
                            ui.label(RichText::new(format!("更新来源：{}", self_update::self_repo_slug())).monospace().size(11.5).color(p.muted));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if Self::secondary_button(ui, p, "检查启动器更新").clicked() {
                                self.check_self_update();
                            }
                            self.draw_self_update_pill(ui, p);
                        });
                    });
                });

                ui.add_space(16.0);

                // Section 3: Subscription Reset & Management (Inset Grouped List with icons & badges)
                let list = repos();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("订阅与重置").size(13.5).strong().color(p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if Self::secondary_button(ui, p, "恢复默认仓库").clicked() {
                            self.settings.disabled.clear();
                            self.state.subscribed.fill(true);
                            self.confirm_remove_repo = None;
                            self.spawn_meta_fetch_all();
                            save = true;
                        }
                    });
                });
                ui.add_space(6.0);
                Frame::new().fill(p.surface).corner_radius(CornerRadius::same(14)).stroke(Stroke::new(1.0, p.border)).inner_margin(Margin::same(0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let mut action: Option<(usize, bool)> = None;
                    let mut shown = 0usize;
                    for (i, repo) in list.iter().enumerate() {
                        if !self.state.subscribed[i] {
                            continue;
                        }
                        if shown > 0 {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                            ui.painter().hline((r.left() + 16.0)..=(r.right() - 16.0), r.center().y, Stroke::new(1.0, p.border));
                        }
                        shown += 1;
                        let is_builtin = catalog::is_builtin(repo.slug);
                        ui.push_id(("settings_sub_row", i), |ui| {
                            Frame::new().inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    self.draw_tile(ui, i, 24.0, dark);
                                    ui.label(RichText::new(repo.name).size(13.0).strong().color(p.text));
                                    ui.label(RichText::new(repo.slug).monospace().size(11.5).color(p.muted));
                                    let (tag_txt, tag_bg, tag_fg) = if is_builtin {
                                        ("内置", p.chip, p.muted)
                                    } else {
                                        ("自定义", p.pill_blue_bg, p.pill_blue_fg)
                                    };
                                    Frame::new().fill(tag_bg).corner_radius(CornerRadius::same(255)).inner_margin(Margin::symmetric(7, 1)).show(ui, |ui| {
                                        ui.label(RichText::new(tag_txt).size(10.5).strong().color(tag_fg));
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if self.confirm_remove_repo == Some(i) {
                                            if Self::secondary_button(ui, p, "取消").clicked() {
                                                self.confirm_remove_repo = None;
                                            }
                                            if Self::pill_button(ui, "确认移除", p.danger, Color32::WHITE, 82.0).clicked() {
                                                action = Some((i, false));
                                            }
                                        } else if Self::secondary_button(ui, p, "取消订阅").clicked() {
                                            if is_builtin {
                                                action = Some((i, true));
                                            } else {
                                                self.confirm_remove_repo = Some(i);
                                            }
                                        }
                                    });
                                });
                            });
                        });
                    }
                    if let Some((idx, is_builtin)) = action {
                        self.confirm_remove_repo = None;
                        if is_builtin {
                            self.toggle_subscription(idx);
                        } else {
                            self.remove_repository(idx);
                        }
                    }
                });
            });
        });

        if save {
            state::save_settings(&self.settings);
        }
    }
}
