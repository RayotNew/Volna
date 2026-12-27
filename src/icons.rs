//! Векторные иконки, нарисованные средствами egui Painter.
//!
//! Это избавляет от внешних иконочных шрифтов и гарантирует одинаковый вид
//! на всех системах.

use eframe::egui::{
    self, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};

use crate::theme::{self, ACCENT, ACCENT_DEEP, ACCENT_LIGHT, ACCENT_SOFT, CARD, CARD_HOVER, TEXT, TEXT_DIM, TEXT_MUTED, TRANSPARENT};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Prev,
    Next,
    Stop,
    VolumeLow,
    VolumeHigh,
    VolumeMute,
    Folder,
    FilePlus,
    Playlist,
    Fullscreen,
    FullscreenExit,
    Tune,
    Close,
    Trash,
    Music,
    Video,
    Replay,
    Plus,
    Check,
    Warning,
    Info,
}

fn pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(rect.left() + x * rect.width(), rect.top() + y * rect.height())
}

fn poly(painter: &Painter, rect: Rect, pts: &[(f32, f32)], fill: Color32) {
    let points: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(rect, x, y)).collect();
    painter.add(Shape::convex_polygon(points, fill, Stroke::NONE));
}

fn path(painter: &Painter, rect: Rect, pts: &[(f32, f32)], stroke: Stroke) {
    let points: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(rect, x, y)).collect();
    painter.add(Shape::line(points, stroke));
}

fn closed_path(painter: &Painter, rect: Rect, pts: &[(f32, f32)], stroke: Stroke) {
    let points: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(rect, x, y)).collect();
    painter.add(Shape::closed_line(points, stroke));
}

fn arc(painter: &Painter, rect: Rect, center: (f32, f32), radius: f32, from_deg: f32, to_deg: f32, stroke: Stroke) {
    let steps = 16;
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let angle = (from_deg + (to_deg - from_deg) * t).to_radians();
            pt(rect, center.0 + radius * angle.cos(), center.1 + radius * angle.sin())
        })
        .collect();
    painter.add(Shape::line(points, stroke));
}

