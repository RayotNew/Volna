//! Состояние приложения и вся логика воспроизведения.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Color32, ColorImage, Context, Key, Modifiers, Pos2, TextureHandle, TextureOptions,
    ViewportCommand,
};

use crate::mpv::{Mpv, MpvEvent, PropValue, VideoBuffer};
use crate::mpv::ffi::{
    MPV_END_FILE_REASON_EOF, MPV_END_FILE_REASON_ERROR, MPV_END_FILE_REASON_QUIT,
    MPV_END_FILE_REASON_REDIRECT, MPV_END_FILE_REASON_STOP,
};
use crate::i18n;
use crate::settings::{Language, Settings, SettingsSection, ThemeMode};
use crate::theme::{self, file_ext, is_supported_media, is_video_ext};

pub const APP_NAME: &str = "Volna";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoQuality {
    P720,
    P900,
    P1080,
}

impl VideoQuality {
    pub const ALL: [VideoQuality; 3] = [VideoQuality::P720, VideoQuality::P900, VideoQuality::P1080];

    pub fn max_height(self) -> u32 {
        match self {
            VideoQuality::P720 => 720,
            VideoQuality::P900 => 900,
            VideoQuality::P1080 => 1080,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VideoQuality::P720 => "720p",
            VideoQuality::P900 => "900p",
            VideoQuality::P1080 => "1080p",
        }
    }

    pub fn hint(self, lang: Language) -> &'static str {
        match (self, lang) {
            (VideoQuality::P720, Language::Russian) => "Максимальная плавность (рекомендуется)",
            (VideoQuality::P900, Language::Russian) => "Баланс качества и скорости",
            (VideoQuality::P1080, Language::Russian) => "Максимальное качество",
            (VideoQuality::P720, Language::English) => "Best smoothness (recommended)",
            (VideoQuality::P900, Language::English) => "Balanced quality and speed",
            (VideoQuality::P1080, Language::English) => "Best quality",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlaylistItem {
    pub path: PathBuf,
    pub name: String,
    pub ext: String,
    pub size: u64,
    key: String,
}

impl PlaylistItem {
    pub fn is_video(&self) -> bool {
        is_video_ext(&self.ext)
    }
}

#[derive(Debug, Clone)]
pub struct PlaybackError {
    pub title: String,
    pub details: String,
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub text: String,
    pub error: bool,
    pub created: Instant,
}

pub struct VolnaApp {
    pub(crate) backend: Option<Mpv>,
    pub(crate) backend_error: Option<String>,
    events_rx: Receiver<MpvEvent>,

    pub(crate) playlist: Vec<PlaylistItem>,
    pub(crate) current: Option<usize>,

    /// Файл загружен в mpv (идёт воспроизведение, пауза или загрузка).
    pub(crate) playing: bool,
    pub(crate) paused: bool,
    pub(crate) loading: bool,
    pub(crate) buffering: bool,
    pub(crate) eof: bool,
    pub(crate) error: Option<PlaybackError>,

    pub(crate) position: f64,
    pub(crate) duration: f64,
    pub(crate) volume: f64,
    pub(crate) muted: bool,
    pub(crate) speed: f64,
    pub(crate) seek_drag: Option<f64>,

    pub(crate) has_video: bool,
    pub(crate) video_dims: (u32, u32),
    pub(crate) video_codec: Option<String>,
    pub(crate) audio_codec: Option<String>,
    pub(crate) video_tex: Option<TextureHandle>,
    pub(crate) video_buffer: Option<VideoBuffer>,
    pub(crate) force_rerender: bool,
    pub(crate) surface_size: (u32, u32),
    pub(crate) quality: VideoQuality,

    pub(crate) fullscreen: bool,
    pub(crate) show_playlist: bool,
    pub(crate) last_pointer_activity: Instant,
    last_pointer_pos: Option<Pos2>,
    pub(crate) controls_rect: egui::Rect,
    pub(crate) last_title: String,
    pub(crate) notice: Option<Notice>,
    /// Время анимации (секунды с запуска) для визуализатора.
    pub(crate) anim_time: f64,
    pub(crate) startup_log: Vec<String>,
    /// Отложенный одиночный клик по сцене (чтобы отличить его от двойного клика).
    pub(crate) pending_stage_click: Option<Instant>,
    pub(crate) settings: Settings,
    pub(crate) settings_open: bool,
    pub(crate) settings_section: SettingsSection,
}

impl VolnaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> Self {
        theme::install(&cc.egui_ctx, settings.theme);

        let (tx, rx) = mpsc::channel();
        let wake_ctx = cc.egui_ctx.clone();
        let (backend, backend_error) = match Mpv::new(move || wake_ctx.request_repaint(), tx) {
            Ok(mpv) => (Some(mpv), None),
            Err(err) => (None, Some(err)),
        };

        let mut app = Self {
            backend,
            backend_error,
            events_rx: rx,
            playlist: Vec::new(),
            current: None,
            playing: false,
            paused: false,
            loading: false,
            buffering: false,
            eof: false,
            error: None,
            position: 0.0,
            duration: 0.0,
            volume: 80.0,
            muted: false,
            speed: 1.0,
            seek_drag: None,
            has_video: false,
            video_dims: (0, 0),
            video_codec: None,
            audio_codec: None,
            video_tex: None,
            video_buffer: None,
            force_rerender: false,
            surface_size: (0, 0),
            quality: VideoQuality::P720,
            fullscreen: false,
            show_playlist: true,
            last_pointer_activity: Instant::now(),
            last_pointer_pos: None,
            controls_rect: egui::Rect::NOTHING,
            last_title: String::new(),
            notice: None,
            anim_time: 0.0,
            startup_log: Vec::new(),
            pending_stage_click: None,
            settings,
            settings_open: false,
            settings_section: SettingsSection::default(),
        };

        if let Some(backend) = &app.backend {
            let _ = backend.set_volume(app.volume);
            let _ = backend.set_speed(app.speed);
        }

        // Файлы, переданные в командной строке (в т.ч. через «Открыть с помощью»).
        let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        if !args.is_empty() {
            app.open_paths_and_play(&args);
        }

        app
    }

    /// Строки интерфейса для текущего языка.
    pub(crate) fn tr(&self) -> &'static i18n::Strings {
        i18n::strings(self.settings.language)
    }

