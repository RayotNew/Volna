//! Volna — локальный медиаплеер для аудио и видео.
//!
//! Точка входа: настраивает окно, иконку и запускает eframe/egui.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;
mod icons;
mod mpv;
mod settings;
mod theme;
mod ui;
mod widgets;

use std::sync::Arc;

use eframe::egui;

use app::VolnaApp;
use settings::Settings;

fn main() -> eframe::Result {
    let initial_settings = Settings::load();
    let title = i18n::strings(initial_settings.language).window_title.to_string();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_app_id("volna-player")
            .with_inner_size([1280.0, 780.0])
            .with_min_inner_size([980.0, 620.0])
            .with_icon(Arc::new(make_icon(64))),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Volna",
        options,
        Box::new(|cc| Ok(Box::new(VolnaApp::new(cc, initial_settings)))),
    )
}

/// Рисует иконку приложения (скруглённый квадрат с градиентом и треугольником Play).
fn make_icon(size: u32) -> egui::IconData {
    let n = size as usize;
    let mut rgba = vec![0u8; n * n * 4];
    let from = [92.0f32, 140.0, 255.0];
    let to = [155.0f32, 110.0, 255.0];

    let inside_rounded = |x: f32, y: f32| -> bool {
        let half = 0.46f32;
        let r = 0.26f32;
        let qx = (x - 0.5).abs() - (half - r);
        let qy = (y - 0.5).abs() - (half - r);
        let dx = qx.max(0.0);
        let dy = qy.max(0.0);
        (dx * dx + dy * dy).sqrt() + qx.max(qy).min(0.0) - r <= 0.0
    };
    let inside_triangle = |x: f32, y: f32| -> bool {
        // Треугольник вершинами (0.36, 0.27), (0.36, 0.73), (0.72, 0.50).
        let (ax, ay) = (0.36f32, 0.27f32);
        let (bx, by) = (0.36f32, 0.73f32);
        let (cx, cy) = (0.73f32, 0.50f32);
        let sign = |px: f32, py: f32, qx: f32, qy: f32, rx: f32, ry: f32| {
            (px - rx) * (qy - ry) - (qx - rx) * (py - ry)
        };
        let d1 = sign(x, y, ax, ay, bx, by);
        let d2 = sign(x, y, bx, by, cx, cy);
        let d3 = sign(x, y, cx, cy, ax, ay);
        let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
        let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
        !(has_neg && has_pos)
    };

    let samples = 3;
    for py in 0..n {
        for px in 0..n {
            let mut acc = [0.0f32; 4];
            for sy in 0..samples {
                for sx in 0..samples {
                    let x = (px as f32 + (sx as f32 + 0.5) / samples as f32) / n as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / samples as f32) / n as f32;
                    if inside_rounded(x, y) {
                        let mut c = [
                            from[0] + (to[0] - from[0]) * x,
                            from[1] + (to[1] - from[1]) * x,
                            from[2] + (to[2] - from[2]) * x,
                            255.0,
                        ];
                        if inside_triangle(x, y) {
                            c = [255.0, 255.0, 255.0, 255.0];
                        }
                        for k in 0..4 {
                            acc[k] += c[k];
                        }
                    }
                }
            }
            let total = (samples * samples) as f32;
            let idx = (py * n + px) * 4;
            rgba[idx] = (acc[0] / total).round() as u8;
            rgba[idx + 1] = (acc[1] / total).round() as u8;
            rgba[idx + 2] = (acc[2] / total).round() as u8;
            rgba[idx + 3] = (acc[3] / total).round() as u8;
        }
    }

    egui::IconData { rgba, width: size, height: size }
}
