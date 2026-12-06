//! Theme tokens, system font registration, and egui style setup (macOS Airy Store v2).

use crate::state::ThemeMode;
use egui::text::{FontData, FontDefinitions, FontFamily};
use egui::{Color32, Context, CornerRadius, FontId, Stroke, Visuals};

const ARCHIVO: &[u8] = include_bytes!("../assets/fonts/Archivo-Variable.ttf");
const INTER: &[u8] = include_bytes!("../assets/fonts/Inter-Variable.ttf");
const MONO: &[u8] = include_bytes!("../assets/fonts/GeistMono-Variable.ttf");

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub chip: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub on_accent: Color32,
    pub accent: Color32,
    pub pill_blue_bg: Color32,
    pub pill_blue_fg: Color32,
    pub selected_bg: Color32,
    pub amber: Color32,
    pub green: Color32,
    pub danger: Color32,
}

pub const LIGHT: Palette = Palette {
    canvas: Color32::from_rgb(0xF5, 0xF6, 0xF8),
    sidebar: Color32::from_rgb(0xEB, 0xEC, 0xEF),
    surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    surface_hover: Color32::from_rgb(0xF1, 0xF3, 0xF7),
    chip: Color32::from_rgb(0xE8, 0xEA, 0xEF),
    border: Color32::from_rgb(0xE0, 0xE3, 0xEA),
    text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
    muted: Color32::from_rgb(0x5E, 0x62, 0x69),
    faint: Color32::from_rgb(0x75, 0x7A, 0x82),
    on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    accent: Color32::from_rgb(0x00, 0x66, 0xCC),
    pill_blue_bg: Color32::from_rgb(0xE5, 0xF0, 0xFB),
    pill_blue_fg: Color32::from_rgb(0x00, 0x52, 0xA3),
    selected_bg: Color32::from_rgb(0xE8, 0xF2, 0xFC),
    amber: Color32::from_rgb(0xB4, 0x53, 0x09),
    green: Color32::from_rgb(0x15, 0x80, 0x3D),
    danger: Color32::from_rgb(0xDC, 0x26, 0x26),
};

pub const DARK: Palette = Palette {
    canvas: Color32::from_rgb(0x00, 0x00, 0x00),
    sidebar: Color32::from_rgb(0x0B, 0x0C, 0x0E),
    surface: Color32::from_rgb(0x11, 0x12, 0x15),
    surface_hover: Color32::from_rgb(0x18, 0x1A, 0x1F),
    chip: Color32::from_rgb(0x1F, 0x21, 0x27),
    border: Color32::from_rgb(0x23, 0x25, 0x2C),
    text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    muted: Color32::from_rgb(0xA1, 0xA1, 0xA6),
    faint: Color32::from_rgb(0x8E, 0x8E, 0x93),
    on_accent: Color32::from_rgb(0x00, 0x00, 0x00),
    accent: Color32::from_rgb(0x60, 0xA5, 0xFA),
    pill_blue_bg: Color32::from_rgb(0x13, 0x23, 0x3A),
    pill_blue_fg: Color32::from_rgb(0x7B, 0xB6, 0xFF),
    selected_bg: Color32::from_rgb(0x13, 0x23, 0x3A),
    amber: Color32::from_rgb(0xFB, 0xBF, 0x24),
    green: Color32::from_rgb(0x4A, 0xDE, 0x80),
    danger: Color32::from_rgb(0xF8, 0x71, 0x71),
};

pub fn palette(dark: bool) -> Palette {
    if dark { DARK } else { LIGHT }
}

pub fn theme_preference(mode: ThemeMode) -> egui::ThemePreference {
    match mode {
        ThemeMode::System => egui::ThemePreference::System,
        ThemeMode::Dark => egui::ThemePreference::Dark,
        ThemeMode::Light => egui::ThemePreference::Light,
    }
}

pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut tweak = egui::FontTweak::default();
    tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", 700.0)]);
    fonts.font_data.insert("archivo-bold".into(), std::sync::Arc::new(FontData::from_static(ARCHIVO).tweak(tweak)));
    fonts.font_data.insert("inter".into(), std::sync::Arc::new(FontData::from_static(INTER)));
    fonts.font_data.insert("geist-mono".into(), std::sync::Arc::new(FontData::from_static(MONO)));
    fonts.families.insert(FontFamily::Proportional, vec!["inter".into()]);
    fonts.families.insert(FontFamily::Monospace, vec!["geist-mono".into()]);
    fonts.families.insert(FontFamily::Name("display".into()), vec!["archivo-bold".into()]);
    ctx.set_fonts(fonts);
    ctx.add_font_provider(std::sync::Arc::new(egui_system_font_provider::SystemFontProvider::new()));
}

pub fn apply_theme(ctx: &Context, dark: bool) {
    let p = palette(dark);
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    let mut style = (*ctx.style_of(theme)).clone();
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.canvas;
    v.window_fill = p.surface;
    v.extreme_bg_color = p.sidebar;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
    v.widgets.noninteractive.bg_fill = p.surface;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(10);
    v.widgets.noninteractive.expansion = 0.0;
    v.widgets.inactive.bg_fill = p.surface;
    v.widgets.inactive.weak_bg_fill = p.chip;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.inactive.expansion = 0.0;
    v.widgets.hovered.bg_fill = p.surface_hover;
    v.widgets.hovered.weak_bg_fill = p.surface_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.bg_fill = p.chip;
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.corner_radius = CornerRadius::same(8);
    v.widgets.active.expansion = 0.0;
    v.widgets.open.expansion = 0.0;
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 150 } else { 42 }),
    };
    style.visuals = v;
    style.animation_time = 0.0;
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(12.5));
    style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(11.5));
    style.text_styles.insert(egui::TextStyle::Heading, FontId::new(17.5, FontFamily::Name("display".into())));
    style.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(11.5));
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    ctx.set_style_of(theme, style);
}

pub fn tint(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}
