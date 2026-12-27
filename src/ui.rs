//! Отрисовка интерфейса Volna: панели, сцена, плейлист, элементы управления.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, CentralPanel, Color32, Context, CornerRadius, FontId, Frame, Id, Label,
    Layout, Margin, Order, Painter, Panel, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use eframe::egui::epaint::text::Galley;
use eframe::egui::load::SizedTexture;

use crate::app::{PlaylistItem, VolnaApp, APP_NAME};
use crate::settings::{Language, SettingsSection, ThemeMode};
use crate::i18n::files_word;
use crate::icons::{self, Icon};
use crate::theme::{
    self, ACCENT, ACCENT_2, ACCENT_DEEP, ACCENT_LIGHT, ACCENT_SOFT, BG, BG_DEEP, BORDER, BORDER_SOFT, CARD_HOVER, CARD,
    DANGER, DANGER_SOFT, PANEL, SUCCESS, TEXT, TEXT_DIM, TEXT_MUTED, TEXT_SOFT, TRACK, TRANSPARENT,
};
use crate::widgets;

const SPEEDS: [f64; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

impl VolnaApp {
    // -----------------------------------------------------------------------
    // Вспомогательные данные
    // -----------------------------------------------------------------------

    pub(crate) fn current_item(&self) -> Option<&PlaylistItem> {
        self.current.and_then(|i| self.playlist.get(i))
    }

    fn is_cover_art(&self) -> bool {
        self.video_codec
            .as_deref()
            .map(|c| theme::codec_label(c, self.settings.language) == self.tr().cover)
            .unwrap_or(false)
    }

    /// Строка с технической информацией: разрешение, кодеки.
    fn meta_line(&self) -> String {
        let item = self.current_item();
        if !self.has_video || self.is_cover_art() {
            let mut parts = vec![self.tr().audio.to_string()];
            let codec = self
                .audio_codec
                .as_deref()
                .map(|c| theme::codec_label(c, self.settings.language))
                .filter(|s| !s.is_empty())
                .or_else(|| item.map(|it| it.ext.to_uppercase()))
                .unwrap_or_default();
            if !codec.is_empty() {
                parts.push(codec);
            }
            return parts.join(" · ");
        }
        let mut parts = vec![format!("{}×{}", self.video_dims.0, self.video_dims.1)];
        let vcodec = self
            .video_codec
            .as_deref()
            .map(|c| theme::codec_label(c, self.settings.language))
            .filter(|s| !s.is_empty())
            .or_else(|| item.map(|it| it.ext.to_uppercase()))
            .unwrap_or_default();
        if !vcodec.is_empty() {
            parts.push(vcodec);
        }
        if let Some(acodec) = self.audio_codec.as_deref().map(|c| theme::codec_label(c, self.settings.language)) {
            if !acodec.is_empty() {
                parts.push(acodec);
            }
        }
        parts.join(" · ")
    }

    fn meta_line_with_size(&self) -> String {
        let base = self.meta_line();
        match self.current_item() {
            Some(item) => {
                let size = theme::format_size(item.size, self.settings.language);
                if base.is_empty() { size } else { format!("{base} · {size}") }
            }
            None => base,
        }
    }

    // -----------------------------------------------------------------------
    // Каркас окна
    // -----------------------------------------------------------------------

    pub(crate) fn ui_windowed(&mut self, root: &mut Ui) {
        self.top_bar(root);
        if self.show_playlist {
            self.playlist_panel(root);
        }
        self.bottom_bar(root);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG())
                    .inner_margin(Margin { left: 18, right: 18, top: 12, bottom: 12 }),
            )
            .show(root, |ui| {
                let rect = ui.available_rect_before_wrap();
                self.stage(ui, rect, false);
            });
    }

    pub(crate) fn ui_fullscreen(&mut self, root: &mut Ui) {
        CentralPanel::default()
            .frame(Frame::new().fill(Color32::from_rgb(0, 0, 0)).inner_margin(Margin::ZERO))
            .show(root, |ui| {
                let rect = ui.available_rect_before_wrap();
                self.stage(ui, rect, true);
            });
        let ctx = root.ctx().clone();
        self.fullscreen_overlays(&ctx);
    }

    // -----------------------------------------------------------------------
    // Верхняя панель
    // -----------------------------------------------------------------------

    fn top_bar(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        Panel::top("volna_top")
            .exact_size(62.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(PANEL())
                    .stroke(Stroke::new(1.0, BORDER_SOFT()))
                    .inner_margin(Margin { left: 18, right: 12, top: 0, bottom: 0 }),
            )
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    // Бренд: логотип, а справа от него — название и подпись,
                    // выровненные по вертикальному центру логотипа.
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                    icons::draw_logo(ui.painter(), logo_rect);
                    let center_y = logo_rect.center().y;
                    let brand_font = theme::semibold(19.0);
                    let sub_font = theme::medium(11.0);
                    let brand_galley = ui.painter().layout_no_wrap(APP_NAME.to_string(), brand_font, TEXT());
                    let sub_galley = ui.painter().layout_no_wrap(
                        self.tr().app_subtitle.to_string(),
                        sub_font,
                        TEXT_MUTED(),
                    );
                    let text_w = brand_galley.size().x.max(sub_galley.size().x);
                    // Высота блока = название + небольшой зазор + подпись.
                    let text_h = brand_galley.size().y + sub_galley.size().y;
                    let brand_left = logo_rect.right() + 10.0;
                    let brand_rect = Rect::from_min_size(
                        pos2(brand_left, center_y - text_h * 0.5),
                        vec2(text_w, text_h),
                    );
                    let _ = ui.allocate_rect(brand_rect, Sense::hover());
                    let brand_pos = pos2(brand_left, brand_rect.top());
                    ui.painter().galley(brand_pos, brand_galley, TEXT());
                    let sub_pos = pos2(brand_left, brand_rect.top() + text_h * 0.5);
                    ui.painter().galley(sub_pos, sub_galley, TEXT_MUTED());

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let fs = icons::icon_button(
                            ui,
                            if self.fullscreen { Icon::FullscreenExit } else { Icon::Fullscreen },
                            36.0,
                            self.tr().fullscreen_tooltip,
                            false,
                        );
                        let settings = icons::icon_button(ui, Icon::Tune, 36.0, self.tr().settings, self.settings_open);
                        let playlist = icons::icon_button(
                            ui,
                            Icon::Playlist,
                            36.0,
                            self.tr().playlist_tooltip,
                            self.show_playlist,
                        );
                        widgets::v_divider(ui, 26.0);
                        let folder = icons::secondary_button(ui, self.tr().folder, Some(Icon::Folder), 36.0);
                        let file = icons::primary_button(ui, self.tr().file, Some(Icon::FilePlus), 36.0);

                        if file.clicked() {
                            self.open_file_dialog();
                        }
                        if folder.clicked() {
                            self.open_folder_dialog();
                        }
                        if playlist.clicked() {
                            self.show_playlist = !self.show_playlist;
                        }
                        if fs.clicked() {
                            self.toggle_fullscreen(&ctx);
                        }
                        if settings.clicked() {
                            self.settings_open = !self.settings_open;
                        }

                    });
                });
            });
    }

    // -----------------------------------------------------------------------
    // Плейлист
    // -----------------------------------------------------------------------

    fn playlist_panel(&mut self, root: &mut Ui) {
        Panel::right("volna_playlist")
            .exact_size(312.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(PANEL())
                    .stroke(Stroke::new(1.0, BORDER_SOFT()))
                    .inner_margin(Margin::ZERO),
            )
            .show(root, |ui| {
                // Фиксируем три зоны: шапка, прокручиваемый список и подвал.
                // Это не даёт отступам сдвинуть счётчик файлов за границу панели.
                let panel = ui.max_rect();
                let header_h = 54.0;
                let footer_h = 38.0;
                let header_rect = Rect::from_min_max(
                    panel.min,
                    pos2(panel.right(), panel.top() + header_h),
                );
                let footer_rect = Rect::from_min_max(
                    pos2(panel.left(), panel.bottom() - footer_h),
                    panel.max,
                );
                let body_rect = Rect::from_min_max(
                    pos2(panel.left(), header_rect.bottom()),
                    pos2(panel.right(), footer_rect.top()),
                );

                ui.scope_builder(
                    UiBuilder::new().max_rect(header_rect).layout(Layout::top_down(Align::Min)),
                    |ui| {
                        Frame::new()
                            .inner_margin(Margin { left: 16, right: 10, top: 12, bottom: 10 })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add(Label::new(
                                        RichText::new(self.tr().playlist).font(theme::semibold(16.0)).color(TEXT()),
                                    ).selectable(false));
                                    let count_text = self.playlist.len().to_string();
                                    let galley = ui.painter().layout_no_wrap(
                                        count_text,
                                        theme::semibold(11.5),
                                        ACCENT_LIGHT(),
                                    );
                                    let (chip_rect, _) = ui.allocate_exact_size(
                                        vec2((galley.size().x + 16.0).max(26.0), 22.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(chip_rect, CornerRadius::same(11), ACCENT_SOFT());
                                    ui.painter().galley(
                                        pos2(
                                            chip_rect.center().x - galley.size().x * 0.5,
                                            chip_rect.center().y - galley.size().y * 0.5,
                                        ),
                                        galley,
                                        ACCENT_LIGHT(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let clear = icons::icon_button_ex(
                                            ui,
                                            Icon::Trash,
                                            32.0,
                                            self.tr().clear_playlist,
                                            false,
                                            !self.playlist.is_empty(),
                                        );
                                        let add = icons::icon_button(ui, Icon::Plus, 32.0, self.tr().add_files, false);
                                        if add.clicked() {
                                            self.add_files_dialog();
                                        }
                                        if clear.clicked() {
                                            self.clear_playlist();
                                        }
                                    });
                                });
                            });
                    },
                );

                let divider = Stroke::new(1.0, BORDER_SOFT());
                for y in [header_rect.bottom(), footer_rect.top()] {
                    ui.painter().line_segment(
                        [pos2(panel.left() + 1.0, y), pos2(panel.right() - 1.0, y)],
                        divider,
                    );
                }

                let mut play_idx: Option<usize> = None;
                let mut remove_idx: Option<usize> = None;
                let mut add_clicked = false;
                let anim_time = self.anim_time;
                let active = self.playing && !self.paused;
                let current = self.current;

                ui.scope_builder(
                    UiBuilder::new().max_rect(body_rect).layout(Layout::top_down(Align::Min)),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt("volna_playlist_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.add_space(8.0);
                                if self.playlist.is_empty() {
                                    ui.add_space(24.0);
                                    ui.vertical_centered(|ui| {
                                        let (r, _) = ui.allocate_exact_size(Vec2::splat(66.0), Sense::hover());
                                        ui.painter().circle_filled(r.center(), 33.0, CARD());
                                        ui.painter().circle_stroke(
                                            r.center(),
                                            33.0,
                                            Stroke::new(1.0, BORDER()),
                                        );
                                        icons::draw_icon(
                                            ui.painter(),
                                            Icon::Playlist,
                                            r.shrink(19.0),
                                            TEXT_MUTED(),
                                            2.0,
                                        );
                                        ui.add_space(14.0);
                                        ui.add(Label::new(
                                            RichText::new(self.tr().playlist_empty).font(theme::semibold(15.0)).color(TEXT_SOFT()),
                                        ).selectable(false));
                                        ui.add(Label::new(
                                            RichText::new(self.tr().playlist_empty_hint)
                                                .font(theme::regular(12.5))
                                                .color(TEXT_MUTED()),
                                        ).selectable(false));
                                        ui.add_space(12.0);
                                        if icons::secondary_button(ui, self.tr().add_files, Some(Icon::Plus), 36.0).clicked() {
                                            add_clicked = true;
                                        }
                                    });
                                } else {
                                    for idx in 0..self.playlist.len() {
                                        let item = &self.playlist[idx];
                                        let is_current = current == Some(idx);
                                        let (rect, resp) = ui.allocate_exact_size(
                                            vec2(ui.available_width(), 58.0),
                                            Sense::click(),
                                        );
                                        let row = Rect::from_min_max(
                                            pos2(rect.left() + 8.0, rect.top() + 2.0),
                                            pos2(rect.right() - 8.0, rect.bottom() - 2.0),
                                        );
                                        let hovered = resp.hovered();
                                        let painter = ui.painter().clone();

                                        let bg = if is_current {
                                            ACCENT_SOFT()
                                        } else if hovered {
                                            CARD()
                                        } else {
                                            TRANSPARENT()
                                        };
                                        if bg != TRANSPARENT() {
                                            painter.rect_filled(row, CornerRadius::same(11), bg);
                                        }
                                        if is_current {
                                            painter.rect_filled(
                                                Rect::from_min_size(
                                                    pos2(row.left(), row.top() + 9.0),
                                                    vec2(3.0, row.height() - 18.0),
                                                ),
                                                CornerRadius::same(2),
                                                ACCENT(),
                                            );
                                        }

                                        let zone_center = pos2(row.left() + 21.0, row.center().y);
                                        if is_current {
                                            let heights: [f32; 3] = if active {
                                                [
                                                    6.0 + 8.0 * ((anim_time * 5.1) as f32).sin().abs(),
                                                    6.0 + 8.0 * ((anim_time * 4.1 + 1.7) as f32).sin().abs(),
                                                    6.0 + 8.0 * ((anim_time * 6.3 + 3.1) as f32).sin().abs(),
                                                ]
                                            } else {
                                                [7.0, 12.0, 8.0]
                                            };
                                            for (b, h) in heights.iter().enumerate() {
                                                let x = zone_center.x - 6.0 + b as f32 * 5.0;
                                                painter.rect_filled(
                                                    Rect::from_min_max(
                                                        pos2(x, zone_center.y + 8.0 - h),
                                                        pos2(x + 3.0, zone_center.y + 8.0),
                                                    ),
                                                    CornerRadius::same(2),
                                                    ACCENT_LIGHT(),
                                                );
                                            }
                                        } else {
                                            painter.text(
                                                zone_center,
                                                Align2::CENTER_CENTER,
                                                format!("{}", idx + 1),
                                                theme::medium(12.0),
                                                TEXT_MUTED(),
                                            );
                                        }

                                        let text_x = row.left() + 42.0;
                                        let remove_w = 30.0;
                                        let max_text_w = (row.width() - 42.0 - remove_w - 4.0).max(40.0);
                                        let title_color = if is_current { TEXT() } else { TEXT_SOFT() };
                                        let title = elide(&painter, &item.name, theme::semibold(13.5), title_color, max_text_w);
                                        painter.galley(pos2(text_x, row.center().y - 18.0), title, title_color);

                                        let sub = format!(
                                            "{} · {}",
                                            if item.is_video() { self.tr().video } else { self.tr().audio },
                                            theme::format_size(item.size, self.settings.language)
                                        );
                                        let sub_galley = elide(&painter, &sub, theme::medium(11.5), TEXT_MUTED(), max_text_w);
                                        painter.galley(pos2(text_x, row.center().y + 3.0), sub_galley, TEXT_MUTED());

                                        let rm_rect = Rect::from_center_size(
                                            pos2(row.right() - 19.0, row.center().y),
                                            Vec2::splat(26.0),
                                        );
                                        let rm_resp = ui.interact(
                                            rm_rect,
                                            ui.scope_id().with(("volna_playlist_remove", idx)),
                                            Sense::click(),
                                        );
                                        if hovered || is_current || rm_resp.hovered() {
                                            let color = if rm_resp.hovered() { DANGER() } else { TEXT_MUTED() };
                                            if rm_resp.hovered() {
                                                ui.painter().rect_filled(
                                                    rm_rect,
                                                    CornerRadius::same(8),
                                                    DANGER_SOFT(),
                                                );
                                            }
                                            icons::draw_icon(ui.painter(), Icon::Close, rm_rect.shrink(8.0), color, 1.8);
                                        }

                                        if rm_resp.clicked() {
                                            remove_idx = Some(idx);
                                        } else if resp.clicked() {
                                            play_idx = Some(idx);
                                        }
                                    }
                                }
                                ui.add_space(8.0);
                            });
                    },
                );

                // Подвал с итоговым счётчиком всегда видим и не выходит за границы.
                let total_size: u64 = self.playlist.iter().map(|i| i.size).sum();
                let n = self.playlist.len();
                let summary = if n == 0 {
                    self.tr().playlist_empty.to_string()
                } else {
                    format!("{} {} · {}", n, files_word(n, self.settings.language), theme::format_size(total_size, self.settings.language))
                };
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(footer_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(16.0);
                        ui.add(
                            Label::new(
                                RichText::new(summary).font(theme::medium(12.0)).color(TEXT_DIM()),
                            )
                            .selectable(false),
                        );
                    },
                );

                if let Some(idx) = remove_idx {
                    self.remove_from_playlist(idx);
                } else if let Some(idx) = play_idx {
                    self.play_index(idx);
                } else if add_clicked {
                    self.add_files_dialog();
                }
            });
    }

    // -----------------------------------------------------------------------
    // Нижняя панель управления
    // -----------------------------------------------------------------------

    fn bottom_bar(&mut self, root: &mut Ui) {
        Panel::bottom("volna_bottom")
            .exact_size(100.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(PANEL())
                    .stroke(Stroke::new(1.0, BORDER_SOFT()))
                    .inner_margin(Margin { left: 20, right: 20, top: 8, bottom: 8 }),
            )
            .show(root, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                self.controls_card(ui, false);
            });
    }

    fn controls_card(&mut self, ui: &mut Ui, compact: bool) {
        let full_w = ui.available_width();

        // --- Полоса перемотки и время ---
        let row_h = 26.0;
        let (row_rect, _) = ui.allocate_exact_size(vec2(full_w, row_h), Sense::hover());
        let time_w = 48.0;
        let gap = 10.0;
        let bar_w = (full_w - time_w * 2.0 - gap * 2.0).max(80.0);
        let left_rect = Rect::from_min_size(row_rect.min, vec2(time_w, row_h));
        let bar_rect = Rect::from_min_size(pos2(row_rect.left() + time_w + gap, row_rect.top()), vec2(bar_w, row_h));
        let right_rect = Rect::from_min_size(pos2(bar_rect.right() + gap, row_rect.top()), vec2(time_w, row_h));

        let pos = self.position;
        let dur = self.duration;
        let enabled = self.playing && dur > 0.0;
        let mut drag = self.seek_drag;
        let seek_result = ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(bar_rect)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| widgets::seek_bar(ui, pos, dur, &mut drag, enabled),
            )
            .inner;
        self.seek_drag = drag;
        if let Some(target) = seek_result.seek {
            self.seek_to(target);
        }

        let shown_time = self.seek_drag.or(seek_result.hover_time).unwrap_or(pos);
        let highlight_time = self.seek_drag.is_some() || seek_result.hover_time.is_some();
        let painter = ui.painter();
        painter.text(
            pos2(left_rect.right() - 2.0, row_rect.center().y),
            Align2::RIGHT_CENTER,
            theme::format_time(shown_time),
            theme::medium(12.0),
            if highlight_time { ACCENT_LIGHT() } else { TEXT_SOFT() },
        );
        let dur_text = if dur > 0.0 { theme::format_time(dur) } else { "--:--".to_string() };
        painter.text(
            pos2(right_rect.left() + 2.0, row_rect.center().y),
            Align2::LEFT_CENTER,
            dur_text,
            theme::medium(12.0),
            TEXT_DIM(),
        );

        ui.add_space(6.0);

        // --- Три колонки фиксированной ширины: метаданные / транспорт / звук ---
        let ctrl_h = 46.0;
        let (ctrl_rect, _) = ui.allocate_exact_size(vec2(full_w, ctrl_h), Sense::hover());
        let col_w = full_w / 3.0;
        let meta_rect = Rect::from_min_max(
            ctrl_rect.min,
            pos2(ctrl_rect.left() + col_w - 8.0, ctrl_rect.bottom()),
        );
        let transport_rect = Rect::from_min_size(
            pos2(ctrl_rect.left() + col_w, ctrl_rect.top()),
            vec2(col_w, ctrl_h),
        );
        let audio_rect = Rect::from_min_size(
            pos2(ctrl_rect.left() + col_w * 2.0, ctrl_rect.top()),
            vec2(full_w - col_w * 2.0, ctrl_h),
        );

        // Левая колонка: название и метаданные.
        ui.scope_builder(
            UiBuilder::new().max_rect(meta_rect).layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(2.0);
                let (title, meta, title_color) = match self.current_item() {
                    Some(item) => {
                        let meta = if self.playing || self.eof {
                            self.meta_line_with_size()
                        } else {
                            format!("{} · {}", item.ext.to_uppercase(), theme::format_size(item.size, self.settings.language))
                        };
                        let color = if self.playing || self.eof { TEXT() } else { TEXT_SOFT() };
                        (item.name.clone(), meta, color)
                    }
                    None => (
                        self.tr().nothing_playing.to_string(),
                        self.tr().open_file_to_start.to_string(),
                        TEXT_DIM(),
                    ),
                };
                ui.add(
                    Label::new(RichText::new(title).font(theme::semibold(14.0)).color(title_color))
                        .truncate()
                        .selectable(false),
                );
                ui.add(
                    Label::new(RichText::new(meta).font(theme::medium(11.5)).color(TEXT_DIM()))
                        .truncate()
                        .selectable(false),
                );
            },
        );

        // Центральная колонка: транспорт, строго по центру окна/панели.
        let has_items = !self.playlist.is_empty();
        let stop_enabled = self.playing || self.eof || self.error.is_some();
        let mut actions = (false, false, false, false);
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(transport_rect)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                let group_w = 38.0 + 6.0 + 48.0 + 6.0 + 38.0 + 4.0 + 34.0;
                let lead = ((col_w - group_w) * 0.5).max(0.0);
                ui.add_space(lead);
                ui.spacing_mut().item_spacing.x = 6.0;

                let prev = icons::icon_button_ex(ui, Icon::Prev, 38.0, self.tr().prev_tooltip, false, has_items);
                let play = icons::play_button(ui, self.playing, self.paused, 48.0);
                let next = icons::icon_button_ex(ui, Icon::Next, 38.0, self.tr().next_tooltip, false, has_items);
                let stop = icons::icon_button_ex(ui, Icon::Stop, 34.0, self.tr().stop_tooltip, false, stop_enabled);
                actions = (prev.clicked(), play.clicked(), next.clicked(), stop.clicked());
            },
        );
        if actions.0 { self.prev_track(); }
        if actions.1 { self.toggle_play(); }
        if actions.2 { self.next_track(); }
        if actions.3 { self.stop_playback(); }

        // Правая колонка: громкость и скорость, выровнены по правому краю.
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(audio_rect)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;

                let speed_text = theme::format_speed(self.speed, self.settings.language);
                egui::ComboBox::from_id_salt(if compact { "volna_speed_fs" } else { "volna_speed_win" })
                    .selected_text(
                        RichText::new(speed_text).font(theme::semibold(12.5)).color(TEXT()),
                    )
                    .width(64.0)
                    .show_ui(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for sp in SPEEDS {
                            let selected = (self.speed - sp).abs() < 0.01;
                            let text = RichText::new(theme::format_speed(sp, self.settings.language))
                                .font(theme::medium(13.0))
                                .color(if selected { TEXT() } else { TEXT_SOFT() });
                            if ui.selectable_label(selected, text).clicked() {
                                self.set_speed(sp);
                                ui.close();
                            }
                        }
                    });

                widgets::v_divider(ui, 22.0);

                let right_w = audio_rect.width();
                if right_w >= 250.0 {
                    ui.add(
                        Label::new(
                            RichText::new(format!("{:.0}%", self.volume))
                                .font(theme::medium(11.5))
                                .color(TEXT_DIM()),
                        )
                        .selectable(false),
                    );
                }
                let slider_w = if right_w >= 290.0 {
                    92.0
                } else if right_w >= 245.0 {
                    66.0
                } else {
                    46.0
                };
                let volume_frac = (self.volume / 100.0) as f32;
                if let Some(v) = widgets::volume_slider(ui, volume_frac, slider_w, true) {
                    self.set_volume(v as f64 * 100.0);
                }
                let mute_icon = if self.muted || self.volume <= 0.0 {
                    Icon::VolumeMute
                } else if self.volume < 50.0 {
                    Icon::VolumeLow
                } else {
                    Icon::VolumeHigh
                };
                let mute = icons::icon_button(ui, mute_icon, 34.0, self.tr().mute_tooltip, self.muted);
                if mute.clicked() {
                    self.toggle_mute();
                }
            },
        );
    }

    // -----------------------------------------------------------------------
    // Сцена (центральная область)
    // -----------------------------------------------------------------------

    fn stage(&mut self, ui: &mut Ui, stage_rect: Rect, fullscreen: bool) {
        if stage_rect.width() < 20.0 || stage_rect.height() < 20.0 {
            return;
        }
        let ctx = ui.ctx().clone();
        let radius = if fullscreen { 0 } else { 18 };
        let painter = ui.painter().clone();
        widgets::paint_stage_background(&painter, stage_rect, radius);

        // Подготавливаем/обновляем видеокадр до отрисовки.
        self.sync_video_surface(&ctx, stage_rect);

        let stage_resp = ui.interact(stage_rect, ui.scope_id().with("volna_stage"), Sense::click());

        if self.error.is_some() {
            self.draw_error(ui, stage_rect, fullscreen);
        } else if self.current.is_none() {
            self.draw_welcome(ui, stage_rect);
        } else if self.playing {
            if self.has_video {
                self.draw_video_stage(ui, stage_rect, fullscreen);
            } else if self.loading {
                self.draw_loading(ui, stage_rect);
            } else {
                self.draw_audio(ui, stage_rect);
            }
        } else if self.eof {
            if self.has_video {
                self.draw_video_frame_only(ui, stage_rect, fullscreen);
            }
            self.draw_ended(ui, stage_rect, fullscreen);
        } else {
            self.draw_ready(ui, stage_rect);
        }

        // Клик по сцене: пауза / продолжение, двойной клик — полный экран.
        let over_controls = self.fullscreen
            && ctx
                .pointer_latest_pos()
                .map(|p| self.controls_rect.contains(p))
                .unwrap_or(false);
        if self.playing && !over_controls {
            if stage_resp.double_clicked() {
                self.pending_stage_click = None;
                self.toggle_fullscreen(&ctx);
            } else if stage_resp.clicked() {
                self.pending_stage_click = Some(Instant::now());
            }
        }
    }

    fn draw_video_frame_only(&self, ui: &mut Ui, stage_rect: Rect, fullscreen: bool) {
        let Some(texture) = &self.video_tex else { return };
        let aspect = if self.video_dims.0 > 0 && self.video_dims.1 > 0 {
            self.video_dims.0 as f32 / self.video_dims.1 as f32
        } else {
            16.0 / 9.0
        };
        let avail = if fullscreen { stage_rect } else { stage_rect.shrink(1.0) };
        let fit = fit_rect(avail, aspect);
        let radius = if fullscreen { 0 } else { 16 };
        egui::Image::new(SizedTexture::new(texture.id(), texture.resolution_vec2()))
            .corner_radius(CornerRadius::same(radius))
            .paint_at(ui, fit);
    }

    fn draw_video_stage(&mut self, ui: &mut Ui, stage_rect: Rect, fullscreen: bool) {
        if self.video_tex.is_some() {
            self.draw_video_frame_only(ui, stage_rect, fullscreen);
        } else {
            self.draw_loading_with_text(ui, stage_rect, self.tr().loading_video);
        }

        if !fullscreen {
            self.draw_video_pill(ui, stage_rect);
        }

        if self.buffering && self.video_tex.is_some() {
            let painter = ui.painter();
            let center = stage_rect.center();
            let card = Rect::from_center_size(center, vec2(176.0, 48.0));
            painter.rect_filled(card, CornerRadius::same(14), Color32::from_rgba_unmultiplied(6, 9, 15, 210));
            draw_spinner(painter, pos2(card.left() + 28.0, center.y), 10.0, self.anim_time, ACCENT_LIGHT());
            painter.text(
                pos2(card.left() + 50.0, center.y),
                Align2::LEFT_CENTER,
                self.tr().buffering,
                theme::medium(13.0),
                TEXT(),
            );
        }
    }

    fn draw_video_pill(&self, ui: &mut Ui, stage_rect: Rect) {
        let Some(item) = self.current_item() else { return };
        let meta = self.meta_line_with_size();
        let painter = ui.painter();
        let max_w = (stage_rect.width() - 32.0).max(160.0);
        let title_g = elide(painter, &item.name, theme::semibold(13.5), TEXT(), (max_w - 24.0).max(80.0));
        let meta_g = elide(painter, &meta, theme::medium(11.5), TEXT_DIM(), (max_w - 24.0).max(80.0));
        let w = title_g.size().x.max(meta_g.size().x) + 24.0;
        let title_h = title_g.size().y;
        let h = 8.0 + title_h + 2.0 + meta_g.size().y + 8.0;
        let rect = Rect::from_min_size(stage_rect.left_top() + vec2(16.0, 16.0), vec2(w, h));
        painter.rect_filled(rect, CornerRadius::same(12), Color32::from_rgba_unmultiplied(6, 9, 15, 190));
        painter.galley(pos2(rect.left() + 12.0, rect.top() + 8.0), title_g, TEXT());
        painter.galley(
            pos2(rect.left() + 12.0, rect.top() + 8.0 + title_h + 2.0),
            meta_g,
            TEXT_DIM(),
        );
    }

    fn draw_audio(&mut self, ui: &mut Ui, stage_rect: Rect) {
        let Some(item) = self.current_item().cloned() else { return };
        let active = self.playing && !self.paused;
        let col_w = (stage_rect.width() - 40.0).clamp(260.0, 640.0);
        let art = (stage_rect.height() * 0.38).clamp(96.0, 228.0).min(col_w * 0.55);
        let content_h = art + 160.0;
        let top = ((stage_rect.height() - content_h) * 0.5).clamp(8.0, 120.0);
        let scope_rect = Rect::from_min_size(
            pos2(stage_rect.center().x - col_w * 0.5, stage_rect.top()),
            vec2(col_w, stage_rect.height()),
        );

        let meta = self.meta_line_with_size();
        ui.scope_builder(
            UiBuilder::new().max_rect(scope_rect).layout(Layout::top_down(Align::Center)),
            |ui| {
                ui.add_space(top);
                let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(art), Sense::hover());
                let painter = ui.painter().clone();
                draw_audio_art(&painter, art_rect, self.anim_time, active);

                ui.add_space(16.0);
                ui.add(
                    Label::new(
                        RichText::new(item.name.clone())
                            .font(theme::semibold(22.0))
                            .color(TEXT()),
                    )
                    .truncate()
                    .selectable(false),
                );
                ui.add_space(2.0);
                ui.add(
                    Label::new(
                        RichText::new(meta)
                            .font(theme::medium(13.0))
                            .color(ACCENT_LIGHT()),
                    )
                    .truncate()
                    .selectable(false),
                );
                ui.add_space(14.0);
                let viz_w = 340.0_f32.min((col_w - 48.0).max(60.0));
                let (viz_rect, _) = ui.allocate_exact_size(vec2(viz_w, 46.0), Sense::hover());
                draw_visualizer(ui.painter(), viz_rect, self.anim_time, active);
                ui.add_space(10.0);
                ui.add(
                    Label::new(
                        RichText::new(self.tr().audio_hint)
                            .font(theme::regular(12.0))
                            .color(TEXT_MUTED()),
                    )
                    .selectable(false),
                );
            },
        );
    }

    fn draw_loading(&self, ui: &mut Ui, stage_rect: Rect) {
        self.draw_loading_with_text(ui, stage_rect, self.tr().opening_file);
    }

    fn draw_loading_with_text(&self, ui: &mut Ui, stage_rect: Rect, text: &str) {
        let painter = ui.painter();
        let center = stage_rect.center();
        draw_spinner(painter, pos2(center.x, center.y - 18.0), 17.0, self.anim_time, ACCENT_LIGHT());
        painter.text(
            pos2(center.x, center.y + 26.0),
            Align2::CENTER_CENTER,
            text,
            theme::semibold(15.0),
            TEXT_SOFT(),
        );
        if let Some(item) = self.current_item() {
            let g = elide(painter, &item.name, theme::regular(12.5), TEXT_MUTED(), (stage_rect.width() - 80.0).max(100.0));
            painter.galley(pos2(center.x - g.size().x * 0.5, center.y + 46.0), g, TEXT_MUTED());
        }
    }

    // -----------------------------------------------------------------------
    // Сцена: приветствие, ошибка, завершение, готовность
    // -----------------------------------------------------------------------

    fn draw_welcome(&mut self, ui: &mut Ui, stage_rect: Rect) {
        let col_w = (stage_rect.width() - 48.0).clamp(300.0, 820.0);
        let has_backend_error = self.backend_error.is_some();
        let content_h = if has_backend_error { 450.0 } else { 350.0 };
        let top = ((stage_rect.height() - content_h) * 0.5).clamp(8.0, 140.0);
        let scope_rect = Rect::from_min_size(
            pos2(stage_rect.center().x - col_w * 0.5, stage_rect.top()),
            vec2(col_w, stage_rect.height()),
        );
        let mut open_file = false;
        let mut open_folder = false;

        ui.scope_builder(
            UiBuilder::new().max_rect(scope_rect).layout(Layout::top_down(Align::Center)),
            |ui| {
                ui.add_space(top);
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(74.0), Sense::hover());
                icons::draw_logo(ui.painter(), logo_rect);
                ui.add_space(10.0);
                ui.add(Label::new(
                    RichText::new(APP_NAME).font(theme::semibold(44.0)).color(TEXT()),
                ).selectable(false));
                ui.add_space(2.0);
                ui.add(Label::new(
                    RichText::new(self.tr().welcome_tagline)
                        .font(theme::medium(15.5))
                        .color(TEXT_DIM()),
                ).selectable(false));
                ui.add_space(20.0);

                centered_row(
                    ui,
                    col_w,
                    10.0,
                    &[
                        icons::button_width(ui, self.tr().open_file_btn, Some(Icon::FilePlus)),
                        icons::button_width(ui, self.tr().open_folder_btn, Some(Icon::Folder)),
                    ],
                    |ui| {
                        if icons::primary_button(ui, self.tr().open_file_btn, Some(Icon::FilePlus), 44.0).clicked() {
                            open_file = true;
                        }
                        if icons::secondary_button(ui, self.tr().open_folder_btn, Some(Icon::Folder), 44.0).clicked() {
                            open_folder = true;
                        }
                    },
                );
                ui.add_space(20.0);

                let video_chips = ["MP4", "MKV", "WebM", "AVI", "MOV", "MPEG-TS"];
                let audio_chips = ["MP3", "FLAC", "WAV", "OGG", "Opus", "AAC", "M4A"];
                let v_widths: Vec<f32> = video_chips.iter().map(|l| icons::chip_width(ui, l)).collect();
                let a_widths: Vec<f32> = audio_chips.iter().map(|l| icons::chip_width(ui, l)).collect();
                centered_row(ui, col_w, 6.0, &v_widths, |ui| {
                    for label in video_chips {
                        icons::chip(ui, label, TEXT_SOFT());
                    }
                });
                ui.add_space(6.0);
                centered_row(ui, col_w, 6.0, &a_widths, |ui| {
                    for label in audio_chips {
                        icons::chip(ui, label, TEXT_SOFT());
                    }
                });
                ui.add_space(12.0);
                ui.add(Label::new(
                    RichText::new(self.tr().drop_hint)
                        .font(theme::regular(12.5))
                        .color(TEXT_MUTED()),
                ).selectable(false));

                if let Some(err) = &self.backend_error {
                    ui.add_space(14.0);
                    Frame::new()
                        .fill(DANGER_SOFT())
                        .corner_radius(CornerRadius::same(12))
                        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 107, 129, 90)))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(560.0);
                            ui.horizontal(|ui| {
                                icons::draw_icon(ui.painter(), Icon::Warning, Rect::from_center_size(pos2(ui.cursor().left() + 9.0, ui.cursor().top() + 10.0), Vec2::splat(18.0)), DANGER(), 2.0);
                                ui.add_space(24.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.add(Label::new(
                                        RichText::new(self.tr().backend_error_title)
                                            .font(theme::semibold(13.5))
                                            .color(TEXT()),
                                    ).selectable(false));
                                    let short = err.lines().next().unwrap_or(self.tr().backend_error_missing);
                                    ui.add(Label::new(
                                        RichText::new(format!(
                                            "{} {}", short, self.tr().backend_error_details
                                        ))
                                        .font(theme::regular(12.0))
                                        .color(TEXT_SOFT()),
                                    ).selectable(false));
                                });
                            });
                        });
                }
            },
        );

        if open_file {
            self.open_file_dialog();
        }
        if open_folder {
            self.open_folder_dialog();
        }
    }

    fn draw_error(&mut self, ui: &mut Ui, stage_rect: Rect, fullscreen: bool) {
        let Some(error) = self.error.clone() else { return };
        let painter = ui.painter().clone();
        painter.rect_filled(
            stage_rect,
            CornerRadius::same(if fullscreen { 0 } else { 18 }),
            Color32::from_black_alpha(145),
        );

        let card_w = (stage_rect.width() - 48.0).clamp(280.0, 520.0);
        let inner_w = card_w - 44.0;
        let scope_h = stage_rect.height().min(360.0);
        let scope_rect = Rect::from_center_size(stage_rect.center(), vec2(card_w, scope_h));
        let mut retry = false;
        let mut close = false;

        ui.scope_builder(
            UiBuilder::new().max_rect(scope_rect).layout(Layout::top_down(Align::Center)),
            |ui| {
                ui.add_space(((scope_h - 330.0) * 0.5).max(12.0));
                Frame::new()
                    .fill(CARD())
                    .corner_radius(CornerRadius::same(18))
                    .stroke(Stroke::new(1.0, BORDER()))
                    .inner_margin(Margin { left: 22, right: 22, top: 22, bottom: 22 })
                    .shadow(egui::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(58.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 29.0, DANGER_SOFT());
                        ui.painter().circle_stroke(
                            r.center(),
                            29.0,
                            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 107, 129, 90)),
                        );
                        icons::draw_icon(ui.painter(), Icon::Warning, r.shrink(16.0), DANGER(), 2.2);
                        ui.add_space(12.0);
                        ui.add(Label::new(
                            RichText::new(self.tr().error_title)
                                .font(theme::semibold(20.0))
                                .color(TEXT()),
                        ).truncate().selectable(false));
                        ui.add_space(2.0);
                        ui.add(
                            Label::new(
                                RichText::new(error.title.clone())
                                    .font(theme::medium(13.0))
                                    .color(TEXT_SOFT()),
                            )
                            .truncate()
                            .selectable(false),
                        );
                        ui.add_space(10.0);
                        Frame::new()
                            .fill(BG_DEEP())
                            .corner_radius(CornerRadius::same(12))
                            .stroke(Stroke::new(1.0, BORDER_SOFT()))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(inner_w - 24.0);
                                ScrollArea::vertical()
                                    .id_salt("volna_error_details")
                                    .max_height(112.0)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        ui.add(Label::new(
                                            RichText::new(error.details.clone())
                                                .font(theme::regular(12.5))
                                                .color(TEXT_DIM()),
                                        ).selectable(false));
                                    });
                            });
                        ui.add_space(14.0);
                        centered_row(
                            ui,
                            inner_w,
                            10.0,
                            &[
                                icons::button_width(ui, self.tr().replay, Some(Icon::Replay)),
                                icons::button_width(ui, self.tr().close, Some(Icon::Close)),
                            ],
                            |ui| {
                                if icons::primary_button(ui, self.tr().replay, Some(Icon::Replay), 40.0).clicked() {
                                    retry = true;
                                }
                                if icons::secondary_button(ui, self.tr().close, Some(Icon::Close), 40.0).clicked() {
                                    close = true;
                                }
                            },
                        );
                    });
            },
        );

        if retry {
            if let Some(idx) = self.current {
                self.play_index(idx);
            }
        } else if close {
            self.error = None;
            self.playing = false;
            self.clear_video();
        }
    }

    fn draw_ended(&mut self, ui: &mut Ui, stage_rect: Rect, fullscreen: bool) {
        let Some(item) = self.current_item().cloned() else { return };
        let painter = ui.painter().clone();
        painter.rect_filled(
            stage_rect,
            CornerRadius::same(if fullscreen { 0 } else { 18 }),
            Color32::from_black_alpha(150),
        );

        let has_next = self.playlist.len() > 1;
        let card_w = (stage_rect.width() - 48.0).clamp(280.0, 440.0);
        let inner_w = card_w - 44.0;
        let scope_h = stage_rect.height().min(300.0);
        let scope_rect = Rect::from_center_size(stage_rect.center(), vec2(card_w, scope_h));
        let mut replay = false;
        let mut next = false;

        ui.scope_builder(
            UiBuilder::new().max_rect(scope_rect).layout(Layout::top_down(Align::Center)),
            |ui| {
                ui.add_space(((scope_h - 230.0) * 0.5).max(12.0));
                Frame::new()
                    .fill(CARD())
                    .corner_radius(CornerRadius::same(18))
                    .stroke(Stroke::new(1.0, BORDER()))
                    .inner_margin(Margin { left: 22, right: 22, top: 22, bottom: 22 })
                    .shadow(egui::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(58.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 29.0, Color32::from_rgba_unmultiplied(30, 70, 58, 220));
                        ui.painter().circle_stroke(
                            r.center(),
                            29.0,
                            Stroke::new(1.0, Color32::from_rgba_unmultiplied(74, 222, 160, 100)),
                        );
                        icons::draw_icon(ui.painter(), Icon::Check, r.shrink(16.0), SUCCESS(), 2.4);
                        ui.add_space(12.0);
                        ui.add(Label::new(
                            RichText::new(self.tr().ended)
                                .font(theme::semibold(20.0))
                                .color(TEXT()),
                        ).truncate().selectable(false));
                        ui.add_space(3.0);
                        ui.add(
                            Label::new(RichText::new(item.name.clone()).font(theme::regular(13.0)).color(TEXT_DIM()))
                                .truncate()
                                .selectable(false),
                        );
                        ui.add_space(18.0);
                        let replay_w = icons::button_width(ui, self.tr().replay, Some(Icon::Replay));
                        let next_w = if has_next {
                            Some(icons::button_width(ui, self.tr().next, Some(Icon::Next)))
                        } else {
                            None
                        };
                        let widths: Vec<f32> = match next_w {
                            Some(w) => vec![replay_w, w],
                            None => vec![replay_w],
                        };
                        centered_row(ui, inner_w, 10.0, &widths, |ui| {
                            if icons::primary_button(ui, self.tr().replay, Some(Icon::Replay), 42.0).clicked() {
                                replay = true;
                            }
                            if has_next
                                && icons::secondary_button(ui, self.tr().next, Some(Icon::Next), 42.0).clicked()
                            {
                                next = true;
                            }
                        });
                    });
            },
        );

        if replay {
            if let Some(idx) = self.current {
                self.play_index(idx);
            }
        } else if next {
            self.next_track();
        }
    }

    fn draw_ready(&mut self, ui: &mut Ui, stage_rect: Rect) {
        let Some(item) = self.current_item().cloned() else { return };
        let col_w = (stage_rect.width() - 56.0).clamp(300.0, 540.0);
        let top = ((stage_rect.height() - 232.0) * 0.5).clamp(8.0, 100.0);
        let scope_rect = Rect::from_min_size(
            pos2(stage_rect.center().x - col_w * 0.5, stage_rect.top()),
            vec2(col_w, stage_rect.height()),
        );
        let mut start = false;

        ui.scope_builder(
            UiBuilder::new().max_rect(scope_rect).layout(Layout::top_down(Align::Center)),
            |ui| {
                ui.add_space(top);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(68.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 34.0, ACCENT_SOFT());
                ui.painter().circle_stroke(r.center(), 34.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(92, 140, 255, 110)));
                icons::draw_icon(
                    ui.painter(),
                    if item.is_video() { Icon::Video } else { Icon::Music },
                    r.shrink(19.0),
                    ACCENT_LIGHT(),
                    2.0,
                );
                ui.add_space(14.0);
                ui.add(
                    Label::new(RichText::new(item.name.clone()).font(theme::semibold(22.0)).color(TEXT()))
                        .truncate()
                        .selectable(false),
                );
                ui.add_space(3.0);
                ui.add(Label::new(
                    RichText::new(format!(
                        "{} · {} · {}",
                        if item.is_video() { self.tr().video } else { self.tr().audio },
                        theme::format_size(item.size, self.settings.language),
                        self.tr().ready_hint_suffix
                    ))
                    .font(theme::medium(13.0))
                    .color(TEXT_DIM()),
                ).selectable(false));
                ui.add_space(18.0);
                if icons::primary_button(ui, self.tr().play, Some(Icon::Play), 44.0).clicked() {
                    start = true;
                }
                ui.add_space(10.0);
                ui.add(Label::new(
                    RichText::new(self.tr().ready_hint)
                        .font(theme::regular(12.0))
                        .color(TEXT_MUTED()),
                ).selectable(false));
            },
        );

        if start {
            if let Some(idx) = self.current {
                self.play_index(idx);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Полноэкранные оверлеи
    // -----------------------------------------------------------------------

    fn fullscreen_overlays(&mut self, ctx: &Context) {
        let now = Instant::now();
        let idle = now.duration_since(self.last_pointer_activity);
        let pointer_over = ctx
            .pointer_latest_pos()
            .map(|p| self.controls_rect.contains(p))
            .unwrap_or(false);
        let visible = !self.playing
            || self.paused
            || self.loading
            || self.error.is_some()
            || idle < Duration::from_secs(3)
            || pointer_over;
        let alpha = ctx.animate_bool_with_time(Id::unique("volna_fs_controls"), visible, 0.22);
        if alpha <= 0.005 {
            return;
        }

        // Плашка с названием в левом верхнем углу.
        if let Some(item) = self.current_item() {
            if self.playing || self.eof {
                let title = item.name.clone();
                let meta = self.meta_line_with_size();
                let max_title_w = (ctx.content_rect().width() * 0.52).clamp(220.0, 860.0);
                egui::Area::new(Id::unique("volna_fs_title"))
                    .order(Order::Foreground)
                    .anchor(Align2::LEFT_TOP, [22.0, 22.0])
                    .interactable(false)
                    .show(ctx, |ui| {
                        ui.set_opacity(alpha);
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(8, 12, 20, 212))
                            .corner_radius(CornerRadius::same(14))
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(70, 95, 140, 110)))
                            .inner_margin(Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (lr, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                    icons::draw_logo(ui.painter(), lr);
                                    ui.add_space(2.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        let painter = ui.painter().clone();
                                        let g = elide(&painter, &title, theme::semibold(14.5), TEXT(), max_title_w);
                                        let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                                        ui.painter().galley(r.min, g, TEXT());
                                        let meta_g = elide(&painter, &meta, theme::medium(11.5), TEXT_DIM(), max_title_w);
                                        let (mr, _) = ui.allocate_exact_size(meta_g.size(), Sense::hover());
                                        ui.painter().galley(mr.min, meta_g, TEXT_DIM());
                                    });
                                });
                            });
                    });
            }
        }

        // Плавающая панель управления внизу.
        let screen = ctx.content_rect();
        let card_w = (screen.width() - 64.0).clamp(360.0, 1060.0);
        let inner_w = card_w - 36.0;
        let area = egui::Area::new(Id::unique("volna_fs_controls"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -22.0])
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                ui.set_width(card_w);
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(12, 18, 29, 236))
                    .corner_radius(CornerRadius::same(18))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(70, 95, 140, 160)))
                    .inner_margin(Margin { left: 18, right: 18, top: 10, bottom: 10 })
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 26,
                        spread: 0,
                        color: Color32::from_black_alpha(130),
                    })
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        self.controls_card(ui, true);
                    });
            });
        self.controls_rect = area.response.rect;
    }

    // -----------------------------------------------------------------------
    // Уведомления и drag & drop
    // -----------------------------------------------------------------------

    /// Окно настроек: язык, тема и расширяемые разделы для будущих параметров.
    pub(crate) fn settings_window(&mut self, ctx: &Context) {
        if !self.settings_open {
            return;
        }
        let tr = self.tr();
        let title = tr.settings.to_string();
        let mut close = false;
        let mut new_lang = None;
        let mut new_theme = None;
        let mut new_section = None;
        let lang = self.settings.language;
        let theme = self.settings.theme;
        let section = self.settings_section;

        egui::Window::new(title)
            .id(Id::unique("volna_settings_window"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(640.0)
            .default_height(400.0)
            .frame(
                Frame::new()
                    .fill(CARD())
                    .corner_radius(CornerRadius::same(16))
                    .stroke(Stroke::new(1.0, BORDER()))
                    .inner_margin(Margin::same(16))
                    .shadow(egui::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 0,
                        color: Color32::from_black_alpha(140),
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let sidebar_w = 148.0;
                    let content_w = 440.0;

                    // Левое меню разделов (легко расширять новыми пунктами).
                    ui.allocate_ui_with_layout(vec2(sidebar_w, 312.0), Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for sec in SettingsSection::ALL {
                            let (rect, resp) = ui.allocate_exact_size(
                                vec2(sidebar_w, 36.0),
                                Sense::click(),
                            );
                            let active = sec == section;
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(10),
                                if active { ACCENT_SOFT() } else { TRANSPARENT() },
                            );
                            if active {
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        pos2(rect.left(), rect.top() + 7.0),
                                        vec2(3.0, rect.height() - 14.0),
                                    ),
                                    CornerRadius::same(2),
                                    ACCENT(),
                                );
                            }
                            ui.painter().text(
                                pos2(rect.left() + 14.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                sec.title(lang),
                                theme::semibold(13.0),
                                if active { TEXT() } else { TEXT_SOFT() },
                            );
                            if resp.clicked() {
                                new_section = Some(sec);
                            }
                        }
                    });

                    // Разделитель
                    let (sep, _) = ui.allocate_exact_size(vec2(1.0, 312.0), Sense::hover());
                    ui.painter().rect_filled(sep, 0, BORDER_SOFT());

                    // Содержимое выбранного раздела
                    ui.allocate_ui_with_layout(vec2(content_w, 312.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(content_w - 12.0);
                        ui.add_space(4.0);
                        match section {
                            SettingsSection::Appearance => {
                                ui.add(Label::new(
                                    RichText::new(tr.settings_theme)
                                        .font(theme::semibold(13.5))
                                        .color(TEXT_MUTED()),
                                ).selectable(false));
                                ui.add_space(8.0);
                                for mode in ThemeMode::ALL {
                                    settings_option(ui, mode.label(lang), mode == theme, |clicked| {
                                        if clicked { new_theme = Some(mode); }
                                    });
                                }
                                ui.add_space(20.0);
                                ui.add(Label::new(
                                    RichText::new(tr.settings_language)
                                        .font(theme::semibold(13.5))
                                        .color(TEXT_MUTED()),
                                ).selectable(false));
                                ui.add_space(8.0);
                                for language in Language::ALL {
                                    settings_option(ui, language.label(), language == lang, |clicked| {
                                        if clicked { new_lang = Some(language); }
                                    });
                                }
                                ui.add_space(18.0);
                                ui.add(Label::new(
                                    RichText::new(tr.settings_apply_note)
                                        .font(theme::regular(11.5))
                                        .color(TEXT_DIM()),
                                ).selectable(false));
                            }
                            SettingsSection::Playback => {
                                ui.add(Label::new(
                                    RichText::new(tr.quality_title)
                                        .font(theme::semibold(13.5))
                                        .color(TEXT_MUTED()),
                                ).selectable(false));
                                ui.add_space(8.0);
                                for q in crate::app::VideoQuality::ALL {
                                    let selected = self.quality == q;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 44.0),
                                        Sense::click(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(10),
                                        if selected { ACCENT_SOFT() } else { CARD_HOVER() },
                                    );
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::same(10),
                                        Stroke::new(1.0, if selected { ACCENT() } else { BORDER() }),
                                        StrokeKind::Inside,
                                    );
                                    ui.painter().text(
                                        pos2(rect.left() + 14.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        q.label(),
                                        theme::semibold(13.5),
                                        if selected { TEXT() } else { TEXT_SOFT() },
                                    );
                                    ui.painter().text(
                                        pos2(rect.right() - 14.0, rect.center().y),
                                        Align2::RIGHT_CENTER,
                                        q.hint(lang),
                                        theme::regular(11.5),
                                        TEXT_DIM(),
                                    );
                                    if resp.clicked() && self.quality != q {
                                        self.quality = q;
                                        self.force_rerender = true;
                                    }
                                }
                                ui.add_space(16.0);
                                ui.add(Label::new(
                                    RichText::new(tr.quality_render)
                                        .font(theme::regular(11.5))
                                        .color(TEXT_DIM()),
                                ).selectable(false));
                            }
                            SettingsSection::Advanced => {
                                ui.add_space(40.0);
                                ui.add(Label::new(
                                    RichText::new(tr.settings_coming_soon)
                                        .font(theme::medium(13.0))
                                        .color(TEXT_DIM()),
                                ).selectable(false));
                                ui.add_space(18.0);
                                ui.add(Label::new(
                                    RichText::new(crate::i18n::fmt1(tr.about_fmt, env!("CARGO_PKG_VERSION")))
                                        .font(theme::regular(11.5))
                                        .color(TEXT_MUTED()),
                                ).selectable(false));
                            }
                        }
                    });
                });

                ui.add_space(10.0);
                let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(sep, 0, BORDER_SOFT());
                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icons::primary_button(ui, tr.settings_done, None, 34.0).clicked() {
                        close = true;
                    }
                });
            });

        if let Some(sec) = new_section { self.settings_section = sec; }
        if let Some(mode) = new_theme { self.set_theme(ctx, mode); }
        if let Some(language) = new_lang { self.set_language(ctx, language); }
        if close { self.settings_open = false; }
    }

    pub(crate) fn ui_overlays(&mut self, ctx: &Context) {
        // Всплывающее уведомление.
        if let Some(notice) = &self.notice {
            let elapsed = Instant::now().duration_since(notice.created).as_secs_f32();
            let alpha = if elapsed < 3.0 { 1.0 } else { (1.0 - (elapsed - 3.0)).clamp(0.0, 1.0) };
            if alpha > 0.01 {
                let text = notice.text.clone();
                let is_error = notice.error;
                egui::Area::new(Id::unique("volna_notice"))
                    .order(Order::Foreground)
                    .anchor(Align2::CENTER_TOP, [0.0, 76.0])
                    .interactable(false)
                    .show(ctx, |ui| {
                        ui.set_opacity(alpha);
                        Frame::new()
                            .fill(if is_error { DANGER_SOFT() } else { CARD() })
                            .corner_radius(CornerRadius::same(12))
                            .stroke(Stroke::new(
                                1.0,
                                if is_error {
                                    Color32::from_rgba_unmultiplied(255, 107, 129, 110)
                                } else {
                                    BORDER()
                                },
                            ))
                            .inner_margin(Margin::symmetric(14, 9))
                            .shadow(egui::Shadow {
                                offset: [0, 6],
                                blur: 20,
                                spread: 0,
                                color: Color32::from_black_alpha(120),
                            })
                            .show(ui, |ui| {
                                ui.set_max_width(600.0);
                                ui.horizontal(|ui| {
                                    let color = if is_error { DANGER() } else { ACCENT_LIGHT() };
                                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                    icons::draw_icon(ui.painter(), if is_error { Icon::Warning } else { Icon::Info }, ir, color, 2.0);
                                    ui.add(Label::new(
                                        RichText::new(text).font(theme::medium(13.0)).color(TEXT()),
                                    ).selectable(false));
                                });
                            });
                    });
            }
        }

        // Оверлей перетаскивания файлов.
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let screen = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("volna_drop_overlay")));
            painter.rect_filled(screen, 0, Color32::from_rgba_unmultiplied(6, 9, 15, 195));
            let border_rect = screen.shrink(22.0);
            painter.rect_stroke(
                border_rect,
                CornerRadius::same(22),
                Stroke::new(2.0, ACCENT()),
                StrokeKind::Inside,
            );
            let card = Rect::from_center_size(screen.center(), vec2(430.0, 172.0));
            painter.rect_filled(card, CornerRadius::same(20), CARD());
            painter.rect_stroke(card, CornerRadius::same(20), Stroke::new(1.0, BORDER()), StrokeKind::Inside);
            let icon_center = pos2(card.center().x, card.top() + 48.0);
            painter.circle_filled(icon_center, 25.0, ACCENT_SOFT());
            icons::draw_icon(
                &painter,
                Icon::FilePlus,
                Rect::from_center_size(icon_center, Vec2::splat(26.0)),
                ACCENT_LIGHT(),
                2.1,
            );
            painter.text(
                pos2(card.center().x, card.top() + 98.0),
                Align2::CENTER_CENTER,
                self.tr().drop_title,
                theme::semibold(18.0),
                TEXT(),
            );
            painter.text(
                pos2(card.center().x, card.top() + 126.0),
                Align2::CENTER_CENTER,
                self.tr().drop_subtitle,
                theme::regular(13.0),
                TEXT_DIM(),
            );
        }

        self.settings_window(ctx);
    }
}

