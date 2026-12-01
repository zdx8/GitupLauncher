//! Colours, type and the small vector drawings the launcher needs.
//!
//! The palette was read straight off the reference picture of the original:
//! a near-black page (#121316), hairline borders (#333436) and one accent
//! blue used for versions, badges and links.

use egui::{Color32, CornerRadius, FontId, Stroke};

/// One set of colours, so the same drawing code works in both appearances.
#[derive(Clone, Copy)]
pub struct Palette {
    /// The page behind everything.
    pub bg: Color32,
    /// Left navigation sidebar background.
    pub sidebar: Color32,
    /// A slightly raised surface (popovers, hover fills).
    pub surface: Color32,
    /// Elevated card surface.
    pub card: Color32,
    /// Elevated card surface when hovered.
    pub card_hover: Color32,
    /// A line between things.
    pub border: Color32,
    /// The primary text.
    pub text: Color32,
    /// Secondary text.
    pub muted: Color32,
    /// Tertiary text: the "排序" label, the placeholder.
    pub faint: Color32,
    /// The accent used for versions, badges and links.
    pub accent: Color32,
    /// A warm accent, for a version that is out of date.
    pub amber: Color32,
    /// Positive / installed / up-to-date semantic colour.
    pub green: Color32,
    /// Destructive / error semantic colour.
    pub danger: Color32,
    /// The inside of the search box, darker than the page.
    pub search_fill: Color32,
}

pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x00, 0x00, 0x00),
    sidebar: Color32::from_rgb(0x09, 0x0A, 0x0C),
    surface: Color32::from_rgb(0x14, 0x15, 0x18),
    card: Color32::from_rgb(0x0E, 0x10, 0x13),
    card_hover: Color32::from_rgb(0x16, 0x18, 0x1D),
    border: Color32::from_rgb(0x23, 0x26, 0x2D),
    text: Color32::from_rgb(0xF5, 0xF7, 0xFA),
    muted: Color32::from_rgb(0x94, 0x9B, 0xA6),
    faint: Color32::from_rgb(0x63, 0x6A, 0x75),
    accent: Color32::from_rgb(0x6E, 0xA8, 0xFF),
    amber: Color32::from_rgb(0xF7, 0xBE, 0x4F),
    green: Color32::from_rgb(0x48, 0xCC, 0x84),
    danger: Color32::from_rgb(0xF0, 0x6E, 0x6E),
    search_fill: Color32::from_rgb(0x0A, 0x0B, 0x0E),
};

pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xEA, 0xEC, 0xEF),
    sidebar: Color32::from_rgb(0xE2, 0xE5, 0xEA),
    surface: Color32::from_rgb(0xDF, 0xE3, 0xE9),
    card: Color32::from_rgb(0xF4, 0xF5, 0xF7),
    card_hover: Color32::from_rgb(0xEB, 0xEF, 0xF5),
    border: Color32::from_rgb(0xCF, 0xD4, 0xDC),
    text: Color32::from_rgb(0x1A, 0x1D, 0x21),
    muted: Color32::from_rgb(0x55, 0x5B, 0x64),
    faint: Color32::from_rgb(0x76, 0x7D, 0x87),
    accent: Color32::from_rgb(0x1A, 0x5E, 0xC9),
    amber: Color32::from_rgb(0xA6, 0x6D, 0x00),
    green: Color32::from_rgb(0x19, 0x82, 0x47),
    danger: Color32::from_rgb(0xBE, 0x33, 0x33),
    search_fill: Color32::from_rgb(0xDF, 0xE2, 0xE7),
};

/// The palette that matches the current system appearance.
pub fn palette(dark: bool) -> Palette {
    if dark {
        DARK
    } else {
        LIGHT
    }
}

/// A rounded corner.
pub fn radius(r: u8) -> CornerRadius {
    CornerRadius::same(r)
}

// ---------------------------------------------------------------- the type

/// The wordmark and the app names.
pub fn display(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("archivo-bold".into()))
}

/// Ordinary text: the descriptions and the dates.
pub fn text(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("inter".into()))
}

/// Labels, versions and buttons.
pub fn label(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("geist-mono".into()))
}

