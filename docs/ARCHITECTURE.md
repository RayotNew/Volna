# Архитектура

Volna — настольное приложение на Rust с разделением на три слоя: GUI (egui/eframe), состояние приложения и бэкенд libmpv.

```text
┌──────────────────────────────────────────────────────────────┐
│  eframe / egui (UI-поток)                                    │
│  src/ui.rs  — шапка, плейлист, сцена, оверлеи, настройки      │
│  src/icons.rs, src/widgets.rs, src/theme.rs, src/i18n.rs      │
├──────────────────────────────────────────────────────────────┤
│  VolnaApp (src/app.rs)                                       │
│  плейлист, команды, горячие клавиши, обработка событий,       │
│  настройки, синхронизация видеоповерхности и текстуры egui   │
├──────────────────────────────────────────────────────────────┤
│  Mpv (src/mpv/mod.rs) + MpvLib FFI (src/mpv/ffi.rs)          │
│  libloading -> libmpv-2.dll, загрузка файлов, свойства,      │
│  команды, поток событий, программный рендеринг sw/rgb0       │
└──────────────────────────────────────────────────────────────┘
```

## Динамическая загрузка libmpv

Приложение **не линкуется** с libmpv на этапе сборки: `MpvLib::load()` загружает `libmpv-2.dll` через `libloading` и получает указатели на нужные функции. Порядок поиска:

1. `VOLNA_LIBMPV` (полный путь к DLL);
2. `<папка exe>/libmpv-2.dll`, `<папка exe>/runtime/libmpv-2.dll`;
3. `<cwd>/runtime/libmpv-2.dll`, `<cwd>/libmpv-2.dll`;
4. `<CARGO_MANIFEST_DIR>/runtime/libmpv-2.dll` (при `cargo run`);
5. поиск по `PATH`.

Проверяется клиентский API версии 2.x. Это позволяет собирать проект без mpv SDK и понятно сообщать об отсутствии DLL.

## Поток событий и жизненный цикл

- `Mpv::new()` создаёт хендл `mpv_create()`, задаёт опции (`vo=libmpv`, `idle=yes`, `keep-open=no`, `config=no`, `load-scripts=no`, `hwdec=no`, `msg-level=all=warn`), вызывает `mpv_initialize()`, создаёт sw-контекст рендеринга, подписывается на свойства (`time-pos`, `duration`, `pause`, `volume`, `mute`, `speed`, `media-title`, `paused-for-cache`) и запускает поток `mpv-events`.
- Поток событий блокируется в `mpv_wait_event(handle, -1.0)` и отправляет `MpvEvent` в `mpsc::Channel` UI-потоку. Callback wakes egui через `egui::Context::request_repaint()`.
- **Важно:** флаг завершения потока событий — *периinstance* `Arc<AtomicBool>`, а не глобальный `static`. В `Mpv::drop()` он выставляется, вызывается `mpv_wakeup()` и `mpv_terminate_destroy()`, после чего поток присоединяется (`join`). Это исключает зависание при выходе и корректную работу нескольких последовательных экземпляров `Mpv` в одном процессе.

## Видеоповерхность

`mpv_render_context_create` создаётся с типом `"sw"`; кадры запрашиваются `mpv_render_context_render` в формате `rgb0` (4 байта/пиксель) в выровненный по 64 байта `VideoBuffer`. UI-поток в `sync_video_surface()` пересчитывает размер с учётом выбранного качества (720p/900p/1080p) и загружает буфер в `egui::TextureHandle` (`ColorImage`, `TextureOptions::LINEAR`). Аудиофайлы отображаются обложкой-визуализацией на Canvas вместо видеокадра.

## Настройки и локализация

- `src/settings.rs` — `Settings` (serde, `#[serde(default)]`, `#[serde(flatten)] extra` для сохранения неизвестных полей), `Language`, `ThemeMode`, `SettingsSection`. Файл `%APPDATA%\Volna\settings.json`. Добавление нового параметра = новое поле с `default` + пункт в нужном разделе `SettingsSection`.
- `src/i18n.rs` — таблицы `Strings` для RU/EN и `fmt1()` для шаблонов. Все пользовательские строки вынесены из `ui.rs`/`app.rs`/`theme.rs`.
- `src/theme.rs` — `Palette::DARK` и `Palette::LIGHT`, `apply_mode()` переключает палитру и `egui::ThemePreference`; геттеры `BG()` и др. сохраняют совместимость с кодом вёрстки.

## Ограничения

- Только программный рендеринг (`hwdec=no`, `libmpv sw`): работает одинаково на любом GPU, но на 4K/HEVC нагружает CPU сильнее аппаратного декодирования.
- Один экземпляр плеера на процесс (GUI не имеет IPC-блокировки; при запуске второго окна создаётся второй экземпляр `Mpv`).
- Поддержка сетевых потоков и YouTube отключена (`ytdl=no`) — плеер ориентирован на локальные файлы.