// ---------------------------------------------------------------------------
// Вспомогательные функции рисования
// ---------------------------------------------------------------------------

fn fit_rect(container: Rect, aspect: f32) -> Rect {
    let c_aspect = container.width() / container.height().max(1.0);
    let size = if c_aspect > aspect {
        vec2(container.height() * aspect, container.height())
    } else {
        vec2(container.width(), container.width() / aspect.max(0.01))
    };
    Rect::from_center_size(container.center(), size)
}

/// Центрирует горизонтальный ряд заданной ширины внутри контейнера `row_width`.
fn centered_row(
    ui: &mut Ui,
    row_width: f32,
    spacing: f32,
    widths: &[f32],
    add_contents: impl FnOnce(&mut Ui),
) {
    let total: f32 = widths.iter().sum::<f32>()
        + spacing * widths.len().saturating_sub(1) as f32;
    let lead = ((row_width - total) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = spacing;
        ui.add_space(lead);
        add_contents(ui);
    });
}

/// Обрезает текст многоточием, если он не помещается в `max_width`.
fn elide(painter: &Painter, text: &str, font: FontId, color: Color32, max_width: f32) -> Arc<Galley> {
    let max_width = max_width.max(8.0);
    let full = painter.layout_no_wrap(text.to_string(), font.clone(), color);
    if full.size().x <= max_width {
        return full;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = chars.iter().take(mid).collect::<String>() + "…";
        let g = painter.layout_no_wrap(candidate, font.clone(), color);
        if g.size().x <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let candidate: String = chars.iter().take(lo).collect::<String>() + "…";
    painter.layout_no_wrap(candidate, font, color)
}

fn draw_spinner(painter: &Painter, center: Pos2, radius: f32, t: f64, color: Color32) {
    painter.circle_stroke(center, radius, Stroke::new(3.0, TRACK()));
    let start = (t * 320.0) as f32;
    let steps = 28;
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = (start + 280.0 * i as f32 / steps as f32).to_radians();
            center + vec2(a.cos() * radius, a.sin() * radius)
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(3.0, color)));
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn draw_audio_art(painter: &Painter, rect: Rect, t: f64, active: bool) {
    let w = rect.width();
    let radius = CornerRadius::same((w * 0.11).clamp(14.0, 30.0) as u8);
    // Мягкое свечение и тень.
    painter.circle_filled(rect.center(), w * 0.64, Color32::from_rgba_unmultiplied(92, 140, 255, 18));
    painter.rect_filled(
        rect.translate(vec2(0.0, w * 0.045)).expand(w * 0.015),
        radius,
        Color32::from_black_alpha(85),
    );
    painter.rect_filled(rect, radius, Color32::from_rgb(24, 39, 78));
    painter.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(92, 140, 255, 24));

    // Декоративные круги, целиком помещающиеся внутри обложки.
    painter.circle_filled(
        rect.center() + vec2(w * 0.17, w * 0.12),
        w * 0.27,
        Color32::from_rgba_unmultiplied(155, 110, 255, 62),
    );
    painter.circle_filled(
        rect.center() + vec2(-w * 0.20, -w * 0.18),
        w * 0.20,
        Color32::from_rgba_unmultiplied(92, 140, 255, 72),
    );
    painter.circle_stroke(
        rect.center(),
        w * 0.33,
        Stroke::new(1.5, Color32::from_rgba_unmultiplied(255, 255, 255, 38)),
    );
    painter.circle_stroke(
        rect.center(),
        w * 0.41,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
    );

    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(w * 0.40));
    icons::draw_icon(
        painter,
        Icon::Music,
        icon_rect,
        Color32::from_rgba_unmultiplied(255, 255, 255, 240),
        w * 0.032,
    );
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 36)),
        StrokeKind::Inside,
    );
    let _ = (t, active, ACCENT_DEEP());
}