// ------------------------------------------------------------ little drawings

/// An arrow pointing up and to the right, for the small link marks.
pub fn arrow_out(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    let s = Stroke::new((w * 0.16).max(1.0), color);
    painter.line_segment(
        [egui::pos2(c.x - w * 0.16, c.y + w * 0.16), egui::pos2(c.x + w * 0.18, c.y - w * 0.18)],
        s,
    );
    painter.line_segment(
        [egui::pos2(c.x - w * 0.02, c.y - w * 0.18), egui::pos2(c.x + w * 0.18, c.y - w * 0.18)],
        s,
    );
    painter.line_segment(
        [egui::pos2(c.x + w * 0.18, c.y - w * 0.18), egui::pos2(c.x + w * 0.18, c.y + w * 0.02)],
        s,
    );
}

/// A cog, for the settings button.
pub fn gear_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    let s = Stroke::new((w * 0.09).max(1.0), color);
    let r = w * 0.26;
    painter.circle_stroke(c, r * 0.58, s);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let (dx, dy) = (a.cos(), a.sin());
        painter.line_segment(
            [
                egui::pos2(c.x + dx * r * 0.80, c.y + dy * r * 0.80),
                egui::pos2(c.x + dx * r * 1.24, c.y + dy * r * 1.24),
            ],
            s,
        );
    }
}

/// A small filled triangle, for the sort dropdown.
pub fn caret_down(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    // The picture's pointer is about 10 pt wide and 8 pt tall.
    let half = w * 0.45;
    let up = w * 0.34;
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(c.x - half, c.y - up),
            egui::pos2(c.x + half, c.y - up),
            egui::pos2(c.x, c.y + up * 1.15),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Four squares, for the grid view.
pub fn grid_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    // Four squares filling about three quarters of the box.
    let s = w * 0.30;
    let g = w * 0.10;
    let step = s + g;
    for ix in 0..2 {
        for iy in 0..2 {
            let x = c.x - step * 0.5 + ix as f32 * step;
            let y = c.y - step * 0.5 + iy as f32 * step;
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(s, s)),
                1,
                color,
            );
        }
    }
}

/// Three short bars, for the list view.
pub fn list_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    // Three bars, as wide as the mark and heavy enough to read small.
    let bar_w = w * 0.68;
    let bar_h = (w * 0.13).max(1.6);
    let gap = w * 0.17;
    for i in 0..3 {
        let y = c.y - gap + i as f32 * gap;
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(c.x - bar_w * 0.5, y - bar_h * 0.5),
                egui::vec2(bar_w, bar_h),
            ),
            1,
            color,
        );
    }
}


/// The little marks in the footer: a globe and seven simple social shapes,
/// drawn in the spirit of the original's row without copying its logos.


/// The wordmark's first letter: a solid "G" whose crossbar runs on into a
/// short second leg, like the branch of a repository. Drawn from scratch
/// rather than copied from anyone's lettering.
pub fn draw_g_mark(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let w = rect.width();
    let h = rect.height();
    let t = w * 0.26;
    let mid_y = rect.center().y;
    let r = rect.right();
    let l = rect.left();
    let top = rect.top();
    let bottom = rect.bottom();
    // Top edge, bottom edge and left edge: an open square bracket.
    painter.rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(r - t * 0.3, top + t)),
        0,
        color,
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(l, bottom - t), egui::pos2(r - t * 0.3, bottom)),
        0,
        color,
    );
    painter.rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(l + t, bottom)),
        0,
        color,
    );
    // The right edge, with the little gap that keeps the bowl open.
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(r - t, top), egui::pos2(r, mid_y - h * 0.02)),
        0,
        color,
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(r - t, mid_y + h * 0.16), egui::pos2(r, bottom)),
        0,
        color,
    );
    // The crossbar, running in from the right.
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(rect.center().x, mid_y),
            egui::pos2(r, mid_y + h * 0.18),
        ),
        0,
        color,
    );
    // The branch: a short leg dropping from the crossbar.
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(r - t * 1.7, mid_y + h * 0.18),
            egui::pos2(r - t * 0.7, bottom),
        ),
        0,
        color,
    );
}


