//! Left navigation sidebar, slim stage top bar, and footer status bar.

use crate::catalog::repos;
use crate::self_update::{self, SelfUpdateState};
use crate::state::{Layout as View, SortBy};
use crate::theme::*;
use crate::version;
use crate::widgets::{line, measure, open_https_url, tinted_button};
use crate::{Filter, Launcher, Page, FOOTER_H, MARGIN, TOPBAR_H};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui};

impl Launcher {
    /// macOS-style left navigation sidebar with smart filters, quick add,
    /// self-update status card, and settings entry.
    pub(crate) fn sidebar(&mut self, ui: &mut Ui, rect: Rect, p: &Palette) {
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0, p.sidebar);
        painter.vline(rect.max.x - 0.5, rect.min.y..=rect.max.y, line(p.border));

        let pad = 12.0;
        let inner_l = rect.min.x + pad;
        let inner_r = rect.max.x - pad;
        let inner_w = (inner_r - inner_l).max(60.0);

        // Brand row below traffic lights (traffic lights sit in top ~38px).
        let brand_y = rect.min.y + 52.0;
        let mark_r = Rect::from_min_size(pos2(inner_l + 4.0, brand_y - 13.0), vec2(26.0, 26.0));
        painter.rect_filled(mark_r, radius(7), p.text);
        draw_g_mark(
            &painter,
            Rect::from_center_size(mark_r.center(), vec2(13.0, 12.0)),
            p.bg,
        );
        painter.text(
            pos2(mark_r.max.x + 9.0, brand_y),
            Align2::LEFT_CENTER,
            "Gitup Launcher",
            display(14.5),
            p.text,
        );
        painter.text(
            pos2(inner_r - 4.0, brand_y + 0.5),
            Align2::RIGHT_CENTER,
            format!("v{}", self_update::current_version()),
            label(10.0),
            p.faint,
        );

        // Group heading
        let mut y = brand_y + 34.0;
        painter.text(
            pos2(inner_l + 8.0, y),
            Align2::LEFT_CENTER,
            "应用库",
            label(11.0),
            p.faint,
        );
        y += 14.0;

        // Live counts
        let total_sub = (0..repos().len())
            .filter(|&i| self.state.subscribed[i])
            .count();
        let total_inst = (0..repos().len())
            .filter(|&i| self.state.subscribed[i] && self.state.is_installed(i))
            .count();
        let total_upd = (0..repos().len())
            .filter(|&i| self.state.subscribed[i] && self.state.has_update(i))
            .count();
        let total_miss = total_sub.saturating_sub(total_inst);

        let nav_items = [
            (Filter::All, "全部应用", total_sub, 0u8),
            (Filter::Installed, "已安装", total_inst, 1u8),
            (Filter::Updatable, "可更新", total_upd, 2u8),
            (Filter::Missing, "未安装", total_miss, 3u8),
        ];

        for (kind, caption, count, icon_kind) in nav_items {
            let row = Rect::from_min_size(pos2(inner_l, y), vec2(inner_w, 34.0));
            let active = self.page == Page::Grid && self.filter == kind;
            let resp = ui.interact(
                row,
                ui.scope_id().with(("side-nav", kind as u8)),
                Sense::click(),
            );
            let hovered = resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if active {
                draw_card_shadow(&painter, row, 8, p);
                painter.rect_filled(row, radius(8), p.card);
                painter.rect_stroke(row, radius(8), line(p.border), StrokeKind::Middle);
            } else if hovered {
                painter.rect_filled(row, radius(8), p.surface);
            }

            let icon_color = if active {
                p.text
            } else if kind == Filter::Updatable && count > 0 {
                p.amber
            } else if hovered {
                p.text
            } else {
                p.muted
            };
            let icon_rect = Rect::from_center_size(pos2(row.min.x + 17.0, row.center().y), vec2(15.0, 15.0));
            match icon_kind {
                0 => grid_icon(&painter, icon_rect, icon_color),
                1 => check_circle_icon(&painter, icon_rect, icon_color),
                2 => update_arrow_icon(&painter, icon_rect, icon_color),
                _ => download_arrow_icon(&painter, icon_rect, icon_color),
            }
            painter.text(
                pos2(row.min.x + 33.0, row.center().y),
                Align2::LEFT_CENTER,
                caption,
                text(13.0),
                if active || hovered { p.text } else { p.muted },
            );

            // Right-aligned numeric count pill
            let cnt_str = count.to_string();
            let cw = measure(ui, &cnt_str, label(10.5)).max(12.0) + 12.0;
            let pill = Rect::from_min_max(
                pos2(row.max.x - 8.0 - cw, row.center().y - 9.0),
                pos2(row.max.x - 8.0, row.center().y + 9.0),
            );
            let (pill_bg, pill_fg) = if kind == Filter::Updatable && count > 0 {
                (
                    Color32::from_rgba_unmultiplied(p.amber.r(), p.amber.g(), p.amber.b(), 32),
                    p.amber,
                )
            } else if kind == Filter::Installed && count > 0 {
                (
                    Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 26),
                    p.green,
                )
            } else {
                (p.surface, p.muted)
            };
            painter.rect_filled(pill, radius(9), pill_bg);
            painter.text(pill.center(), Align2::CENTER_CENTER, cnt_str, label(10.5), pill_fg);