    pub(crate) fn set_language(&mut self, ctx: &Context, language: Language) {
        if self.settings.language != language {
            self.settings.language = language;
            self.settings.save();
            ctx.request_repaint();
        }
    }

    pub(crate) fn set_theme(&mut self, ctx: &Context, theme: ThemeMode) {
        if self.settings.theme != theme {
            self.settings.theme = theme;
            theme::apply_mode(ctx, theme);
            self.settings.save();
            ctx.request_repaint();
        }
    }

    // -----------------------------------------------------------------------
    // Плейлист и открытие файлов
    // -----------------------------------------------------------------------

    fn make_item(path: &Path) -> PlaylistItem {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let ext = file_ext(path);
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let key = path.to_string_lossy().to_lowercase();
        PlaylistItem { path: path.to_path_buf(), name, ext, size, key }
    }

    fn push_or_find(&mut self, path: PathBuf) -> usize {
        let key = path.to_string_lossy().to_lowercase();
        if let Some(idx) = self.playlist.iter().position(|it| it.key == key) {
            return idx;
        }
        let item = Self::make_item(&path);
        self.playlist.push(item);
        self.playlist.len() - 1
    }

    /// Разворачивает список путей: папки заменяются на лежащие в них медиафайлы.
    fn expand_paths(paths: &[PathBuf]) -> (Vec<PathBuf>, usize) {
        let mut files = Vec::new();
        let mut skipped = 0usize;
        for path in paths {
            if path.is_dir() {
                let mut local: Vec<PathBuf> = std::fs::read_dir(path)
                    .map(|rd| {
                        rd.filter_map(|e| e.ok())
                            .map(|e| e.path())
                            .filter(|p| p.is_file() && is_supported_media(p))
                            .collect()
                    })
                    .unwrap_or_default();
                local.sort_by(|a, b| {
                    a.file_name()
                        .map(|n| n.to_string_lossy().to_lowercase())
                        .cmp(&b.file_name().map(|n| n.to_string_lossy().to_lowercase()))
                });
                if local.is_empty() {
                    skipped += 1;
                }
                files.extend(local);
            } else if path.is_file() {
                if is_supported_media(path) {
                    files.push(path.clone());
                } else {
                    skipped += 1;
                }
            } else {
                skipped += 1;
            }
        }
        (files, skipped)
    }