/// A circular arrow, for the check-updates button at the far left of the
/// toolbar: a ring open at one side and an arrowhead running into the gap.
pub fn refresh_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    let s = Stroke::new((w * 0.13).max(1.2), color);
    let r = w * 0.34;
    let tau = std::f32::consts::TAU;
    // The ring, as an arc running most of the way round.
    let mut pts = Vec::new();
    for i in 0..=24 {
        let a = (50.0 + 280.0 * i as f32 / 24.0) * tau / 360.0;
        pts.push(egui::pos2(c.x + a.cos() * r, c.y + a.sin() * r));
    }
    painter.add(egui::Shape::line(pts, s));
    // The arrowhead where the arc begins, pointing along it.
    let a = 50.0 * tau / 360.0;
    let (dx, dy) = (a.cos(), a.sin());
    let e = egui::pos2(c.x + dx * r, c.y + dy * r);
    let (tx, ty) = (-dy, dx);
    let tip = egui::pos2(e.x - tx * w * 0.12, e.y - ty * w * 0.12);
    let b1 = egui::pos2(e.x + tx * w * 0.02 - dx * w * 0.10, e.y + ty * w * 0.02 - dy * w * 0.10);
    let b2 = egui::pos2(e.x + tx * w * 0.02 + dx * w * 0.10, e.y + ty * w * 0.02 + dy * w * 0.10);
    painter.add(egui::Shape::convex_polygon(vec![tip, b1, b2], color, Stroke::NONE));
}

/// A minimal magnifying glass icon for the toolbar search box.
pub fn search_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = egui::pos2(rect.center().x - w * 0.08, rect.center().y - w * 0.08);
    let r = w * 0.28;
    let s = Stroke::new((w * 0.12).max(1.2), color);
    painter.circle_stroke(c, r, s);
    let d = r * 0.72;
    painter.line_segment(
        [
            egui::pos2(c.x + d, c.y + d),
            egui::pos2(rect.center().x + w * 0.36, rect.center().y + w * 0.36),
        ],
        s,
    );
}

/// A left-pointing chevron for the top-left back button.
pub fn chevron_left(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    let s = Stroke::new((w * 0.14).max(1.4), color);
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(c.x + w * 0.14, c.y - w * 0.28),
            egui::pos2(c.x - w * 0.16, c.y),
            egui::pos2(c.x + w * 0.14, c.y + w * 0.28),
        ],
        s,
    ));
}

/// Minimal 12px vector icons for the overflow action menu.
pub fn menu_icon(painter: &egui::Painter, rect: egui::Rect, action: &str, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    let s = Stroke::new((w * 0.11).max(1.2), color);
    match action {
        "repo" => arrow_out(painter, rect, color),
        "notes" => {
            let doc = egui::Rect::from_center_size(c, egui::vec2(w * 0.68, w * 0.80));
            painter.rect_stroke(doc, radius(2), s, egui::StrokeKind::Middle);
            for dy in [-0.15f32, 0.05, 0.23] {
                let y = c.y + w * dy;
                let right = if dy > 0.2 { c.x + w * 0.10 } else { c.x + w * 0.20 };
                painter.line_segment([egui::pos2(c.x - w * 0.20, y), egui::pos2(right, y)], s);
            }
        }
        "all" => {
            for dy in [-0.24f32, 0.0, 0.24] {
                let y = c.y + w * dy;
                painter.circle_filled(egui::pos2(c.x - w * 0.26, y), 1.1, color);
                painter.line_segment(
                    [egui::pos2(c.x - w * 0.10, y), egui::pos2(c.x + w * 0.30, y)],
                    s,
                );
            }
        }
        "versions" => {
            let r = w * 0.34;
            painter.circle_stroke(c, r, s);
            painter.line_segment([c, egui::pos2(c.x, c.y - r * 0.56)], s);
            painter.line_segment([c, egui::pos2(c.x + r * 0.45, c.y + r * 0.20)], s);
        }
        "finder" => {
            let body = egui::Rect::from_min_max(
                egui::pos2(c.x - w * 0.36, c.y - w * 0.16),
                egui::pos2(c.x + w * 0.36, c.y + w * 0.30),
            );
            painter.rect_stroke(body, radius(2), s, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    egui::pos2(c.x - w * 0.34, c.y - w * 0.26),
                    egui::pos2(c.x - w * 0.04, c.y - w * 0.26),
                ],
                s,
            );
        }
        "uninstall" => {
            let top_y = c.y - w * 0.24;
            painter.line_segment(
                [egui::pos2(c.x - w * 0.32, top_y), egui::pos2(c.x + w * 0.32, top_y)],
                s,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - w * 0.12, top_y - w * 0.12),
                    egui::pos2(c.x + w * 0.12, top_y - w * 0.12),
                ],
                s,
            );
            let body = egui::Rect::from_min_max(
                egui::pos2(c.x - w * 0.24, top_y),
                egui::pos2(c.x + w * 0.24, c.y + w * 0.36),
            );
            painter.rect_stroke(body, radius(1), s, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    egui::pos2(c.x - w * 0.08, top_y + w * 0.14),
                    egui::pos2(c.x - w * 0.08, c.y + w * 0.24),
                ],
                s,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x + w * 0.08, top_y + w * 0.14),
                    egui::pos2(c.x + w * 0.08, c.y + w * 0.24),
                ],
                s,
            );
        }
        _ => {
            // Unsubscribe: circle with minus sign.
            let r = w * 0.34;
            painter.circle_stroke(c, r, s);
            painter.line_segment(
                [egui::pos2(c.x - r * 0.5, c.y), egui::pos2(c.x + r * 0.5, c.y)],
                s,
            );
        }
    }
}

