//! Кастомные слайдеры: полоса перемотки и регулятор громкости.

use eframe::egui::{
    Color32, CornerRadius, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::theme::{ACCENT, ACCENT_LIGHT, CARD_ACTIVE, TEXT, TEXT_DIM, TEXT_MUTED, TRACK};

#[derive(Debug, Clone, Copy, Default)]
pub struct SeekBarResult {
    /// Время под курсором (для подсказки), если курсор над полосой.
    pub hover_time: Option<f64>,
    /// Новое время, на которое хочет перемотать пользователь.
    pub seek: Option<f64>,
    pub active: bool,
}

/// Полоса перемотки с перетаскиванием, кликом и подсказкой времени.
pub fn seek_bar(
    ui: &mut Ui,
    position: f64,
    duration: f64,
    seek_drag: &mut Option<f64>,
    enabled: bool,
) -> SeekBarResult {
    let height = 26.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let mut result = SeekBarResult::default();
    let track = Rect::from_min_max(
        pos2(rect.left() + 8.0, rect.center().y - 3.0),
        pos2(rect.right() - 8.0, rect.center().y + 3.0),
    );
    let width = track.width().max(1.0);

    let frac_from_x = |x: f32| ((x - track.left()) / width).clamp(0.0, 1.0) as f64;

    if enabled && duration > 0.0 {
        if resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                *seek_drag = Some(frac_from_x(pos.x) * duration);
                result.active = true;
            }
        }
        if resp.drag_stopped() {
            if let Some(target) = seek_drag.take() {
                result.seek = Some(target);
            }
            result.active = true;
        }
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                result.seek = Some(frac_from_x(pos.x) * duration);
                result.active = true;
            }
        }
        if resp.hovered() || resp.dragged() {
            if let Some(pos) = resp.hover_pos().or_else(|| resp.interact_pointer_pos()) {
                if seek_drag.is_none() {
                    result.hover_time = Some(frac_from_x(pos.x) * duration);
                }
            }
        }
    }

    let frac = if let Some(preview) = *seek_drag {
        if duration > 0.0 { (preview / duration).clamp(0.0, 1.0) } else { 0.0 }
    } else if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hot = enabled && (resp.hovered() || resp.dragged());
    let bar_h = if hot { 7.0 } else { 5.0 };
    let bar = Rect::from_center_size(rect.center(), vec2(width, bar_h));
    let painter = ui.painter();

    painter.rect_filled(bar, CornerRadius::same((bar_h * 0.5) as u8), TRACK());

    // Точка под курсором (при наведении, пока не тащим).
    if let Some(hover) = result.hover_time {
        if duration > 0.0 {
            let hx = track.left() + (hover / duration) as f32 * width;
            painter.circle_filled(pos2(hx, rect.center().y), 3.0, TEXT_DIM());
        }
    }

    let knob_x = track.left() + frac as f32 * width;
    if frac > 0.0 {
        let fill = Rect::from_min_max(bar.min, pos2(knob_x.max(bar.left() + bar_h * 0.5), bar.max.y));
        let color = if enabled { ACCENT() } else { TEXT_MUTED() };
        painter.rect_filled(fill, CornerRadius::same((bar_h * 0.5) as u8), color);
    }

    let knob_r = if !enabled { 0.0 } else if resp.dragged() { 7.5 } else if hot { 7.0 } else { 5.5 };
    if knob_r > 0.0 {
        let center = pos2(knob_x, rect.center().y);
        if hot {
            painter.circle_filled(center, knob_r + 5.0, Color32::from_rgba_unmultiplied(92, 140, 255, 38));
        }
        painter.circle_filled(center, knob_r, TEXT());
        if hot {
            painter.circle_stroke(center, knob_r, Stroke::new(1.5, ACCENT_LIGHT()));
        }
    }

    if enabled {
        let cursor = if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::PointingHand };
        let _ = resp.on_hover_cursor(cursor);
    }
    result
}

/// Компактный регулятор громкости. Возвращает новое значение 0..1 при изменении.
pub fn volume_slider(ui: &mut Ui, value: f32, width: f32, enabled: bool) -> Option<f32> {
    let height = 22.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let inset = 7.0;
    let track = Rect::from_min_max(
        pos2(rect.left() + inset, rect.center().y - 2.5),
        pos2(rect.right() - inset, rect.center().y + 2.5),
    );
    let w = track.width().max(1.0);
    let value = value.clamp(0.0, 1.0);

    let mut new_value = None;
    if enabled && (resp.dragged() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            new_value = Some(((pos.x - track.left()) / w).clamp(0.0, 1.0));
        }
    }
    let visual = new_value.unwrap_or(value);
    let hot = enabled && (resp.hovered() || resp.dragged());
    let painter = ui.painter();

    painter.rect_filled(track, CornerRadius::same(3), TRACK());
    if visual > 0.0 {
        let fill = Rect::from_min_max(track.min, pos2(track.left() + visual * w, track.max.y));
        painter.rect_filled(fill, CornerRadius::same(3), if enabled { ACCENT() } else { TEXT_MUTED() });
    }
    let knob_x = track.left() + visual * w;
    let r = if resp.dragged() { 6.5 } else if hot { 6.0 } else { 5.0 };
    if enabled {
        if hot {
            painter.circle_filled(pos2(knob_x, rect.center().y), r + 4.0, Color32::from_rgba_unmultiplied(92, 140, 255, 36));
        }
        painter.circle_filled(pos2(knob_x, rect.center().y), r, TEXT());
    }

    if enabled {
        let cursor = if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::PointingHand };
        let _ = resp.on_hover_cursor(cursor);
    }
    new_value
}

/// Тонкая вертикальная разделительная линия.
pub fn v_divider(ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(13.0, height), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [pos2(x, rect.top() + 4.0), pos2(x, rect.bottom() - 4.0)],
        Stroke::new(1.0, crate::theme::BORDER_SOFT()),
    );
}

/// Фон сцены с мягким градиентом (несколько прямоугольников с прозрачностью).
pub fn paint_stage_background(painter: &eframe::egui::Painter, rect: Rect, radius: u8) {
    let cr = CornerRadius::same(radius);
    painter.rect_filled(rect, cr, crate::theme::STAGE());
    // Верхний левый «отсвет».
    let glow = Rect::from_min_size(rect.min, vec2(rect.width() * 0.7, rect.height() * 0.6));
    let mut mesh = eframe::egui::Mesh::default();
    let c0 = Color32::from_rgba_unmultiplied(40, 70, 140, 26);
    let c1 = Color32::from_rgba_unmultiplied(40, 70, 140, 0);
    mesh.colored_vertex(glow.left_top(), c0);
    mesh.colored_vertex(glow.right_top(), c1);
    mesh.colored_vertex(glow.right_bottom(), c1);
    mesh.colored_vertex(glow.left_bottom(), c0);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(eframe::egui::Shape::mesh(mesh));
    painter.rect_stroke(rect, cr, Stroke::new(1.0, crate::theme::BORDER_SOFT()), StrokeKind::Inside);
    let _ = (ACCENT(), CARD_ACTIVE());
}