    /// Добавляет файлы/папки в плейлист и запускает первый добавленный (или найденный) файл.
    pub fn open_paths_and_play(&mut self, paths: &[PathBuf]) {
        let (files, skipped) = Self::expand_paths(paths);
        if files.is_empty() {
            let missing = paths.iter().find(|p| !p.exists());
            let message = match missing {
                Some(p) => i18n::fmt1(
                    self.tr().notice_not_found_fmt,
                    p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()
                ),
                None => self.tr().notice_unsupported.to_string(),
            };
            self.show_notice(&message, true);
            return;
        }
        let mut first_index = None;
        for file in files {
            let idx = self.push_or_find(file);
            if first_index.is_none() {
                first_index = Some(idx);
            }
        }
        if skipped > 0 {
            self.show_notice(&i18n::fmt1(self.tr().notice_skipped_fmt, skipped), false);
        }
        if let Some(idx) = first_index {
            self.play_index(idx);
        }
    }

    /// Добавляет файлы в плейлист без запуска воспроизведения.
    pub fn add_files(&mut self, paths: &[PathBuf]) {
        let (files, skipped) = Self::expand_paths(paths);
        let before = self.playlist.len();
        for file in files {
            self.push_or_find(file);
        }
        let added = self.playlist.len() - before;
        if self.current.is_none() && !self.playlist.is_empty() {
            self.current = Some(0);
        }
        let text = if added > 0 {
            i18n::fmt1(self.tr().notice_added_fmt, added)
        } else if skipped > 0 {
            self.tr().notice_unsupported.to_string()
        } else {
            self.tr().notice_duplicate.to_string()
        };
        self.show_notice(&text, added == 0);
    }

    pub fn open_file_dialog(&mut self) {
        let dialog = rfd::FileDialog::new()
            .set_title(self.tr().dialog_open_media)
            .add_filter(self.tr().dialog_filter_all, &all_supported_extensions())
            .add_filter(self.tr().dialog_filter_video, theme::VIDEO_EXTENSIONS)
            .add_filter(self.tr().dialog_filter_audio, theme::AUDIO_EXTENSIONS)
            .add_filter(self.tr().dialog_filter_any, &["*"]);
        if let Some(paths) = dialog.pick_files() {
            self.open_paths_and_play(&paths);
        }
    }