fn draw_visualizer(painter: &Painter, rect: Rect, t: f64, active: bool) {
    let n = ((rect.width() / 9.0).floor() as usize).clamp(16, 48);
    let gap = 4.0;
    let bar_w = ((rect.width() - gap * (n as f32 - 1.0)) / n as f32).clamp(2.0, 6.0);
    let total_w = n as f32 * bar_w + (n - 1) as f32 * gap;
    let start_x = rect.center().x - total_w * 0.5;
    let baseline = rect.bottom() - 1.0;

    for i in 0..n {
        let x = i as f32 / (n - 1).max(1) as f32;
        let env = (std::f32::consts::PI * x).sin().max(0.0).powf(0.65);
        let fi = i as f64;
        let hfrac = if active {
            let w1 = (t * 3.4 + fi * 0.62).sin() as f32;
            let w2 = (t * 1.9 - fi * 0.37).sin() as f32;
            let w3 = (t * 5.1 + fi * 1.13).sin() as f32;
            let amp = (0.52 + 0.28 * w1 + 0.15 * w2 + 0.05 * w3).clamp(0.0, 1.0);
            0.10 + 0.90 * env * amp
        } else {
            0.10 + 0.14 * env * (0.6 + 0.4 * (fi * 1.7).sin() as f32)
        };
        let h = (rect.height() * hfrac.clamp(0.06, 1.0)).max(bar_w);
        let color = lerp_color(ACCENT(), ACCENT_2(), x).gamma_multiply(if active { 0.95 } else { 0.55 });
        let bar_rect = Rect::from_min_size(
            pos2(start_x + i as f32 * (bar_w + gap), baseline - h),
            vec2(bar_w, h),
        );
        painter.rect_filled(bar_rect, CornerRadius::same((bar_w * 0.5).ceil() as u8), color);
    }
}


/// Строка выбора с радио-индикатором для окна настроек.
fn settings_option(ui: &mut Ui, label: &str, selected: bool, on_click: impl FnOnce(bool)) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(10),
        if selected { ACCENT_SOFT() } else { CARD_HOVER() },
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, if selected { ACCENT() } else { BORDER() }),
        StrokeKind::Inside,
    );
    let center = pos2(rect.left() + 20.0, rect.center().y);
    ui.painter().circle_stroke(
        center,
        7.0,
        Stroke::new(1.5, if selected { ACCENT() } else { TEXT_MUTED() }),
    );
    if selected {
        ui.painter().circle_filled(center, 3.6, ACCENT());
    }
    ui.painter().text(
        pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::semibold(13.5),
        if selected { TEXT() } else { TEXT_SOFT() },
    );
    if resp.clicked() {
        on_click(true);
    }
}