/// Circle with checkmark, for the sidebar 已安装 nav item.
pub fn check_circle_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    let s = Stroke::new((w * 0.11).max(1.2), color);
    painter.circle_stroke(c, w * 0.36, s);
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(c.x - w * 0.16, c.y + w * 0.02),
            egui::pos2(c.x - w * 0.03, c.y + w * 0.15),
            egui::pos2(c.x + w * 0.18, c.y - w * 0.13),
        ],
        s,
    ));
}

/// Upward arrow over tray, for the sidebar 可更新 nav item.
pub fn update_arrow_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    let s = Stroke::new((w * 0.11).max(1.2), color);
    painter.line_segment(
        [egui::pos2(c.x, c.y + w * 0.16), egui::pos2(c.x, c.y - w * 0.28)],
        s,
    );
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(c.x - w * 0.20, c.y - w * 0.08),
            egui::pos2(c.x, c.y - w * 0.28),
            egui::pos2(c.x + w * 0.20, c.y - w * 0.08),
        ],
        s,
    ));
    painter.line_segment(
        [egui::pos2(c.x - w * 0.30, c.y + w * 0.32), egui::pos2(c.x + w * 0.30, c.y + w * 0.32)],
        s,
    );
}

/// Downward arrow over tray, for the sidebar 未安装 nav item.
pub fn download_arrow_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let w = rect.width().min(rect.height());
    let c = rect.center();
    let s = Stroke::new((w * 0.11).max(1.2), color);
    painter.line_segment(
        [egui::pos2(c.x, c.y - w * 0.28), egui::pos2(c.x, c.y + w * 0.14)],
        s,
    );
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(c.x - w * 0.20, c.y - w * 0.04),
            egui::pos2(c.x, c.y + w * 0.16),
            egui::pos2(c.x + w * 0.20, c.y - w * 0.04),
        ],
        s,
    ));
    painter.line_segment(
        [egui::pos2(c.x - w * 0.30, c.y + w * 0.32), egui::pos2(c.x + w * 0.30, c.y + w * 0.32)],
        s,
    );
}

/// Subtle bottom elevation shadow for cards in Light mode.
pub fn draw_card_shadow(painter: &egui::Painter, rect: egui::Rect, r: u8, p: &Palette) {
    if p.bg.r() < 128 {
        return;
    }
    painter.rect_filled(
        rect.translate(egui::vec2(0.0, 2.5)).expand(0.5),
        radius(r),
        Color32::from_black_alpha(10),
    );
    painter.rect_filled(
        rect.translate(egui::vec2(0.0, 1.0)),
        radius(r),
        Color32::from_black_alpha(14),
    );
}