    pub fn open_folder_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title(self.tr().dialog_open_folder).pick_folder() {
            self.open_paths_and_play(&[dir]);
        }
    }

    pub fn add_files_dialog(&mut self) {
        let dialog = rfd::FileDialog::new()
            .set_title(self.tr().dialog_add_files)
            .add_filter(self.tr().dialog_filter_all, &all_supported_extensions())
            .add_filter(self.tr().dialog_filter_any, &["*"]);
        if let Some(paths) = dialog.pick_files() {
            self.add_files(&paths);
        }
    }

    fn handle_dropped_files(&mut self, ctx: &Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.open_paths_and_play(&dropped);
        }
    }

    pub fn remove_from_playlist(&mut self, idx: usize) {
        if idx >= self.playlist.len() {
            return;
        }
        let was_current = self.current == Some(idx);
        if was_current {
            if let Some(backend) = &self.backend {
                let _ = backend.stop();
            }
            self.reset_playback_state();
            self.current = None;
        }
        self.playlist.remove(idx);
        if was_current {
            if !self.playlist.is_empty() {
                self.current = Some(idx.min(self.playlist.len() - 1));
            }
        } else if let Some(cur) = self.current {
            if idx < cur {
                self.current = Some(cur - 1);
            }
        }
        if self.playlist.is_empty() {
            self.current = None;
        }
    }

    pub fn clear_playlist(&mut self) {
        if let Some(backend) = &self.backend {
            let _ = backend.stop();
        }
        self.reset_playback_state();
        self.playlist.clear();
        self.current = None;
        self.show_notice(self.tr().notice_cleared, false);
    }

    /// Сбрасывает состояние текущего воспроизведения, не трогая плейлист.
    fn reset_playback_state(&mut self) {
        self.pending_stage_click = None;
        self.playing = false;
        self.paused = false;
        self.loading = false;
        self.buffering = false;
        self.eof = false;
        self.error = None;
        self.position = 0.0;
        self.duration = 0.0;
        self.seek_drag = None;
        self.clear_video();
        self.audio_codec = None;
    }

    pub(crate) fn clear_video(&mut self) {
        self.has_video = false;
        self.video_dims = (0, 0);
        self.video_codec = None;
        self.video_tex = None;
        self.video_buffer = None;
        self.surface_size = (0, 0);
        self.force_rerender = false;
    }

    // -----------------------------------------------------------------------
    // Управление воспроизведением
    // -----------------------------------------------------------------------

    pub fn play_index(&mut self, idx: usize) {
        if idx >= self.playlist.len() {
            return;
        }
        self.current = Some(idx);
        self.pending_stage_click = None;
        self.playing = true;
        self.paused = false;
        self.loading = true;
        self.buffering = false;
        self.eof = false;
        self.error = None;
        self.position = 0.0;
        self.duration = 0.0;
        self.seek_drag = None;
        self.clear_video();
        self.audio_codec = None;

        let path = self.playlist[idx].path.to_string_lossy().into_owned();
        let result = match &self.backend {
            Some(backend) => backend.load_file(&path),
            None => Err(self
                .backend_error
                .clone()
                .unwrap_or_else(|| self.tr().err_libmpv_missing.to_string())),
        };
        if let Err(err) = result {
            self.playing = false;
            self.loading = false;
            self.error = Some(PlaybackError {
                title: self.playlist[idx].name.clone(),
                details: err,
            });
        }
    }

    pub fn toggle_play(&mut self) {
        self.pending_stage_click = None;
        if self.playing {
            self.set_paused(!self.paused);
            return;
        }
        if self.error.is_some() {
            if let Some(idx) = self.current {
                self.play_index(idx);
            }
            return;
        }
        if let Some(idx) = self.current {
            self.play_index(idx);
        } else if !self.playlist.is_empty() {
            self.play_index(0);
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.pending_stage_click = None;
        if !self.playing {
            return;
        }
        if let Some(backend) = &self.backend {
            let _ = backend.set_pause(paused);
        }
        self.paused = paused;
    }

    pub fn stop_playback(&mut self) {
        if let Some(backend) = &self.backend {
            let _ = backend.stop();
        }
        self.reset_playback_state();
    }

    pub fn next_track(&mut self) {
        if self.playlist.is_empty() {
            return;
        }
        let next = match self.current {
            Some(i) if i + 1 < self.playlist.len() => i + 1,
            _ => 0,
        };
        self.play_index(next);
    }

    pub fn prev_track(&mut self) {
        if self.playlist.is_empty() {
            return;
        }
        let prev = match self.current {
            Some(i) if i > 0 => i - 1,
            _ => self.playlist.len() - 1,
        };
        self.play_index(prev);
    }

    pub fn seek_to(&mut self, seconds: f64) {
        if !self.playing || self.duration <= 0.0 {
            return;
        }
        let target = seconds.clamp(0.0, self.duration);
        if let Some(backend) = &self.backend {
            let _ = backend.seek_absolute(target);
        }
        self.position = target;
    }

    pub fn seek_by(&mut self, delta: f64) {
        if self.playing && self.duration > 0.0 {
            self.seek_to(self.position + delta);
        }
    }

    pub fn set_volume(&mut self, volume: f64) {
        let volume = volume.clamp(0.0, 100.0);
        if let Some(backend) = &self.backend {
            let _ = backend.set_volume(volume);
            if self.muted && volume > 0.0 {
                let _ = backend.set_mute(false);
            }
        }
        self.volume = volume;
        if self.muted && volume > 0.0 {
            self.muted = false;
        }
    }

    pub fn adjust_volume(&mut self, delta: f64) {
        self.set_volume(self.volume + delta);
    }

    pub fn toggle_mute(&mut self) {
        let muted = !self.muted;
        if let Some(backend) = &self.backend {
            let _ = backend.set_mute(muted);
        }
        self.muted = muted;
    }

    pub fn set_speed(&mut self, speed: f64) {
        if let Some(backend) = &self.backend {
            let _ = backend.set_speed(speed);
        }
        self.speed = speed;
    }

    pub fn toggle_fullscreen(&mut self, ctx: &Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
        self.last_pointer_activity = Instant::now();
        ctx.request_repaint();
    }

    pub fn show_notice(&mut self, text: &str, error: bool) {
        self.notice = Some(Notice { text: text.to_string(), error, created: Instant::now() });
    }

    // -----------------------------------------------------------------------
    // События mpv
    // -----------------------------------------------------------------------

    fn pump_events(&mut self, ctx: &Context) {
        while let Ok(event) = self.events_rx.try_recv() {
            self.handle_event(event, ctx);
        }
    }

    fn handle_event(&mut self, event: MpvEvent, ctx: &Context) {
        match event {
            MpvEvent::Property { name, value } => self.apply_property(&name, value),
            MpvEvent::FileLoaded => {
                self.loading = false;
                self.buffering = false;
                self.eof = false;
                self.error = None;
                self.refresh_metadata();
                ctx.request_repaint();
            }
            MpvEvent::EndFile { reason, error, error_text } => {
                self.handle_end_file(reason, error, &error_text, ctx);
            }
            MpvEvent::Log { level, prefix, text } => {
                #[cfg(debug_assertions)]
                eprintln!("[mpv/{level}] {prefix}: {}", text.trim_end());
                if self.startup_log.len() < 40 {
                    self.startup_log.push(format!("[{level}] {prefix}: {}", text.trim_end()));
                } else {
                    self.startup_log.remove(0);
                    self.startup_log.push(format!("[{level}] {prefix}: {}", text.trim_end()));
                }
            }
            MpvEvent::Shutdown => {}
        }
    }

    fn apply_property(&mut self, name: &str, value: PropValue) {
        match name {
            "time-pos" => {
                if let Some(v) = value.as_f64() {
                    if self.seek_drag.is_none() && !self.eof && v.is_finite() {
                        let max = if self.duration > 0.0 { self.duration } else { f64::MAX };
                        self.position = v.clamp(0.0, max);
                    }
                }
            }
            "duration" => {
                if let Some(v) = value.as_f64() {
                    if v.is_finite() && v > 0.0 {
                        self.duration = v;
                    }
                }
            }
            "pause" => {
                if let Some(b) = value.as_bool() {
                    if self.playing {
                        self.paused = b;
                    }
                }
            }
            "volume" => {
                if let Some(v) = value.as_f64() {
                    if v.is_finite() {
                        self.volume = v.clamp(0.0, 100.0);
                    }
                }
            }
            "mute" => {
                if let Some(b) = value.as_bool() {
                    self.muted = b;
                }
            }
            "speed" => {
                if let Some(v) = value.as_f64() {
                    if v.is_finite() && v > 0.0 {
                        self.speed = v;
                    }
                }
            }
            "paused-for-cache" => {
                if let Some(b) = value.as_bool() {
                    self.buffering = b && self.playing && !self.paused;
                }
            }
            _ => {}
        }
    }

    fn refresh_metadata(&mut self) {
        let (duration, w, h, vcodec, acodec) = {
            let Some(backend) = &self.backend else {
                return;
            };
            (
                backend.get_double("duration"),
                backend.get_i64("dwidth").unwrap_or(0).max(0) as u32,
                backend.get_i64("dheight").unwrap_or(0).max(0) as u32,
                backend.get_string("video-codec").filter(|s| !s.trim().is_empty()),
                backend.get_string("audio-codec-name").filter(|s| !s.trim().is_empty()),
            )
        };
        if let Some(d) = duration {
            if d.is_finite() && d > 0.0 {
                self.duration = d;
            }
        }
        self.video_dims = (w, h);
        self.video_codec = vcodec;
        self.audio_codec = acodec;
        let has_video = w > 0 && h > 0;
        if !has_video {
            self.video_tex = None;
            self.video_buffer = None;
            self.surface_size = (0, 0);
        }
        self.has_video = has_video;
        self.force_rerender = true;
    }

    fn handle_end_file(&mut self, reason: i32, error: i32, error_text: &str, ctx: &Context) {
        match reason {
            MPV_END_FILE_REASON_EOF if error == 0 => {
                // Автопереход к следующему файлу плейлиста.
                if let Some(cur) = self.current {
                    if cur + 1 < self.playlist.len() {
                        self.play_index(cur + 1);
                        ctx.request_repaint();
                        return;
                    }
                }
                self.eof = true;
                self.playing = false;
                self.paused = false;
                self.loading = false;
                self.buffering = false;
                self.position = self.duration;
                self.seek_drag = None;
                // Последний кадр/обложку оставляем на экране под оверлеем «Завершено».
                ctx.request_repaint();
            }
            MPV_END_FILE_REASON_ERROR => {
                let title = self
                    .current
                    .and_then(|i| self.playlist.get(i))
                    .map(|it| it.name.clone())
                    .unwrap_or_else(|| self.tr().err_file.to_string());
                let details = friendly_mpv_error(error, error_text, &self.startup_log, self.settings.language);
                self.error = Some(PlaybackError { title, details });
                self.playing = false;
                self.paused = false;
                self.loading = false;
                self.buffering = false;
                self.eof = false;
                self.clear_video();
                self.audio_codec = None;
                ctx.request_repaint();
            }
            MPV_END_FILE_REASON_STOP | MPV_END_FILE_REASON_QUIT | MPV_END_FILE_REASON_REDIRECT => {
                // Остановка по нашей команде или замена файла — состояние уже обновлено в UI.
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Отрисовка видео
    // -----------------------------------------------------------------------

    /// Подгоняет размер поверхности рендеринга под сцену и, если нужно,
    /// забирает новый кадр из mpv и обновляет текстуру.
    pub(crate) fn sync_video_surface(&mut self, ctx: &Context, stage_rect: egui::Rect) {
        if !self.has_video || self.video_dims.0 == 0 || self.video_dims.1 == 0 {
            return;
        }
        if self.backend.is_none() {
            return;
        }
        let ppp = ctx.pixels_per_point();
        let avail_w = (stage_rect.width() * ppp).max(2.0);
        let avail_h = (stage_rect.height() * ppp).max(2.0);
        let aspect = self.video_dims.0 as f32 / self.video_dims.1 as f32;
        let mut target_h = avail_h.min(self.quality.max_height() as f32);
        let mut target_w = target_h * aspect;
        if target_w > avail_w {
            target_w = avail_w;
            target_h = target_w / aspect;
        }
        let w = (target_w.round() as u32).clamp(2, 4096);
        let h = (target_h.round() as u32).clamp(2, 4096);

        let resized = match &mut self.video_buffer {
            Some(buffer) => buffer.resize(w, h),
            None => {
                self.video_buffer = Some(VideoBuffer::new(w, h));
                true
            }
        };
        if resized {
            self.surface_size = (w, h);
            self.force_rerender = true;
        }

        let dirty = match &self.backend {
            Some(backend) => backend.take_dirty(),
            None => return,
        };
        if !(dirty || self.force_rerender) {
            return;
        }
        self.force_rerender = false;

        let render_result = match (&self.backend, &self.video_buffer) {
            (Some(backend), Some(buffer)) => backend.render_sw(buffer),
            _ => return,
        };
        match render_result {
            Ok(()) => {
                let Some(buffer) = &self.video_buffer else { return };
                let (bw, bh) = (buffer.width as usize, buffer.height as usize);
                let mut pixels: Vec<Color32> = Vec::with_capacity(bw * bh);
                for y in 0..bh {
                    for px in buffer.row(y).chunks_exact(4) {
                        pixels.push(Color32::from_rgb(px[0], px[1], px[2]));
                    }
                }
                let image = ColorImage::new([bw, bh], pixels);
                if let Some(texture) = &mut self.video_tex {
                    texture.set(image, TextureOptions::LINEAR);
                } else {
                    self.video_tex = Some(ctx.load_texture("volna-video", image, TextureOptions::LINEAR));
                }
            }
            Err(err) => {
                #[cfg(debug_assertions)]
                eprintln!("[volna] ошибка рендеринга кадра: {err}");
                #[cfg(not(debug_assertions))]
                let _ = err;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Горячие клавиши, указатель, заголовок окна
    // -----------------------------------------------------------------------

    fn handle_shortcuts(&mut self, ctx: &Context) {
        if self.settings_open {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.settings_open = false;
            }
            return;
        }
        let keys = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::O),
                i.consume_key(Modifiers::NONE, Key::Space) || i.consume_key(Modifiers::NONE, Key::K),
                i.consume_key(Modifiers::SHIFT, Key::ArrowLeft),
                i.consume_key(Modifiers::SHIFT, Key::ArrowRight),
                i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::ArrowRight),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::M),
                i.consume_key(Modifiers::NONE, Key::F) || i.consume_key(Modifiers::NONE, Key::F11),
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_key(Modifiers::NONE, Key::N),
                i.consume_key(Modifiers::NONE, Key::P),
                i.consume_key(Modifiers::NONE, Key::S),
                i.consume_key(Modifiers::NONE, Key::L),
            )
        });
        let (open, toggle, back30, fwd30, back5, fwd5, vol_up, vol_down, mute, fs, esc, next, prev, stop, playlist) = keys;

        if open {
            self.open_file_dialog();
        }
        if toggle {
            self.toggle_play();
        }
        if back30 {
            self.seek_by(-30.0);
        }
        if fwd30 {
            self.seek_by(30.0);
        }
        if back5 {
            self.seek_by(-5.0);
        }
        if fwd5 {
            self.seek_by(5.0);
        }
        if vol_up {
            self.adjust_volume(5.0);
        }
        if vol_down {
            self.adjust_volume(-5.0);
        }
        if mute {
            self.toggle_mute();
        }
        if fs {
            self.toggle_fullscreen(ctx);
        }
        if esc {
            if self.fullscreen {
                self.toggle_fullscreen(ctx);
            } else if self.error.is_some() {
                self.error = None;
            }
        }
        if next {
            self.next_track();
        }
        if prev {
            self.prev_track();
        }
        if stop {
            self.stop_playback();
        }
        if playlist && !self.fullscreen {
            self.show_playlist = !self.show_playlist;
        }
    }

    fn update_pointer_activity(&mut self, ctx: &Context, now: Instant) {
        let (pos, active) = ctx.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.any_down() || i.pointer.any_click() || i.pointer.delta() != egui::Vec2::ZERO,
            )
        });
        if active || pos != self.last_pointer_pos {
            self.last_pointer_activity = now;
            self.last_pointer_pos = pos;
        }
    }

    fn update_window_title(&mut self, ctx: &Context) {
        let title = match self.current.and_then(|i| self.playlist.get(i)) {
            Some(item) if self.playing || self.eof => format!("{} — {APP_NAME}", item.name),
            _ => self.tr().window_title.to_string(),
        };
        if title != self.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }
}