/// Рисует иконку `icon` внутри квадрата `rect`.
pub fn draw_icon(painter: &Painter, icon: Icon, rect: Rect, color: Color32, width: f32) {
    let side = rect.width().min(rect.height());
    let rect = Rect::from_center_size(rect.center(), Vec2::splat(side));

    match icon {
        Icon::Play => poly(painter, rect, &[(0.33, 0.19), (0.33, 0.81), (0.82, 0.50)], color),
        Icon::Pause => {
            let r = (side * 0.055) as u8;
            let w = side * 0.15;
            let top = pt(rect, 0.0, 0.21);
            let h = side * 0.58;
            painter.rect_filled(
                Rect::from_min_size(pos2(rect.left() + side * 0.28, top.y), vec2(w, h)),
                CornerRadius::same(r),
                color,
            );
            painter.rect_filled(
                Rect::from_min_size(pos2(rect.left() + side * 0.57, top.y), vec2(w, h)),
                CornerRadius::same(r),
                color,
            );
        }
        Icon::Prev => {
            let r = (side * 0.04) as u8;
            painter.rect_filled(
                Rect::from_min_size(pt(rect, 0.20, 0.22), vec2(side * 0.085, side * 0.56)),
                CornerRadius::same(r),
                color,
            );
            poly(painter, rect, &[(0.78, 0.22), (0.78, 0.78), (0.35, 0.50)], color);
        }
        Icon::Next => {
            let r = (side * 0.04) as u8;
            painter.rect_filled(
                Rect::from_min_size(pt(rect, 0.715, 0.22), vec2(side * 0.085, side * 0.56)),
                CornerRadius::same(r),
                color,
            );
            poly(painter, rect, &[(0.22, 0.22), (0.22, 0.78), (0.65, 0.50)], color);
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_min_size(pt(rect, 0.25, 0.25), Vec2::splat(side * 0.50)),
                CornerRadius::same((side * 0.09) as u8),
                color,
            );
        }
        Icon::VolumeLow | Icon::VolumeHigh => {
            poly(
                painter,
                rect,
                &[(0.12, 0.39), (0.29, 0.39), (0.50, 0.20), (0.50, 0.80), (0.29, 0.61), (0.12, 0.61)],
                color,
            );
            let w = (width * 0.85).max(1.2);
            arc(painter, rect, (0.47, 0.50), 0.20, -52.0, 52.0, Stroke::new(w, color));
            if icon == Icon::VolumeHigh {
                arc(painter, rect, (0.47, 0.50), 0.37, -52.0, 52.0, Stroke::new(w, color));
            }
        }
        Icon::VolumeMute => {
            poly(
                painter,
                rect,
                &[(0.10, 0.39), (0.26, 0.39), (0.46, 0.20), (0.46, 0.80), (0.26, 0.61), (0.10, 0.61)],
                color,
            );
            let w = (width * 0.9).max(1.2);
            let s = Stroke::new(w, color);
            painter.line_segment([pt(rect, 0.60, 0.38), pt(rect, 0.86, 0.62)], s);
            painter.line_segment([pt(rect, 0.86, 0.38), pt(rect, 0.60, 0.62)], s);
        }
        Icon::Folder => {
            closed_path(
                painter,
                rect,
                &[(0.12, 0.80), (0.12, 0.24), (0.40, 0.24), (0.49, 0.36), (0.88, 0.36), (0.88, 0.80)],
                Stroke::new(width, color),
            );
        }
        Icon::FilePlus => {
            closed_path(
                painter,
                rect,
                &[(0.24, 0.12), (0.58, 0.12), (0.78, 0.32), (0.78, 0.88), (0.24, 0.88)],
                Stroke::new(width, color),
            );
            path(painter, rect, &[(0.58, 0.12), (0.58, 0.32), (0.78, 0.32)], Stroke::new(width, color));
            let s = Stroke::new(width, color);
            painter.line_segment([pt(rect, 0.37, 0.61), pt(rect, 0.65, 0.61)], s);
            painter.line_segment([pt(rect, 0.51, 0.47), pt(rect, 0.51, 0.75)], s);
        }
        Icon::Playlist => {
            let s = Stroke::new(width, color);
            for (y, x1) in [(0.28, 0.86), (0.50, 0.86), (0.72, 0.66)] {
                painter.line_segment([pt(rect, 0.32, y), pt(rect, x1, y)], s);
                painter.circle_filled(pt(rect, 0.15, y), width * 0.85, color);
            }
        }
        Icon::Fullscreen => {
            let s = Stroke::new(width, color);
            for (cx, cy, sx, sy) in [(0.20, 0.20, 1.0, 1.0), (0.80, 0.20, -1.0, 1.0), (0.20, 0.80, 1.0, -1.0), (0.80, 0.80, -1.0, -1.0)] {
                painter.line_segment([pt(rect, cx, cy), pt(rect, cx + 0.20 * sx, cy)], s);
                painter.line_segment([pt(rect, cx, cy), pt(rect, cx, cy + 0.20 * sy)], s);
            }
        }
        Icon::FullscreenExit => {
            let s = Stroke::new(width, color);
            for (cx, cy, sx, sy) in [(0.38, 0.38, -1.0, -1.0), (0.62, 0.38, 1.0, -1.0), (0.38, 0.62, -1.0, 1.0), (0.62, 0.62, 1.0, 1.0)] {
                painter.line_segment([pt(rect, cx, cy), pt(rect, cx + 0.20 * sx, cy)], s);
                painter.line_segment([pt(rect, cx, cy), pt(rect, cx, cy + 0.20 * sy)], s);
            }
        }
        Icon::Tune => {
            let s = Stroke::new(width, color);
            for (y, knob) in [(0.28, 0.62), (0.50, 0.38), (0.72, 0.70)] {
                painter.line_segment([pt(rect, 0.14, y), pt(rect, 0.86, y)], s);
                painter.circle_filled(pt(rect, knob, y), side * 0.085, color);
            }
        }
        Icon::Close => {
            let s = Stroke::new(width, color);
            painter.line_segment([pt(rect, 0.26, 0.26), pt(rect, 0.74, 0.74)], s);
            painter.line_segment([pt(rect, 0.74, 0.26), pt(rect, 0.26, 0.74)], s);
        }
        Icon::Trash => {
            let s = Stroke::new(width, color);
            painter.line_segment([pt(rect, 0.16, 0.28), pt(rect, 0.84, 0.28)], s);
            path(painter, rect, &[(0.38, 0.28), (0.38, 0.16), (0.62, 0.16), (0.62, 0.28)], s);
            path(painter, rect, &[(0.26, 0.28), (0.31, 0.86), (0.69, 0.86), (0.74, 0.28)], s);
            painter.line_segment([pt(rect, 0.42, 0.42), pt(rect, 0.44, 0.72)], Stroke::new(width * 0.85, color));
            painter.line_segment([pt(rect, 0.58, 0.42), pt(rect, 0.56, 0.72)], Stroke::new(width * 0.85, color));
        }
        Icon::Music => {
            let s = Stroke::new(width * 1.1, color);
            painter.line_segment([pt(rect, 0.40, 0.24), pt(rect, 0.40, 0.70)], s);
            painter.line_segment([pt(rect, 0.74, 0.18), pt(rect, 0.74, 0.64)], s);
            painter.line_segment([pt(rect, 0.40, 0.24), pt(rect, 0.74, 0.18)], Stroke::new(width * 1.9, color));
            painter.circle_filled(pt(rect, 0.31, 0.72), side * 0.115, color);
            painter.circle_filled(pt(rect, 0.65, 0.66), side * 0.115, color);
        }
        Icon::Video => {
            let s = Stroke::new(width, color);
            painter.rect_stroke(
                Rect::from_min_max(pt(rect, 0.10, 0.22), pt(rect, 0.90, 0.78)),
                CornerRadius::same((side * 0.09) as u8),
                s,
                StrokeKind::Inside,
            );
            poly(painter, rect, &[(0.41, 0.36), (0.41, 0.64), (0.65, 0.50)], color);
        }
        Icon::Replay => {
            let w = (width * 0.95).max(1.2);
            let s = Stroke::new(w, color);
            arc(painter, rect, (0.50, 0.52), 0.31, -50.0, 250.0, s);
            // Наконечник стрелки на верхнем конце дуги.
            let tip = pt(rect, 0.50 + 0.31 * (-50.0_f32).to_radians().cos(), 0.52 + 0.31 * (-50.0_f32).to_radians().sin());
            poly(
                painter,
                rect,
                &[(0.66, 0.16), (0.84, 0.30), (0.63, 0.38)],
                color,
            );
            let _ = tip;
        }
        Icon::Plus => {
            let s = Stroke::new(width * 1.05, color);
            painter.line_segment([pt(rect, 0.50, 0.20), pt(rect, 0.50, 0.80)], s);
            painter.line_segment([pt(rect, 0.20, 0.50), pt(rect, 0.80, 0.50)], s);
        }
        Icon::Check => {
            path(painter, rect, &[(0.20, 0.52), (0.41, 0.73), (0.80, 0.28)], Stroke::new(width * 1.1, color));
        }
        Icon::Warning => {
            closed_path(painter, rect, &[(0.50, 0.14), (0.90, 0.84), (0.10, 0.84)], Stroke::new(width, color));
            let s = Stroke::new(width, color);
            painter.line_segment([pt(rect, 0.50, 0.38), pt(rect, 0.50, 0.60)], s);
            painter.circle_filled(pt(rect, 0.50, 0.72), width * 0.72, color);
        }
        Icon::Info => {
            painter.circle_stroke(pt(rect, 0.50, 0.50), side * 0.36, Stroke::new(width, color));
            let s = Stroke::new(width, color);
            painter.line_segment([pt(rect, 0.50, 0.46), pt(rect, 0.50, 0.68)], s);
            painter.circle_filled(pt(rect, 0.50, 0.32), width * 0.72, color);
        }
    }
}