            if resp.clicked() {
                self.page = Page::Grid;
                self.filter = kind;
                self.state.scroll = 0.0;
                self.menu_for = None;
                self.sort_open = false;
            }
            y += 38.0;
        }

        // ------------------------------------------ Bottom pinned utility dock
        let mut by = rect.max.y - 12.0;

        // Settings button at the very bottom
        let settings_row = Rect::from_min_max(pos2(inner_l, by - 34.0), pos2(inner_r, by));
        let settings_active = self.page == Page::Settings;
        let s_resp = ui.interact(
            settings_row,
            ui.scope_id().with("side-settings"),
            Sense::click(),
        );
        if s_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if settings_active {
            draw_card_shadow(&painter, settings_row, 8, p);
            painter.rect_filled(settings_row, radius(8), p.card);
            painter.rect_stroke(settings_row, radius(8), line(p.border), StrokeKind::Middle);
        } else if s_resp.hovered() {
            painter.rect_filled(settings_row, radius(8), p.surface);
        }
        let s_icon = Rect::from_center_size(
            pos2(settings_row.min.x + 17.0, settings_row.center().y),
            vec2(17.0, 17.0),
        );
        gear_icon(
            &painter,
            s_icon,
            if settings_active || s_resp.hovered() {
                p.text
            } else {
                p.muted
            },
        );
        if matches!(
            self.self_update,
            SelfUpdateState::Available(_) | SelfUpdateState::Ready { .. }
        ) {
            painter.circle_filled(
                pos2(s_icon.max.x - 1.0, s_icon.min.y + 2.0),
                3.0,
                p.amber,
            );
        }
        painter.text(
            pos2(settings_row.min.x + 33.0, settings_row.center().y),
            Align2::LEFT_CENTER,
            "偏好设置",
            text(13.0),
            if settings_active || s_resp.hovered() {
                p.text
            } else {
                p.muted
            },
        );
        painter.text(
            pos2(settings_row.max.x - 10.0, settings_row.center().y),
            Align2::RIGHT_CENTER,
            "⌘,",
            label(10.5),
            p.faint,
        );
        if s_resp.clicked() {
            self.page = Page::Settings;
            self.settings_scroll = 0.0;
            self.menu_for = None;
            self.sort_open = false;
        }
        by = settings_row.min.y - 10.0;

        // Divider above settings
        painter.hline(inner_l..=inner_r, by, line(p.border));
        by -= 10.0;

        // Optional launcher self-update card above the divider
        let self_card_info: Option<(String, String, Color32, u8)> = match &self.self_update {
            SelfUpdateState::Ready { version, .. } => Some((
                format!("V{} 已就绪", version.to_uppercase()),
                "点击重启更新启动器".to_string(),
                p.green,
                2,
            )),
            SelfUpdateState::Available(rel) => Some((
                format!("发现新版 V{}", version::clean_tag(&rel.tag).to_uppercase()),
                "点击下载启动器更新".to_string(),
                p.amber,
                1,
            )),
            SelfUpdateState::Downloading { .. } => {
                let pct = self.self_update.progress_pct().unwrap_or(0);
                Some((
                    format!("启动器更新中 {pct}%"),
                    "后台正在下载安装包…".to_string(),
                    p.accent,
                    0,
                ))
            }
            SelfUpdateState::Staging => Some((
                "正在准备更新…".to_string(),
                "校验签名并解包中".to_string(),
                p.accent,
                0,
            )),
            _ => None,
        };
        if let Some((title, sub, accent_c, action)) = self_card_info {
            let card_r = Rect::from_min_max(pos2(inner_l, by - 46.0), pos2(inner_r, by));
            let hit = ui.interact(card_r, ui.scope_id().with("side-self-upd"), Sense::click());
            if hit.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            painter.rect_filled(
                card_r,
                radius(9),
                Color32::from_rgba_unmultiplied(
                    accent_c.r(),
                    accent_c.g(),
                    accent_c.b(),
                    if hit.hovered() { 40 } else { 24 },
                ),
            );
            painter.rect_stroke(
                card_r,
                radius(9),
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(accent_c.r(), accent_c.g(), accent_c.b(), 100),
                ),
                StrokeKind::Middle,
            );
            painter.circle_filled(pos2(card_r.min.x + 12.0, card_r.min.y + 15.0), 3.0, accent_c);
            painter.text(
                pos2(card_r.min.x + 21.0, card_r.min.y + 15.0),
                Align2::LEFT_CENTER,
                title,
                text(12.0),
                accent_c,
            );
            painter.text(
                pos2(card_r.min.x + 12.0, card_r.min.y + 33.0),
                Align2::LEFT_CENTER,
                sub,
                text(11.0),
                p.muted,
            );
            if hit.clicked() {
                match action {
                    2 => self.apply_self_update_and_relaunch(),
                    1 => self.start_self_update_download(),
                    _ => self.page = Page::Settings,
                }
            }
            by = card_r.min.y - 10.0;
        }

        // Full-width "＋ 添加订阅" primary-tinted button
        let add_r = Rect::from_min_max(pos2(inner_l, by - 34.0), pos2(inner_r, by));
        if tinted_button(
            ui,
            &painter,
            add_r,
            ui.scope_id().with("side-add"),
            "＋ 添加订阅",
            13.0,
            rect,
            p,
        ) {
            self.open_batch();
        }
    }

    /// Slim top bar spanning the right-hand main stage.
    pub(crate) fn top_bar(&mut self, ui: &mut Ui, rect: Rect, p: &Palette) {
        let bar = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + TOPBAR_H));
        ui.painter().rect_filled(bar, 0, p.bg);
        ui.painter()
            .hline(bar.min.x..=bar.max.x - 0.5, bar.max.y, line(p.border));

        let mid = bar.center().y;

        let left = bar.min.x + MARGIN;
        let right = bar.max.x - MARGIN;
        let grid_controls_left = right - (64.0 + 8.0 + 64.0 + 8.0 + 118.0 + 8.0 + 200.0);

        // Double-click empty header zooms window without interfering with right controls/search.
        let zoom_rect = match self.page {
            Page::Grid => Rect::from_min_max(bar.min, pos2(grid_controls_left - 8.0, bar.max.y)),
            Page::Settings | Page::Detail(_) => Rect::from_min_max(
                pos2(left + 72.0, bar.min.y),
                pos2(bar.max.x - 128.0, bar.max.y),
            ),
        };
        if zoom_rect.is_positive() {
            let zoom_hit = ui.interact(zoom_rect, egui::Id::unique("topbar-zoom"), Sense::click());
            if zoom_hit.double_clicked() {
                let zoomed = self.window_zoomed;
                self.window_zoomed = !zoomed;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Maximized(!zoomed));
            }
        }

        match self.page {
            Page::Grid => {
                let heading = match self.filter {
                    Filter::All => "全部应用",
                    Filter::Installed => "已安装",
                    Filter::Updatable => "可更新",
                    Filter::Missing => "未安装",
                };
                ui.painter().text(
                    pos2(left, mid),
                    Align2::LEFT_CENTER,
                    heading,
                    display(16.5),
                    p.text,
                );
                let hw = measure(ui, heading, display(16.5));
                let sub_x = left + hw + 10.0;
                let sub_room = grid_controls_left - 14.0 - sub_x;
                if sub_room > 44.0 {
                    let total_sub = (0..repos().len())
                        .filter(|&i| self.state.subscribed[i])
                        .count();
                    let total_upd = (0..repos().len())
                        .filter(|&i| self.state.subscribed[i] && self.state.has_update(i))
                        .count();
                    let sub = if total_upd > 0 {
                        format!("{total_sub} 个订阅 · {total_upd} 个可更新")
                    } else {
                        format!("{total_sub} 个订阅")
                    };
                    let shown_sub = crate::widgets::fit_text(ui, &sub, text(12.0), sub_room);
                    ui.painter().text(
                        pos2(sub_x, mid + 0.5),
                        Align2::LEFT_CENTER,
                        shown_sub,
                        text(12.0),
                        p.faint,
                    );
                }

                // Clean 4-control cluster anchored to right edge:
                // [Search] [Sort] [Refresh] [Grid/List Toggle]
                let ctl_h = 30.0;
                let top = mid - ctl_h * 0.5;
                let bottom = top + ctl_h;

                // 1. View switch
                let toggle_w = 64.0;
                let toggle = Rect::from_min_max(pos2(right - toggle_w, top), pos2(right, bottom));
                let grid_rect = Rect::from_min_max(toggle.min, pos2(toggle.center().x, toggle.max.y));
                let list_rect = Rect::from_min_max(pos2(toggle.center().x, toggle.min.y), toggle.max);
                ui.painter().rect_filled(toggle, radius(7), p.search_fill);
                let hot = match self.state.layout {
                    View::Grid => grid_rect,
                    View::List => list_rect,
                };
                ui.painter().rect_filled(hot.shrink(2.0), radius(5), p.text);
                let resp = ui.interact(toggle, ui.scope_id().with("toggle"), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    ui.painter().rect_stroke(
                        toggle,
                        radius(7),
                        Stroke::new(1.2, p.accent),
                        StrokeKind::Middle,
                    );
                }
                grid_icon(
                    ui.painter(),
                    Rect::from_center_size(grid_rect.center(), vec2(15.0, 15.0)),
                    if self.state.layout == View::Grid {
                        p.bg
                    } else {
                        p.muted
                    },
                );
                list_icon(
                    ui.painter(),
                    Rect::from_center_size(list_rect.center(), vec2(15.0, 15.0)),
                    if self.state.layout == View::List {
                        p.bg
                    } else {
                        p.muted
                    },
                );
                if resp.clicked() {
                    self.state.layout = match self.state.layout {
                        View::Grid => View::List,
                        View::List => View::Grid,
                    };
                }

                // 2. Refresh button (borderless soft fill)
                let ref_w = 64.0;
                let ref_rect = Rect::from_min_max(
                    pos2(toggle.min.x - 8.0 - ref_w, top),
                    pos2(toggle.min.x - 8.0, bottom),
                );
                let ref_resp =
                    ui.interact(ref_rect, ui.scope_id().with("check-updates"), Sense::click());
                let ref_over = ref_resp.hovered();
                if ref_over {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    ref_rect,
                    radius(7),
                    if ref_over { p.surface } else { p.search_fill },
                );
                if ref_over {
                    ui.painter().rect_stroke(
                        ref_rect,
                        radius(7),
                        Stroke::new(1.2, p.accent),
                        StrokeKind::Middle,
                    );
                }
                let ref_ink = if ref_over { p.accent } else { p.muted };
                refresh_icon(
                    ui.painter(),
                    Rect::from_center_size(pos2(ref_rect.min.x + 16.0, mid), vec2(13.0, 13.0)),
                    ref_ink,
                );
                ui.painter().text(
                    pos2(ref_rect.min.x + 28.0, mid),
                    Align2::LEFT_CENTER,
                    "刷新",
                    text(12.5),
                    if ref_over { p.accent } else { p.text },
                );
                if ref_resp.clicked() {
                    self.spawn_meta_fetch_all();
                }

                // 3. Sort dropdown trigger
                let sort_w = 118.0;
                let sort_rect = Rect::from_min_max(
                    pos2(ref_rect.min.x - 8.0 - sort_w, top),
                    pos2(ref_rect.min.x - 8.0, bottom),
                );
                let resp_sort = ui.interact(sort_rect, ui.scope_id().with("sort"), Sense::click());
                if resp_sort.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    sort_rect,
                    radius(7),
                    if resp_sort.hovered() || self.sort_open {
                        p.surface
                    } else {
                        p.search_fill
                    },
                );
                if resp_sort.hovered() || self.sort_open {
                    ui.painter().rect_stroke(
                        sort_rect,
                        radius(7),
                        Stroke::new(1.2, p.accent),
                        StrokeKind::Middle,
                    );
                }
                let sort_name = match self.state.sort {
                    SortBy::Name => "名称 (A-Z)",
                    SortBy::Updated => "最后更新",
                };
                ui.painter().text(
                    pos2(sort_rect.min.x + 10.0, mid),
                    Align2::LEFT_CENTER,
                    sort_name,
                    text(12.5),
                    p.text,
                );
                caret_down(
                    ui.painter(),
                    Rect::from_center_size(pos2(sort_rect.max.x - 13.0, mid), vec2(9.0, 9.0)),
                    p.muted,
                );
                if resp_sort.clicked() {
                    self.sort_open = !self.sort_open;
                    self.menu_for = None;
                }
                if self.sort_open {
                    self.pending_sort = Some(sort_rect);
                }

                // 4. Search box with magnifying glass + ⌘F hint
                let search_w = 200.0;
                let search_rect = Rect::from_min_max(
                    pos2(sort_rect.min.x - 8.0 - search_w, top),
                    pos2(sort_rect.min.x - 8.0, bottom),
                );
                self.search_rect = search_rect;
                let search_id = egui::Id::unique("toolbar-search");
                let search_focused = ui.memory(|m| m.has_focus(search_id));
                ui.painter().rect_filled(search_rect, radius(7), p.search_fill);
                ui.painter().rect_stroke(
                    search_rect,
                    radius(7),
                    if search_focused {
                        Stroke::new(1.5, p.accent)
                    } else {
                        line(p.border)
                    },
                    StrokeKind::Middle,
                );
                search_icon(
                    ui.painter(),
                    Rect::from_center_size(pos2(search_rect.min.x + 15.0, mid), vec2(13.0, 13.0)),
                    if search_focused { p.accent } else { p.faint },
                );
                if self.search.is_empty() {
                    ui.painter().text(
                        pos2(search_rect.min.x + 28.0, mid),
                        Align2::LEFT_CENTER,
                        "搜索应用…",
                        text(12.5),
                        p.faint,
                    );
                    if !search_focused {
                        ui.painter().text(
                            pos2(search_rect.max.x - 10.0, mid),
                            Align2::RIGHT_CENTER,
                            "⌘F",
                            label(10.0),
                            p.faint,
                        );
                    }
                }
                let clear_space = if self.search.is_empty() { 26.0 } else { 24.0 };
                let edit = TextEdit::singleline(&mut self.search)
                    .id(search_id)
                    .text_color(p.text)
                    .frame(egui::Frame::NONE)
                    .desired_width((search_rect.width() - 28.0 - clear_space).max(40.0));
                let mut child = ui.new_child(
                    egui::UiBuilder::new().max_rect(Rect::from_min_max(
                        pos2(search_rect.min.x + 26.0, mid - 9.0),
                        pos2(search_rect.max.x - clear_space, mid + 9.0),
                    )),
                );
                child.add(edit);
                if !self.search.is_empty() {
                    let clr = Rect::from_center_size(
                        pos2(search_rect.max.x - 13.0, mid),
                        vec2(16.0, 16.0),
                    );
                    let clr_hit =
                        ui.interact(clr, ui.scope_id().with("search-clear"), Sense::click());
                    if clr_hit.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let st = Stroke::new(1.3, if clr_hit.hovered() { p.text } else { p.muted });
                    let c = clr.center();
                    ui.painter()
                        .line_segment([pos2(c.x - 3.5, c.y - 3.5), pos2(c.x + 3.5, c.y + 3.5)], st);
                    ui.painter()
                        .line_segment([pos2(c.x + 3.5, c.y - 3.5), pos2(c.x - 3.5, c.y + 3.5)], st);
                    if clr_hit.clicked() {
                        self.search.clear();
                        self.state.scroll = 0.0;
                    }
                }
            }
            Page::Settings | Page::Detail(_) => {
                let back_r = Rect::from_min_size(pos2(left - 6.0, mid - 14.0), vec2(66.0, 28.0));
                let back_hit =
                    ui.interact(back_r, ui.scope_id().with("topbar-back"), Sense::click());
                if back_hit.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    ui.painter().rect_filled(back_r, radius(6), p.surface);
                }
                let ink = if back_hit.hovered() { p.text } else { p.muted };
                chevron_left(
                    ui.painter(),
                    Rect::from_center_size(pos2(back_r.min.x + 14.0, mid), vec2(12.0, 12.0)),
                    ink,
                );
                ui.painter().text(
                    pos2(back_r.min.x + 25.0, mid),
                    Align2::LEFT_CENTER,
                    "返回",
                    text(13.0),
                    ink,
                );
                if back_hit.clicked() {
                    self.page = Page::Grid;
                    self.menu_for = None;
                    self.sort_open = false;
                }
                ui.painter().vline(
                    back_r.max.x + 8.0,
                    (mid - 7.0)..=(mid + 7.0),
                    line(p.border),
                );
                match self.page {
                    Page::Settings => {
                        ui.painter().text(
                            pos2(back_r.max.x + 18.0, mid),
                            Align2::LEFT_CENTER,
                            "偏好设置",
                            display(15.5),
                            p.text,
                        );
                        self.draw_close_button(ui, bar, mid, p);
                    }
                    Page::Detail(idx) => {
                        let name = repos()[idx].name;
                        ui.painter().text(
                            pos2(back_r.max.x + 18.0, mid),
                            Align2::LEFT_CENTER,
                            name,
                            display(15.5),
                            p.text,
                        );
                        let nw = measure(ui, name, display(15.5));
                        ui.painter().text(
                            pos2(back_r.max.x + 28.0 + nw, mid + 0.5),
                            Align2::LEFT_CENTER,
                            repos()[idx].slug,
                            label(11.5),
                            p.faint,
                        );
                        self.draw_detail_nav(ui, bar, mid, idx, p);
                    }
                    Page::Grid => {}
                }
            }
        }
    }

    pub(crate) fn footer(&mut self, ui: &mut Ui, rect: Rect, p: &Palette) {
        let bar = Rect::from_min_max(
            pos2(rect.min.x, rect.max.y - FOOTER_H),
            pos2(rect.max.x, rect.max.y),
        );
        ui.painter()
            .hline(bar.min.x..=bar.max.x - 0.5, bar.min.y, line(p.border));
        let status = &self.state.status;
        let dot_color = if status.contains("失败") || status.contains("无法") || status.contains("错误") {
            p.danger
        } else if status.contains("可更新") || status.contains("旧") || status.contains("未找到") {
            p.amber
        } else if status.contains("正在") || status.contains("下载") || status.contains("检查") {
            p.accent
        } else if status.contains("最新")
            || status.contains("完成")
            || status.contains("已打开")
            || status.contains("已添加")
            || status.contains("已卸载")
            || status.contains("已复制")
            || status.contains("就绪")
        {
            p.green
        } else {
            p.faint
        };
        ui.painter()
            .circle_filled(pos2(bar.min.x + 22.0, bar.center().y), 3.2, dot_color);
        ui.painter().text(
            pos2(bar.min.x + 33.0, bar.center().y),
            Align2::LEFT_CENTER,
            status.clone(),
            text(12.5),
            p.muted,
        );

        let url = "https://github.com/zdx8";
        let caption = "GITHUB";
        let w = measure(ui, caption, label(11.0)) + 34.0;
        let link = Rect::from_min_max(
            pos2(bar.max.x - 20.0 - w, bar.center().y - 10.0),
            pos2(bar.max.x - 20.0, bar.center().y + 10.0),
        );
        let hovered = link.contains(ui.input(|i| i.pointer.hover_pos().unwrap_or_default()));
        ui.painter().text(
            pos2(link.min.x, link.center().y),
            Align2::LEFT_CENTER,
            caption,
            label(11.0),
            if hovered { p.accent } else { p.faint },
        );
        arrow_out(
            ui.painter(),
            Rect::from_center_size(pos2(link.max.x - 8.0, link.center().y), vec2(11.0, 11.0)),
            if hovered { p.accent } else { p.faint },
        );
        let resp = ui.interact(link, egui::Id::unique("footer-github"), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            let _ = open_https_url(url);
            self.state.status = "已在浏览器打开项目地址".to_string();
        }
    }
}
