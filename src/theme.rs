//! Цветовая палитра (тёмная и светлая темы), шрифты, стиль egui и форматирование.

use std::path::Path;
use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke,
    TextStyle, Visuals,
};

use crate::settings::{Language, ThemeMode};

// ---------------------------------------------------------------------------
// Палитры
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub bg_deep: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub card_active: Color32,
    pub stage: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub track: Color32,
    pub text: Color32,
    pub text_soft: Color32,
    pub text_dim: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_light: Color32,
    pub accent_deep: Color32,
    pub accent_2: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub success: Color32,
    pub transparent: Color32,
}

impl Palette {
    pub const DARK: Palette = Palette {
        bg: Color32::from_rgb(10, 14, 22),
        bg_deep: Color32::from_rgb(6, 9, 15),
        panel: Color32::from_rgb(13, 19, 30),
        card: Color32::from_rgb(20, 28, 43),
        card_hover: Color32::from_rgb(28, 39, 59),
        card_active: Color32::from_rgb(34, 48, 74),
        stage: Color32::from_rgb(7, 10, 17),
        border: Color32::from_rgb(35, 48, 70),
        border_soft: Color32::from_rgb(26, 36, 54),
        track: Color32::from_rgb(36, 49, 72),
        text: Color32::from_rgb(238, 243, 251),
        text_soft: Color32::from_rgb(196, 207, 224),
        text_dim: Color32::from_rgb(141, 156, 181),
        text_muted: Color32::from_rgb(96, 112, 138),
        accent: Color32::from_rgb(92, 140, 255),
        accent_light: Color32::from_rgb(132, 172, 255),
        accent_deep: Color32::from_rgb(64, 104, 230),
        accent_2: Color32::from_rgb(155, 110, 255),
        accent_soft: Color32::from_rgb(30, 46, 86),
        danger: Color32::from_rgb(255, 107, 129),
        danger_soft: Color32::from_rgb(58, 26, 38),
        success: Color32::from_rgb(74, 222, 160),
        transparent: Color32::from_rgba_premultiplied(0, 0, 0, 0),
    };

    pub const LIGHT: Palette = Palette {
        bg: Color32::from_rgb(243, 246, 252),
        bg_deep: Color32::from_rgb(232, 238, 248),
        panel: Color32::from_rgb(255, 255, 255),
        card: Color32::from_rgb(246, 248, 253),
        card_hover: Color32::from_rgb(232, 239, 252),
        card_active: Color32::from_rgb(220, 231, 252),
        stage: Color32::from_rgb(236, 241, 250),
        border: Color32::from_rgb(196, 209, 232),
        border_soft: Color32::from_rgb(219, 228, 244),
        track: Color32::from_rgb(208, 220, 240),
        text: Color32::from_rgb(22, 32, 52),
        text_soft: Color32::from_rgb(54, 70, 98),
        text_dim: Color32::from_rgb(92, 108, 137),
        text_muted: Color32::from_rgb(124, 140, 166),
        accent: Color32::from_rgb(52, 102, 235),
        accent_light: Color32::from_rgb(36, 82, 204),
        accent_deep: Color32::from_rgb(38, 78, 190),
        accent_2: Color32::from_rgb(126, 82, 224),
        accent_soft: Color32::from_rgb(222, 232, 255),
        danger: Color32::from_rgb(214, 48, 76),
        danger_soft: Color32::from_rgb(255, 230, 235),
        success: Color32::from_rgb(22, 152, 101),
        transparent: Color32::from_rgba_premultiplied(0, 0, 0, 0),
    };
}

static ACTIVE: Mutex<Palette> = Mutex::new(Palette::DARK);