/// Квадратная кнопка-иконка с подсветкой и всплывающей подсказкой.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, tooltip: &str, active: bool) -> Response {
    icon_button_ex(ui, icon, size, tooltip, active, true)
}

/// Вариант с возможностью отключить кнопку.
pub fn icon_button_ex(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    tooltip: &str,
    active: bool,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let hovered = enabled && resp.hovered();
    let bg = if active {
        ACCENT_SOFT()
    } else if hovered {
        CARD_HOVER()
    } else {
        TRANSPARENT()
    };
    let painter = ui.painter();
    if bg != TRANSPARENT() {
        painter.rect_filled(rect, CornerRadius::same((size * 0.30) as u8), bg);
    }
    let color = if !enabled {
        TEXT_MUTED().gamma_multiply(0.65)
    } else if active {
        ACCENT_LIGHT()
    } else if hovered {
        TEXT()
    } else {
        TEXT_DIM()
    };
    draw_icon(painter, icon, rect.shrink(size * 0.27), color, size * 0.085);

    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

/// Ширина кнопки с текстом и опциональной иконкой (для центрирования рядов).
pub fn button_width(ui: &Ui, text: &str, icon: Option<Icon>) -> f32 {
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::semibold(14.0), TEXT());
    let icon_w = if icon.is_some() { 17.0 + 8.0 } else { 0.0 };
    32.0 + galley.size().x + icon_w
}

/// Ширина чипа формата (для центрирования рядов).
pub fn chip_width(ui: &Ui, text: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::medium(12.0), theme::TEXT_SOFT());
    galley.size().x + 20.0
}

/// Основная кнопка с акцентной заливкой.
pub fn primary_button(ui: &mut Ui, text: &str, icon: Option<Icon>, height: f32) -> Response {
    button_impl(ui, text, icon, height, ButtonKind::Primary, true)
}

/// Второстепенная кнопка с тёмной заливкой и рамкой.
pub fn secondary_button(ui: &mut Ui, text: &str, icon: Option<Icon>, height: f32) -> Response {
    button_impl(ui, text, icon, height, ButtonKind::Secondary, true)
}


