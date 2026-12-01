//! Per-app detail page with hero header, 4 release metric cards, and an
//! asymmetric 2-column split (changelog on the left, feature stack on the right).

use crate::catalog::{self, repos};
use crate::github;
use crate::state::{FetchState, JobPhase};
use crate::theme::*;
use crate::version;
use crate::widgets::{action_button, fit_text, line, measure, open_https_url, primary_button, tinted_button};
use crate::{Launcher, Page, DETAIL_MARGIN, RIGHT_GUTTER};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui};

impl Launcher {
    /// Leave whatever pop-ups are open and show an app's page.
    pub(crate) fn open_page(&mut self, idx: usize) {
        self.page = Page::Detail(idx);
        self.detail_scroll = 0.0;
        self.detail_expanded = false;
        self.menu_for = None;
        self.sort_open = false;
    }

    /// The detail page's navigation cluster: back, forward and close.
    pub(crate) fn draw_detail_nav(&mut self, ui: &mut Ui, rect: Rect, mid: f32, idx: usize, p: &Palette) {
        let _ = idx;
        let nav_end = rect.max.x - 18.0;
        let size = 28.0;
        let step = size + 8.0;
        let close_x = nav_end - size;
        for (which, x) in [
            (2, close_x),
            (1, close_x - step),
            (0, close_x - 2.0 * step),
        ] {
            self.draw_nav_cell(ui, which, x, mid, p, size);
        }
    }