impl eframe::App for VolnaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        let now = Instant::now();
        self.anim_time = ctx.input(|i| i.time);

        self.pump_events(ctx);
        self.handle_dropped_files(ctx);
        self.handle_shortcuts(ctx);
        self.update_pointer_activity(ctx, now);

        // Одиночный клик по видео ставит паузу с небольшой задержкой,
        // чтобы двойной клик (полный экран) не переключал воспроизведение.
        if let Some(clicked_at) = self.pending_stage_click {
            if now.duration_since(clicked_at) >= Duration::from_millis(260) {
                self.pending_stage_click = None;
                if self.playing {
                    self.set_paused(!self.paused);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
        }

        // Периодическая перерисовка, пока идёт воспроизведение или анимация.
        if self.playing || self.notice.is_some() || self.loading {
            ctx.request_repaint_after(Duration::from_millis(33));
        }

        if self.fullscreen {
            self.ui_fullscreen(ui);
        } else {
            self.ui_windowed(ui);
        }

        self.update_window_title(ctx);
        self.ui_overlays(ctx);

        if let Some(notice) = &self.notice {
            if now.duration_since(notice.created) > Duration::from_secs(4) {
                self.notice = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }
}

fn all_supported_extensions() -> Vec<&'static str> {
    theme::VIDEO_EXTENSIONS
        .iter()
        .chain(theme::AUDIO_EXTENSIONS.iter())
        .copied()
        .collect()
}

fn friendly_mpv_error(code: i32, raw: &str, logs: &[String], lang: Language) -> String {
    let tr = i18n::strings(lang);
    let base = match code {
        -13 => tr.err_load_failed,
        -16 => tr.err_no_tracks,
        -17 => tr.err_unknown_format,
        _ => tr.err_generic,
    };
    let mut text = base.to_string();
    if !raw.is_empty() {
        text.push_str(&i18n::fmt1(tr.err_tech_details_fmt, raw));
    }
    // Добавляем последнее предупреждение mpv, если оно относится к загрузке.
    if let Some(log) = logs.iter().rev().find(|l| {
        let lower = l.to_lowercase();
        lower.contains("failed") || lower.contains("error") || lower.contains("could not")
    }) {
        let short: String = log.chars().take(260).collect();
        text.push_str(&i18n::fmt1(tr.err_mpv_log_fmt, short));
    }
    text
}