/// Текущая палитра (новый код должен использовать этот метод).
pub fn current() -> Palette {
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Функции-геттеры для совместимости с существующим кодом интерфейса.
#[allow(non_snake_case)]
pub mod colors {
    use super::*;
    macro_rules! getter {
        ($name:ident, $field:ident) => {
            pub fn $name() -> Color32 {
                current().$field
            }
        };
    }
    getter!(BG, bg);
    getter!(BG_DEEP, bg_deep);
    getter!(PANEL, panel);
    getter!(CARD, card);
    getter!(CARD_HOVER, card_hover);
    getter!(CARD_ACTIVE, card_active);
    getter!(STAGE, stage);
    getter!(BORDER, border);
    getter!(BORDER_SOFT, border_soft);
    getter!(TRACK, track);
    getter!(TEXT, text);
    getter!(TEXT_SOFT, text_soft);
    getter!(TEXT_DIM, text_dim);
    getter!(TEXT_MUTED, text_muted);
    getter!(ACCENT, accent);
    getter!(ACCENT_LIGHT, accent_light);
    getter!(ACCENT_DEEP, accent_deep);
    getter!(ACCENT_2, accent_2);
    getter!(ACCENT_SOFT, accent_soft);
    getter!(DANGER, danger);
    getter!(DANGER_SOFT, danger_soft);
    getter!(SUCCESS, success);
    getter!(TRANSPARENT, transparent);
}

pub use colors::*;

/// Применяет тему к egui и переключает активную палитру.
pub fn apply_mode(ctx: &egui::Context, mode: ThemeMode) {
    let p = match mode {
        ThemeMode::Dark => Palette::DARK,
        ThemeMode::Light => Palette::LIGHT,
    };
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = p;
    ctx.set_theme(match mode {
        ThemeMode::Dark => egui::ThemePreference::Dark,
        ThemeMode::Light => egui::ThemePreference::Light,
    });
}

// ---------------------------------------------------------------------------
// Шрифты
// ---------------------------------------------------------------------------

pub const F_REGULAR: &str = "InterRegular";
pub const F_MEDIUM: &str = "InterMedium";
pub const F_SEMIBOLD: &str = "InterSemiBold";
pub const F_BOLD: &str = "InterBold";

fn family(name: &str) -> FontFamily {
    FontFamily::Name(Arc::from(name))
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, family(F_MEDIUM))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, family(F_SEMIBOLD))
}

/// Регистрирует Inter (с кириллицей) и настраивает стили для обеих тем.
pub fn install(ctx: &egui::Context, mode: ThemeMode) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let font_files: [(&str, &'static [u8]); 4] = [
        (F_REGULAR, include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        (F_MEDIUM, include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        (F_SEMIBOLD, include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        (F_BOLD, include_bytes!("../assets/fonts/Inter-Bold.ttf")),
    ];
    for (name, bytes) in font_files {
        fonts
            .font_data
            .insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    }

    let mut proportional = vec![F_REGULAR.to_string()];
    proportional.extend(fallback.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);

    for name in [F_MEDIUM, F_SEMIBOLD, F_BOLD] {
        let mut list = vec![name.to_string(), F_REGULAR.to_string()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family(name), list);
    }
    ctx.set_fonts(fonts);

    for (theme_kind, palette) in [
        (egui::Theme::Dark, Palette::DARK),
        (egui::Theme::Light, Palette::LIGHT),
    ] {
        let mut style = (*ctx.style_of(theme_kind)).clone();
        style.text_styles = [
            (TextStyle::Small, regular(12.0)),
            (TextStyle::Body, regular(14.0)),
            (TextStyle::Button, medium(14.0)),
            (TextStyle::Heading, semibold(20.0)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size = egui::vec2(36.0, 32.0);
        style.spacing.combo_width = 74.0;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.window_margin = egui::Margin::same(10);

        let mut visuals = if theme_kind == egui::Theme::Dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = palette.bg;
        visuals.window_fill = palette.card;
        visuals.window_stroke = Stroke::new(1.0, palette.border);
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.menu_corner_radius = CornerRadius::same(10);
        visuals.extreme_bg_color = palette.bg_deep;
        visuals.faint_bg_color = palette.card;
        visuals.hyperlink_color = palette.accent_light;
        visuals.window_shadow = Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(if theme_kind == egui::Theme::Dark { 130 } else { 40 }),
        };
        visuals.popup_shadow = Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(if theme_kind == egui::Theme::Dark { 110 } else { 32 }),
        };

        let w = &mut visuals.widgets;
        w.noninteractive.bg_fill = palette.panel;
        w.noninteractive.weak_bg_fill = palette.panel;
        w.noninteractive.bg_stroke = Stroke::new(1.0, palette.border_soft);
        w.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
        w.noninteractive.corner_radius = CornerRadius::same(10);

        w.inactive.bg_fill = palette.card;
        w.inactive.weak_bg_fill = palette.card;
        w.inactive.bg_stroke = Stroke::new(1.0, palette.border);
        w.inactive.fg_stroke = Stroke::new(1.0, palette.text);
        w.inactive.corner_radius = CornerRadius::same(10);

        w.hovered.bg_fill = palette.card_hover;
        w.hovered.weak_bg_fill = palette.card_hover;
        w.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
        w.hovered.fg_stroke = Stroke::new(1.5, palette.text);
        w.hovered.corner_radius = CornerRadius::same(10);

        w.active.bg_fill = palette.card_active;
        w.active.weak_bg_fill = palette.card_active;
        w.active.bg_stroke = Stroke::new(1.0, palette.accent);
        w.active.fg_stroke = Stroke::new(1.5, palette.text);
        w.active.corner_radius = CornerRadius::same(10);

        w.open.bg_fill = palette.card_hover;
        w.open.weak_bg_fill = palette.card_hover;
        w.open.bg_stroke = Stroke::new(1.0, palette.accent);
        w.open.fg_stroke = Stroke::new(1.0, palette.text);
        w.open.corner_radius = CornerRadius::same(10);

        visuals.selection.bg_fill = palette.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, palette.accent_light);
        style.visuals = visuals;
        style.interaction.selectable_labels = false;
        ctx.set_style_of(theme_kind, style);
    }
    apply_mode(ctx, mode);
}

// ---------------------------------------------------------------------------
// Форматы файлов
// ---------------------------------------------------------------------------

pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "mpg", "mpeg", "ts", "m2ts",
    "3gp", "ogv", "vob", "asf", "rm", "rmvb",
];

pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "wav", "flac", "ogg", "oga", "opus", "m4a", "aac", "wma", "mka", "ape", "wv", "aif",
    "aiff", "alac", "mp2", "ac3", "dts", "amr", "mid",
];