enum ButtonKind {
    Primary,
    Secondary,
}

fn button_impl(ui: &mut Ui, text: &str, icon: Option<Icon>, height: f32, kind: ButtonKind, enabled: bool) -> Response {
    let font = theme::semibold(14.0);
    let text_color = match kind {
        ButtonKind::Primary => Color32::WHITE,
        _ => TEXT(),
    };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), text_color);
    let icon_w = if icon.is_some() { 17.0 + 8.0 } else { 0.0 };
    let width = 32.0 + galley.size().x + icon_w;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let painter = ui.painter();

    let (bg, border, fg) = match kind {
        ButtonKind::Primary => {
            let bg = if !enabled {
                ACCENT_DEEP().gamma_multiply(0.5)
            } else if pressed {
                ACCENT_DEEP()
            } else if hovered {
                ACCENT_LIGHT()
            } else {
                ACCENT()
            };
            (bg, Stroke::NONE, text_color)
        }
        ButtonKind::Secondary => {
            let bg = if pressed {
                theme::CARD_ACTIVE()
            } else if hovered {
                CARD_HOVER()
            } else {
                CARD()
            };
            (bg, Stroke::new(1.0, if hovered { ACCENT() } else { theme::BORDER() }), text_color)
        }
    };

    let radius = CornerRadius::same((height * 0.34).min(14.0) as u8);
    painter.rect_filled(rect, radius, bg);
    if border != Stroke::NONE {
        painter.rect_stroke(rect, radius, border, StrokeKind::Inside);
    }
    let content_w = icon_w + galley.size().x;
    let start_x = rect.center().x - content_w * 0.5;
    if let Some(ic) = icon {
        draw_icon(
            painter,
            ic,
            Rect::from_center_size(pos2(start_x + 8.5, rect.center().y), Vec2::splat(17.0)),
            fg,
            1.9,
        );
    }
    painter.galley(
        pos2(start_x + icon_w, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );

    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    resp
}

/// Неинтерактивная плашка-«чип» (например, список форматов).
pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::medium(12.0), color);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(galley.size().x + 20.0, 26.0),
        Sense::hover(),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(13), theme::CARD());
    painter.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(1.0, theme::BORDER_SOFT()),
        StrokeKind::Inside,
    );
    painter.galley(
        pos2(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
    resp
}

/// Логотип: скруглённый квадрат с симметричной волной и центрированным «play».
pub fn draw_logo(painter: &Painter, rect: Rect) {
    let side = rect.width().min(rect.height());
    let rect = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let radius = CornerRadius::same((side * 0.28) as u8);
    painter.rect_filled(rect, radius, ACCENT());
    // Мягкий блик в верхней части.
    let highlight = Rect::from_min_size(rect.min + vec2(side * 0.10, side * 0.08), vec2(side * 0.80, side * 0.42));
    painter.rect_filled(highlight, CornerRadius::same((side * 0.22) as u8), Color32::from_rgba_unmultiplied(255, 255, 255, 18));

    // Две зеркальные дуги волны по бокам от треугольника.
    let wave_color = Color32::from_rgba_unmultiplied(255, 255, 255, 160);
    let stroke = Stroke::new(side * 0.062, wave_color);
    arc(painter, rect, (0.50, 0.50), 0.34, -42.0, 42.0, stroke);
    arc(painter, rect, (0.50, 0.50), 0.34, 138.0, 222.0, stroke);

    // Оптически отцентрированный треугольник «play».
    let tri = Rect::from_center_size(rect.center(), Vec2::splat(side * 0.36));
    poly(painter, tri, &[(0.30, 0.16), (0.30, 0.84), (0.92, 0.50)], Color32::WHITE);
}

/// Большая круглая кнопка Play/Pause для панели управления.
pub fn play_button(ui: &mut Ui, playing: bool, paused: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let painter = ui.painter();
    let center = rect.center();
    // Внешнее свечение при наведении.
    if hovered {
        painter.circle_filled(center, size * 0.56, Color32::from_rgba_unmultiplied(92, 140, 255, 34));
    }
    let bg = if pressed {
        ACCENT_DEEP()
    } else if hovered {
        ACCENT_LIGHT()
    } else {
        ACCENT()
    };
    painter.circle_filled(center, size * 0.46, bg);
    let icon = if playing && !paused { Icon::Pause } else { Icon::Play };
    let icon_rect = Rect::from_center_size(center + if icon == Icon::Play { vec2(size * 0.035, 0.0) } else { Vec2::ZERO }, Vec2::splat(size * 0.50));
    draw_icon(painter, icon, icon_rect, Color32::WHITE, size * 0.06);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