    /// One square cell of the navigation cluster: an outline, a hover
    /// fill, and a click. `which` says 0 back, 1 forward, 2 close.
    pub(crate) fn draw_nav_cell(&mut self, ui: &mut Ui, which: usize, x: f32, mid: f32, p: &Palette, size: f32) {
        let r = Rect::from_min_size(pos2(x, mid - size * 0.5), vec2(size, size));
        let resp = ui.interact(r, ui.scope_id().with(("nav", which)), Sense::click());
        let hovered = resp.hovered();
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter().rect_filled(r, radius(6), p.surface);
        }
        ui.painter().rect_stroke(
            r,
            radius(6),
            if hovered {
                Stroke::new(1.2, p.accent)
            } else {
                line(p.border)
            },
            StrokeKind::Middle,
        );
        let c = r.center();
        let s = Stroke::new(1.5, if hovered { p.text } else { p.muted });
        match which {
            0 => {
                let a = egui::pos2(c.x - 2.5, c.y - 5.0);
                let b = egui::pos2(c.x - 6.5, c.y);
                let d = egui::pos2(c.x - 2.5, c.y + 5.0);
                ui.painter().add(egui::Shape::line(vec![a, b, d], s));
            }
            1 => {
                let a = egui::pos2(c.x + 2.5, c.y - 5.0);
                let b = egui::pos2(c.x + 6.5, c.y);
                let d = egui::pos2(c.x + 2.5, c.y + 5.0);
                ui.painter().add(egui::Shape::line(vec![a, b, d], s));
            }
            _ => {
                ui.painter().line_segment(
                    [egui::pos2(c.x - 4.5, c.y - 4.5), egui::pos2(c.x + 4.5, c.y + 4.5)],
                    s,
                );
                ui.painter().line_segment(
                    [egui::pos2(c.x + 4.5, c.y - 4.5), egui::pos2(c.x - 4.5, c.y + 4.5)],
                    s,
                );
            }
        }
        if resp.clicked() {
            if let Page::Detail(idx) = self.page {
                match which {
                    0 => self.step_page(idx, false),
                    1 => self.step_page(idx, true),
                    _ => self.page = Page::Grid,
                }
            } else if which == 2 {
                self.page = Page::Grid;
            }
        }
    }

    /// The app before or after this one in the order the grid shows them.
    pub(crate) fn step_page(&mut self, from: usize, forward: bool) {
        let list = self.visible();
        if list.is_empty() {
            self.page = Page::Grid;
            return;
        }
        let next = match list.iter().position(|&i| i == from) {
            Some(at) if forward => list[(at + 1) % list.len()],
            Some(at) => list[(at + list.len() - 1) % list.len()],
            None => list[0],
        };
        self.open_page(next);
    }

    /// The settings page's close cell, at the far right of its header.
    pub(crate) fn draw_close_button(&mut self, ui: &mut Ui, rect: Rect, mid: f32, p: &Palette) {
        let nav_end = rect.max.x - 18.0;
        self.draw_nav_cell(ui, 2, nav_end - 28.0, mid, p, 28.0);
    }

    /// The notes of the newest release: its page on GitHub.
    pub(crate) fn open_notes(&mut self, idx: usize) {
        let url = match self.state.release(idx) {
            Some(rel) if rel.html_url.starts_with("https://") => rel.html_url.clone(),
            _ => format!("https://github.com/{}/releases", repos()[idx].slug),
        };
        let _ = open_https_url(&url);
        self.state.status = format!("已在浏览器打开 {} 的更新说明", repos()[idx].name);
    }

    /// One app's detail view, laid out twice (measure pass + draw pass).
    pub(crate) fn detail(&mut self, ui: &mut Ui, band: Rect, idx: usize, p: &Palette) {
        let content_h = self.detail_pass(ui, band, idx, p, false);
        self.detail_scroll = self.apply_wheel(ui, band, content_h, self.detail_scroll);
        self.detail_pass(ui, band, idx, p, true);
        self.detail_scroll =
            self.scrollbar(ui, band, content_h, self.detail_scroll, "detail", p);
    }

    /// Two-pass layout: Hero card -> 4 release metric cards -> asymmetric 2-column
    /// split (left: release changelog, right: feature stack).
    pub(crate) fn detail_pass(
        &mut self,
        ui: &mut Ui,
        band: Rect,
        idx: usize,
        p: &Palette,
        draw: bool,
    ) -> f32 {
        let app = &repos()[idx];
        let painter = ui.painter().with_clip_rect(band);
        let w = (band.width() - DETAIL_MARGIN - RIGHT_GUTTER).max(360.0);
        let left = band.min.x + DETAIL_MARGIN;
        let scroll = self.detail_scroll;
        let at = |cy: f32| band.min.y + cy - scroll;
        let (phase, progress) = self
            .state
            .repos[idx]
            .job
            .as_ref()
            .map(|j| (j.phase, j.progress))
            .unwrap_or((JobPhase::Downloading, 0.0));
        let busy = self.state.busy(idx);
        let installed = self.state.is_installed(idx);
        let has_update = self.state.has_update(idx);

        enum Rel {
            Pending,
            Failed(String),
            Here {
                version: String,
                date: String,
                size: String,
                platform: String,
                changes: Vec<String>,
                url: String,
            },
        }
        let rel = match &self.state.repos[idx].fetch {
            FetchState::Pending => Rel::Pending,
            FetchState::Done(Err(e)) => Rel::Failed(e.clone()),
            FetchState::Done(Ok(r)) => Rel::Here {
                version: version::clean_tag(&r.tag).to_uppercase(),
                date: version::fmt_date(&r.published),
                size: r
                    .asset
                    .as_ref()
                    .map(|a| format!("{:.1} MB", a.size as f32 / 1_048_576.0))
                    .unwrap_or_else(|| "—".to_string()),
                platform: match r.asset.as_ref().map(|a| a.name.to_lowercase()) {
                    Some(n) if n.contains("universal") => "macOS 通用".to_string(),
                    Some(n) if n.contains("arm64") => "macOS arm64".to_string(),
                    _ => "macOS".to_string(),
                },
                changes: github::changelog_lines(&r.body),
                url: r.html_url.clone(),
            },
        };

        // ---------------------------------------------------------- 1. Hero card
        let hero_top = 18.0;
        let hero_h = 166.0;
        let hero_pad = 22.0;
        let hero_rect = Rect::from_min_size(pos2(left, at(hero_top)), vec2(w, hero_h));
        if draw {
            draw_card_shadow(&painter, hero_rect, 12, p);
            painter.rect_filled(hero_rect, radius(12), p.card);
            let hero_border = if has_update {
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(p.amber.r(), p.amber.g(), p.amber.b(), 140),
                )
            } else {
                line(p.border)
            };
            painter.rect_stroke(hero_rect, radius(12), hero_border, StrokeKind::Middle);
        }

        let inner_left = left + hero_pad;
        let inner_right = left + w - hero_pad;
        let icon = Rect::from_min_size(pos2(inner_left, at(hero_top + 22.0)), vec2(72.0, 72.0));
        let text_x = inner_left + 88.0;
        let (pill_text, pill_color, pill_dot) = match &rel {
            Rel::Here { version, date, .. } => {
                if has_update {
                    let msg = match &self.state.repos[idx].installed {
                        Some(cur) => format!("V{} → V{version} · 可更新", cur.to_uppercase()),
                        None => format!("V{version} · 可更新"),
                    };
                    (msg, p.amber, true)
                } else if installed {
                    (format!("已安装 · V{version} · {date}"), p.green, true)
                } else {
                    (format!("最新版本 V{version} · {date}"), p.accent, false)
                }
            }
            Rel::Pending => ("正在获取版本…".to_string(), p.muted, false),
            Rel::Failed(_) => match &self.state.repos[idx].installed {
                Some(v) => (format!("已安装 · V{}", v.to_uppercase()), p.green, true),
                None => ("版本未知".to_string(), p.muted, false),
            },
        };
        let subtitle = if catalog::is_builtin(app.slug) {
            app.tagline.to_string()
        } else {
            let desc = self.summary_text(idx);
            if desc != app.slug {
                desc
            } else {
                app.tagline.to_string()
            }
        };
        if draw {
            self.draw_tile(&painter, icon, idx, 16);
            painter.text(
                pos2(text_x, at(hero_top + 38.0)),
                Align2::LEFT_CENTER,
                app.name,
                display(26.0),
                p.text,
            );
            let sub_max_w = (inner_right - 200.0 - text_x).max(120.0);
            let shown_sub = fit_text(ui, &subtitle, text(13.5), sub_max_w);
            painter.text(
                pos2(text_x, at(hero_top + 66.0)),
                Align2::LEFT_CENTER,
                shown_sub,
                text(13.5),
                p.muted,
            );
            let dot_pad = if pill_dot { 14.0 } else { 0.0 };
            let pw = measure(ui, &pill_text, label(11.5)) + 18.0 + dot_pad;
            let pill = Rect::from_min_size(pos2(text_x, at(hero_top + 82.0)), vec2(pw, 22.0));
            painter.rect_filled(
                pill,
                radius(11),
                Color32::from_rgba_unmultiplied(pill_color.r(), pill_color.g(), pill_color.b(), 26),
            );
            painter.rect_stroke(
                pill,
                radius(11),
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(
                        pill_color.r(),
                        pill_color.g(),
                        pill_color.b(),
                        90,
                    ),
                ),
                StrokeKind::Middle,
            );
            if pill_dot {
                painter.circle_filled(pos2(pill.min.x + 11.0, pill.center().y), 3.0, pill_color);
            }
            painter.text(
                pos2(pill.min.x + 9.0 + dot_pad, pill.center().y),
                Align2::LEFT_CENTER,
                &pill_text,
                label(11.5),
                pill_color,
            );
        }

        // Action cluster at right of hero card
        let more_w = 36.0;
        let more_rect = Rect::from_min_max(
            pos2(inner_right - more_w, at(hero_top + 24.0)),
            pos2(inner_right, at(hero_top + 60.0)),
        );
        let main_rect = Rect::from_min_max(
            pos2(more_rect.min.x - 8.0 - 142.0, at(hero_top + 24.0)),
            pos2(more_rect.min.x - 8.0, at(hero_top + 60.0)),
        );
        if draw {
            let label_text = self.button_label(idx);
            let update_waiting = has_update && installed && !busy;
            let install_waiting = !installed && !busy;
            let pressed = if update_waiting {
                primary_button(
                    ui,
                    &painter,
                    main_rect,
                    egui::Id::unique(("dopen", app.id)),
                    &label_text,
                    14.0,
                    band,
                    p,
                )
            } else if install_waiting {
                tinted_button(
                    ui,
                    &painter,
                    main_rect,
                    egui::Id::unique(("dopen", app.id)),
                    &label_text,
                    14.0,
                    band,
                    p,
                )
            } else {
                action_button(
                    ui,
                    &painter,
                    main_rect,
                    egui::Id::unique(("dopen", app.id)),
                    &label_text,
                    14.0,
                    band,
                    p,
                )
            };
            if pressed {
                self.act(idx);
            }
            if busy && phase == JobPhase::Downloading {
                let btn_hovered = ui
                    .input(|i| i.pointer.hover_pos())
                    .is_some_and(|pos| main_rect.intersect(band).contains(pos));
                if btn_hovered {
                    painter.rect_filled(
                        main_rect,
                        radius(6),
                        Color32::from_rgba_unmultiplied(
                            p.danger.r(),
                            p.danger.g(),
                            p.danger.b(),
                            36,
                        ),
                    );
                    painter.rect_stroke(
                        main_rect,
                        radius(6),
                        Stroke::new(1.2, p.danger),
                        StrokeKind::Middle,
                    );
                    painter.text(
                        main_rect.center(),
                        Align2::CENTER_CENTER,
                        "取消下载",
                        text(14.0),
                        p.danger,
                    );
                } else if progress > 0.0 {
                    let filled = Rect::from_min_max(
                        main_rect.min,
                        pos2(main_rect.min.x + main_rect.width() * progress, main_rect.max.y),
                    );
                    painter.rect_filled(
                        filled,
                        radius(6),
                        Color32::from_rgba_unmultiplied(
                            p.accent.r(),
                            p.accent.g(),
                            p.accent.b(),
                            48,
                        ),
                    );
                    painter.rect_stroke(
                        main_rect,
                        radius(6),
                        Stroke::new(1.2, p.accent),
                        StrokeKind::Middle,
                    );
                    painter.text(
                        main_rect.center(),
                        Align2::CENTER_CENTER,
                        label_text,
                        text(14.0),
                        p.text,
                    );
                }
            }
            if action_button(
                ui,
                &painter,
                more_rect,
                egui::Id::unique(("dmore", app.id)),
                "…",
                13.0,
                band,
                p,
            ) {
                self.menu_for = if self.menu_for == Some(idx) {
                    None
                } else {
                    Some(idx)
                };
                self.sort_open = false;
            }
            if self.menu_for == Some(idx) {
                self.pending_menu = Some((more_rect, idx));
            }
        }

        // External link pills inside hero footer
        let mut links: Vec<(&str, String)> = Vec::new();
        if let Some(site) = app.website {
            links.push(("官方网站", site.to_string()));
        }
        links.push(("GitHub 仓库", format!("https://github.com/{}", app.slug)));
        links.push((
            "版本发布页",
            match &rel {
                Rel::Here { url, .. } if !url.is_empty() => url.clone(),
                _ => format!("https://github.com/{}/releases", app.slug),
            },
        ));
        let mut lx = inner_left;
        let link_y = hero_top + 118.0;
        for (name, url) in &links {
            let lw = measure(ui, *name, text(12.5)) + 40.0;
            let r = Rect::from_min_size(pos2(lx, at(link_y)), vec2(lw, 28.0));
            if draw {
                let hit = r.intersect(band);
                let mut hovered = false;
                if hit.is_positive() {
                    let resp = ui.interact(
                        hit,
                        ui.scope_id().with(("dlink", app.id, *name)),
                        Sense::click(),
                    );
                    hovered = resp.hovered();
                    if hovered {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        let _ = open_https_url(url);
                        self.state.status = format!("已在浏览器打开 {}", app.name);
                    }
                }
                painter.rect_filled(r, radius(6), if hovered { p.surface } else { p.bg });
                painter.rect_stroke(
                    r,
                    radius(6),
                    if hovered {
                        Stroke::new(1.2, p.accent)
                    } else {
                        line(p.border)
                    },
                    StrokeKind::Middle,
                );
                painter.text(
                    pos2(r.min.x + 12.0, r.center().y),
                    Align2::LEFT_CENTER,
                    *name,
                    text(12.5),
                    if hovered { p.accent } else { p.text },
                );
                arrow_out(
                    &painter,
                    Rect::from_center_size(
                        pos2(r.max.x - 13.0, r.center().y),
                        vec2(11.0, 11.0),
                    ),
                    if hovered { p.accent } else { p.muted },
                );
            }
            lx += lw + 10.0;
        }

        // Quick "切换历史版本" pill next to external links
        let ver_cap = "切换历史版本";
        let vw = measure(ui, ver_cap, text(12.5)) + 24.0;
        let vr = Rect::from_min_size(pos2(lx, at(link_y)), vec2(vw, 28.0));
        if draw {
            let hit = vr.intersect(band);
            let mut hovered = false;
            if hit.is_positive() {
                let resp = ui.interact(
                    hit,
                    ui.scope_id().with(("dversions", app.id)),
                    Sense::click(),
                );
                hovered = resp.hovered();
                if hovered {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    self.open_versions(idx);
                }
            }
            painter.rect_filled(vr, radius(6), if hovered { p.surface } else { p.bg });
            painter.rect_stroke(
                vr,
                radius(6),
                if hovered {
                    Stroke::new(1.2, p.accent)
                } else {
                    line(p.border)
                },
                StrokeKind::Middle,
            );
            painter.text(
                vr.center(),
                Align2::CENTER_CENTER,
                ver_cap,
                text(12.5),
                if hovered { p.accent } else { p.text },
            );
        }

        let mut cy = hero_top + hero_h + 16.0;

        // ------------------------------------------ 2. Four Release Metric Cards
        let (v_str, d_str, s_str, p_str) = match &rel {
            Rel::Here { version, date, size, platform, .. } => (
                format!("V{version}"),
                date.clone(),
                size.clone(),
                platform.clone(),
            ),
            Rel::Pending => ("…".into(), "…".into(), "…".into(), "…".into()),
            Rel::Failed(_) => ("—".into(), "—".into(), "—".into(), "macOS".into()),
        };
        let boxes = [
            ("最新版本", v_str, if has_update { p.amber } else { p.accent }),
            ("发布日期", d_str, p.text),
            ("安装包大小", s_str, p.text),
            ("架构平台", p_str, p.text),
        ];
        let bw = (w - 3.0 * 12.0) / 4.0;
        for (i, (cap, value, val_color)) in boxes.iter().enumerate() {
            let x = left + i as f32 * (bw + 12.0);
            let r = Rect::from_min_size(pos2(x, at(cy)), vec2(bw, 70.0));
            if draw {
                draw_card_shadow(&painter, r, 10, p);
                painter.rect_filled(r, radius(10), p.card);
                painter.rect_stroke(r, radius(10), line(p.border), StrokeKind::Middle);
                painter.text(
                    pos2(r.min.x + 14.0, at(cy + 21.0)),
                    Align2::LEFT_CENTER,
                    *cap,
                    text(11.5),
                    p.faint,
                );
                painter.text(
                    pos2(r.min.x + 14.0, at(cy + 47.0)),
                    Align2::LEFT_CENTER,
                    fit_text(ui, value, label(14.0), (bw - 24.0).max(40.0)),
                    label(14.0),
                    *val_color,
                );
            }
        }
        cy += 70.0 + 16.0;

        // ---------------------------------- 3. Asymmetric 2-Column Content Split
        let col_gap = 16.0;
        let left_w = ((w - col_gap) * 0.54).max(200.0);
        let right_w = (w - col_gap - left_w).max(180.0);
        let right_x = left + left_w + col_gap;

        // --- Left Column: Release Changelog Card ---
        let left_col_h = match &rel {
            Rel::Pending | Rel::Failed(_) => {
                let word = match &rel {
                    Rel::Pending => "正在获取版本与更新内容…".to_string(),
                    Rel::Failed(e) => format!("获取版本信息失败: {e}"),
                    _ => unreachable!(),
                };
                let h = 112.0;
                if draw {
                    let r = Rect::from_min_size(pos2(left, at(cy)), vec2(left_w, h));
                    draw_card_shadow(&painter, r, 12, p);
                    painter.rect_filled(r, radius(12), p.card);
                    painter.rect_stroke(r, radius(12), line(p.border), StrokeKind::Middle);
                    painter.text(
                        pos2(left + 18.0, at(cy + 24.0)),
                        Align2::LEFT_CENTER,
                        "更新内容",
                        text(14.0),
                        p.text,
                    );
                    let g = painter.layout(
                        word,
                        text(13.0),
                        if matches!(rel, Rel::Failed(_)) {
                            p.amber
                        } else {
                            p.muted
                        },
                        left_w - 36.0,
                    );
                    painter.galley(pos2(left + 18.0, at(cy + 48.0)), g, p.muted);
                }
                h
            }
            Rel::Here { version, changes, url, .. } => {
                let shown = if self.detail_expanded || changes.len() <= 7 {
                    changes
                } else {
                    &changes[..7]
                };
                let mut rows_h = 0.0f32;
                let mut galleys = Vec::with_capacity(shown.len());
                for change in shown {
                    let g = painter.layout(change.clone(), text(13.0), p.muted, left_w - 50.0);
                    rows_h += g.size().y + 12.0;
                    galleys.push(g);
                }
                if shown.is_empty() {
                    rows_h = 26.0;
                }
                let has_expand = changes.len() > 7 && !self.detail_expanded;
                let has_full_link = url.starts_with("https://");
                let footer_links_h = if has_expand || has_full_link { 36.0 } else { 0.0 };
                let notes_card_h = (48.0 + rows_h + footer_links_h + 10.0).max(140.0);

                if draw {
                    let notes_rect =
                        Rect::from_min_size(pos2(left, at(cy)), vec2(left_w, notes_card_h));
                    draw_card_shadow(&painter, notes_rect, 12, p);
                    painter.rect_filled(notes_rect, radius(12), p.card);
                    painter.rect_stroke(notes_rect, radius(12), line(p.border), StrokeKind::Middle);
                    painter.text(
                        pos2(left + 18.0, at(cy + 24.0)),
                        Align2::LEFT_CENTER,
                        "更新内容",
                        text(14.0),
                        p.text,
                    );
                    painter.text(
                        pos2(left + left_w - 18.0, at(cy + 24.0)),
                        Align2::RIGHT_CENTER,
                        format!("V{version}"),
                        label(11.0),
                        p.faint,
                    );
                    if shown.is_empty() {
                        painter.text(
                            pos2(left + 18.0, at(cy + 54.0)),
                            Align2::LEFT_CENTER,
                            "本次发布未附带详细更新说明。",
                            text(13.0),
                            p.faint,
                        );
                    }
                }
                let mut item_y = cy + 48.0;
                for g in galleys {
                    let gh = g.size().y;
                    if draw {
                        painter.circle_filled(
                            pos2(left + 21.0, at(item_y) + 7.5),
                            2.3,
                            p.accent,
                        );
                        painter.galley(pos2(left + 32.0, at(item_y)), g, p.muted);
                    }
                    item_y += gh + 12.0;
                }
                if has_expand || has_full_link {
                    let mut action_x = left + 18.0;
                    let link_row_y = cy + notes_card_h - 36.0;
                    if has_expand {
                        let hidden = changes.len() - shown.len();
                        let entry_text = format!("▸ 展开其余 {hidden} 项");
                        let ew = measure(ui, &entry_text, text(12.5)) + 10.0;
                        if draw {
                            let r =
                                Rect::from_min_size(pos2(action_x, at(link_row_y)), vec2(ew, 24.0));
                            let hit = r.intersect(band);
                            let mut hovered = false;
                            if hit.is_positive() {
                                let resp = ui.interact(
                                    hit,
                                    ui.scope_id().with(("dexpander", app.id)),
                                    Sense::click(),
                                );
                                hovered = resp.hovered();
                                if hovered {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    self.detail_expanded = true;
                                }
                            }
                            painter.text(
                                pos2(r.min.x, r.center().y),
                                Align2::LEFT_CENTER,
                                &entry_text,
                                text(12.5),
                                if hovered { p.text } else { p.accent },
                            );
                        }
                        action_x += ew + 12.0;
                    }
                    if has_full_link {
                        let caption = "完整更新日志";
                        let cw = measure(ui, caption, text(12.5)) + 20.0;
                        if draw {
                            let r =
                                Rect::from_min_size(pos2(action_x, at(link_row_y)), vec2(cw, 24.0));
                            let hit = r.intersect(band);
                            let mut hovered = false;
                            if hit.is_positive() {
                                let resp = ui.interact(
                                    hit,
                                    ui.scope_id().with(("dchangelog", app.id)),
                                    Sense::click(),
                                );
                                hovered = resp.hovered();
                                if hovered {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    let _ = open_https_url(url);
                                }
                            }
                            painter.text(
                                pos2(r.min.x, r.center().y),
                                Align2::LEFT_CENTER,
                                caption,
                                text(12.5),
                                if hovered { p.text } else { p.accent },
                            );
                            arrow_out(
                                &painter,
                                Rect::from_center_size(
                                    pos2(r.max.x - 6.0, r.center().y),
                                    vec2(10.0, 10.0),
                                ),
                                if hovered { p.text } else { p.accent },
                            );
                        }
                    }
                }
                notes_card_h
            }
        };

        // --- Right Column: Stacked Feature Highlights Card ---
        let mut feat_galleys = Vec::with_capacity(app.features.len());
        let mut feat_stack_h = 0.0f32;
        let inner_feat_w = (right_w - 36.0).max(120.0);
        for feature in app.features {
            let g = painter.layout(
                feature.desc.to_string(),
                text(12.0),
                p.muted,
                inner_feat_w - 24.0,
            );
            let item_h = 38.0 + g.size().y + 12.0;
            feat_stack_h += item_h + 10.0;
            feat_galleys.push((feature.title, g, item_h));
        }
        let right_col_h = if app.features.is_empty() {
            112.0
        } else {
            48.0 + feat_stack_h + 8.0
        };
        if draw {
            let feat_panel = Rect::from_min_size(pos2(right_x, at(cy)), vec2(right_w, right_col_h));
            draw_card_shadow(&painter, feat_panel, 12, p);
            painter.rect_filled(feat_panel, radius(12), p.card);
            painter.rect_stroke(feat_panel, radius(12), line(p.border), StrokeKind::Middle);
            painter.text(
                pos2(right_x + 18.0, at(cy + 24.0)),
                Align2::LEFT_CENTER,
                "功能特性",
                text(14.0),
                p.text,
            );
            if !app.features.is_empty() {
                painter.text(
                    pos2(right_x + right_w - 18.0, at(cy + 24.0)),
                    Align2::RIGHT_CENTER,
                    format!("0{} 项", app.features.len()),
                    label(11.0),
                    p.faint,
                );
            } else {
                let g = painter.layout(
                    "该自定义仓库未内置功能特性卡片，完整说明可点击上方 GitHub 仓库查看。".to_string(),
                    text(12.5),
                    p.faint,
                    inner_feat_w,
                );
                painter.galley(pos2(right_x + 18.0, at(cy + 48.0)), g, p.faint);
            }
            let mut fy = cy + 46.0;
            for (i, (title, g, item_h)) in feat_galleys.into_iter().enumerate() {
                let box_r =
                    Rect::from_min_size(pos2(right_x + 18.0, at(fy)), vec2(inner_feat_w, item_h));
                painter.rect_filled(box_r, radius(9), p.bg);
                painter.rect_stroke(box_r, radius(9), line(p.border), StrokeKind::Middle);
                let num_pill =
                    Rect::from_min_size(pos2(box_r.min.x + 12.0, at(fy + 11.0)), vec2(26.0, 18.0));
                painter.rect_filled(
                    num_pill,
                    radius(5),
                    Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 26),
                );
                painter.text(
                    num_pill.center(),
                    Align2::CENTER_CENTER,
                    format!("0{}", i + 1),
                    label(10.0),
                    p.accent,
                );
                painter.text(
                    pos2(num_pill.max.x + 8.0, num_pill.center().y),
                    Align2::LEFT_CENTER,
                    title,
                    text(13.5),
                    p.text,
                );
                painter.galley(pos2(box_r.min.x + 12.0, at(fy + 36.0)), g, p.muted);
                fy += item_h + 10.0;
            }
        }

        cy + left_col_h.max(right_col_h) + 32.0
    }
}