pub fn file_ext(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn is_supported_media(path: &Path) -> bool {
    let ext = file_ext(path);
    VIDEO_EXTENSIONS.contains(&ext.as_str()) || AUDIO_EXTENSIONS.contains(&ext.as_str())
}

pub fn is_video_ext(ext: &str) -> bool {
    VIDEO_EXTENSIONS.contains(&ext)
}

/// Красивое имя кодека: `h264` → `H.264`, `hevc` → `HEVC` и т.п.
pub fn codec_label(raw: &str, lang: Language) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "h264" | "avc" | "avc1" => "H.264".to_string(),
        "hevc" | "h265" | "hvc1" | "hev1" => "HEVC".to_string(),
        "vp8" => "VP8".to_string(),
        "vp9" => "VP9".to_string(),
        "av1" | "av01" => "AV1".to_string(),
        "mpeg4" | "mp4v" | "xvid" | "divx" => "MPEG-4".to_string(),
        "mpeg2video" | "mpg2" => "MPEG-2".to_string(),
        "mjpeg" | "jpeg" | "png" | "webp" => crate::i18n::strings(lang).cover.to_string(),
        "theora" => "Theora".to_string(),
        "wmv3" | "vc1" => "VC-1".to_string(),
        "aac" => "AAC".to_string(),
        "mp3" | "mp3float" => "MP3".to_string(),
        "mp2" => "MP2".to_string(),
        "flac" => "FLAC".to_string(),
        "opus" => "Opus".to_string(),
        "vorbis" => "Vorbis".to_string(),
        "ac3" => "AC-3".to_string(),
        "eac3" => "E-AC-3".to_string(),
        "dts" => "DTS".to_string(),
        "wmav2" | "wma" => "WMA".to_string(),
        "alac" => "ALAC".to_string(),
        "pcm_s16le" | "pcm_s24le" | "pcm_s32le" | "pcm_f32le" | "pcm_u8" => "PCM".to_string(),
        "truehd" => "TrueHD".to_string(),
        "aac_latm" => "AAC".to_string(),
        "" => String::new(),
        other => {
            if other.starts_with("pcm_") {
                "PCM".to_string()
            } else if other.len() <= 10 {
                other.to_ascii_uppercase()
            } else {
                other.to_string()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Форматирование
// ---------------------------------------------------------------------------

pub fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".to_string();
    }
    let total = seconds.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// `24_500_000` → `"24,5 МБ"` (RU) / `"24.5 MB"` (EN).
pub fn format_size(bytes: u64, lang: Language) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let tr = crate::i18n::strings(lang);
    let b = bytes as f64;
    let (value, unit) = if b >= GB {
        (b / GB, tr.size_gb)
    } else if b >= MB {
        (b / MB, tr.size_mb)
    } else if b >= KB {
        (b / KB, tr.size_kb)
    } else {
        return format!("{bytes} {}", tr.size_b);
    };
    let text = if value >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}").replace('.', if lang == Language::Russian { "," } else { "." })
    };
    format!("{text} {unit}")
}

/// `"1.25"` → `"1,25×"` (RU) / `"1.25×"` (EN).
pub fn format_speed(speed: f64, lang: Language) -> String {
    let text = if (speed - speed.round()).abs() < 0.001 {
        format!("{:.0}", speed)
    } else {
        format!("{:.2}", speed)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    };
    format!("{}×", text.replace('.', if lang == Language::Russian { "," } else { "." }))
}
