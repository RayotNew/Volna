//! Безопасная обёртка над libmpv: загрузка библиотеки, команды, свойства,
//! события и программный рендеринг видеокадров в память.

pub mod ffi;

use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use ffi::*;

/// Значение наблюдаемого свойства mpv.
#[derive(Debug, Clone)]
pub enum PropValue {
    None,
    Flag(bool),
    Int(i64),
    Double(f64),
    /// Строковое значение; в UI пока не используется, но приходит для media-title.
    String(#[allow(dead_code)] String),
}

impl PropValue {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            PropValue::Double(v) => Some(*v),
            PropValue::Int(v) => Some(*v as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            PropValue::Flag(v) => Some(*v),
            _ => None,
        }
    }

}

/// События, которые фоновый поток mpv передаёт в UI-поток.
#[derive(Debug, Clone)]
pub enum MpvEvent {
    Property { name: String, value: PropValue },
    FileLoaded,
    EndFile { reason: i32, error: i32, error_text: String },
    Log { level: String, prefix: String, text: String },
    Shutdown,
}

/// Выровненный буфер под кадр в формате `rgb0` (4 байта на пиксель).
pub struct VideoBuffer {
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    storage: Vec<u8>,
    offset: usize,
}

impl VideoBuffer {
    pub fn new(width: u32, height: u32) -> Self {
        let width = width.clamp(2, 4096);
        let height = height.clamp(2, 4096);
        // libmpv просит выравнивание указателя и stride по 64 байта для SIMD.
        let stride = (width as usize * 4).div_ceil(64) * 64;
        let mut storage = vec![0u8; stride * height as usize + 64];
        let offset = storage.as_mut_ptr().align_offset(64);
        Self { width, height, stride, storage, offset }
    }

    pub fn ptr(&self) -> *mut u8 {
        unsafe { self.storage.as_ptr().add(self.offset) as *mut u8 }
    }

    /// Строка пикселей `rgb0` (по 4 байта на пиксель).
    pub fn row(&self, y: usize) -> &[u8] {
        let start = self.offset + y * self.stride;
        &self.storage[start..start + self.width as usize * 4]
    }

    /// Возвращает `true`, если размер изменился и буфер был пересоздан.
    pub fn resize(&mut self, width: u32, height: u32) -> bool {
        let width = width.clamp(2, 4096);
        let height = height.clamp(2, 4096);
        if self.width == width && self.height == height {
            return false;
        }
        *self = Self::new(width, height);
        true
    }
}

struct UpdateCtx {
    dirty: Arc<AtomicBool>,
    wake_fn: Box<dyn Fn() + Send + Sync>,
}

unsafe extern "C" fn on_render_update(cb_ctx: *mut c_void) {
    if cb_ctx.is_null() {
        return;
    }
    let ctx = &*(cb_ctx as *const UpdateCtx);
    ctx.dirty.store(true, Ordering::Release);
    (ctx.wake_fn)();
}

/// Владелец mpv-ядра и контекста рендеринга.
pub struct Mpv {
    lib: Arc<MpvLib>,
    handle: *mut mpv_handle,
    render_ctx: *mut mpv_render_context,
    update_ctx: *mut UpdateCtx,
    dirty: Arc<AtomicBool>,
    /// Флаг остановки именно этого экземпляра (см. UpdateCtx::wake).
    stop_events: Arc<AtomicBool>,
    event_thread: Option<JoinHandle<()>>,
}

// Mpv используется только из UI-потока; отправка в другие потоки не требуется.
impl Mpv {
    pub fn new(
        wake: impl Fn() + Send + Sync + 'static,
        events: Sender<MpvEvent>,
    ) -> Result<Self, String> {
        let lib = MpvLib::load()?;

        let api_version = unsafe { (lib.client_api_version)() };
        if (api_version >> 16) != 2 {
            return Err(format!(
                "неподдерживаемая версия клиентского API libmpv: {}.{}. Ожидается 2.x",
                api_version >> 16,
                api_version & 0xffff
            ));
        }

        let handle = unsafe { (lib.create)() };
        if handle.is_null() {
            return Err("mpv_create() вернул NULL".to_string());
        }

        // Если инициализация не удастся, корректно освободим ядро.
        let init_result = (|| -> Result<(), String> {
            for (name, value) in OPTIONS {
                let c_name = CString::new(*name).unwrap();
                let c_value = CString::new(*value).unwrap();
                let rc = unsafe { (lib.set_option_string)(handle, c_name.as_ptr(), c_value.as_ptr()) };
                if rc < 0 && CRITICAL_OPTIONS.contains(name) {
                    return Err(format!(
                        "не удалось установить опцию mpv «{name}={value}»: {}",
                        error_string(&lib, rc)
                    ));
                }
            }

            let rc = unsafe { (lib.initialize)(handle) };
            if rc < 0 {
                return Err(format!("mpv_initialize(): {}", error_string(&lib, rc)));
            }
            Ok(())
        })();

        if let Err(err) = init_result {
            unsafe { (lib.terminate_destroy)(handle) };
            return Err(err);
        }

        let request_level = CString::new("warn").unwrap();
        unsafe { (lib.request_log_messages)(handle, request_level.as_ptr()) };

        // Программный рендерер: кадры приходят в память, а UI загружает их как текстуру.
        let mut render_ctx: *mut mpv_render_context = ptr::null_mut();
        let mut api_type = *b"sw\0";
        let mut params = [
            mpv_render_param {
                type_: MPV_RENDER_PARAM_API_TYPE,
                data: api_type.as_mut_ptr() as *mut c_void,
            },
            mpv_render_param { type_: 0, data: ptr::null_mut() },
        ];
        let rc = unsafe { (lib.render_context_create)(&mut render_ctx, handle, params.as_mut_ptr()) };
        if rc < 0 || render_ctx.is_null() {
            let message = format!(
                "mpv_render_context_create(sw): {}",
                error_string(&lib, rc)
            );
            unsafe { (lib.terminate_destroy)(handle) };
            return Err(message);
        }

        let dirty = Arc::new(AtomicBool::new(false));
        let stop_events = Arc::new(AtomicBool::new(false));
        let update_ctx = Box::into_raw(Box::new(UpdateCtx {
            dirty: Arc::clone(&dirty),
            wake_fn: Box::new(wake),
        }));
        unsafe {
            (lib.render_context_set_update_callback)(
                render_ctx,
                Some(on_render_update),
                update_ctx as *mut c_void,
            );
        }

        for (name, format) in OBSERVED_PROPERTIES {
            let c_name = CString::new(*name).unwrap();
            unsafe { (lib.observe_property)(handle, 0, c_name.as_ptr(), *format) };
        }

        // Поток событий. Указатель на mpv_handle передаём как usize,
        // т.к. Sync-обёрток для сырых указателей нет; доступ к mpv_wait_event
        // потокобезопасен по документации libmpv.
        let thread_lib = Arc::clone(&lib);
        let handle_addr = handle as usize;
        let stop_flag = Arc::clone(&stop_events);
        let event_thread = thread::Builder::new()
            .name("mpv-events".to_string())
            .spawn(move || event_loop(thread_lib, handle_addr, stop_flag, events))
            .map_err(|e| format!("не удалось запустить поток событий mpv: {e}"))?;

        Ok(Self {
            lib,
            handle,
            render_ctx,
            update_ctx,
            dirty,
            stop_events,
            event_thread: Some(event_thread),
        })
    }

    /// `true`, если mpv попросил отрисовать новый кадр (флаг сбрасывается).
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::AcqRel)
    }

    /// Отрисовать текущий видеокадр в буфер `rgb0`.
    pub fn render_sw(&self, buffer: &VideoBuffer) -> Result<(), String> {
        if self.render_ctx.is_null() {
            return Err("контекст рендеринга mpv уже освобождён".to_string());
        }
        let mut size = [buffer.width as i32, buffer.height as i32];
        let mut format = *b"rgb0\0";
        let mut stride = buffer.stride;
        let mut pointer = buffer.ptr();
        let mut params = [
            mpv_render_param {
                type_: MPV_RENDER_PARAM_SW_SIZE,
                data: size.as_mut_ptr() as *mut c_void,
            },
            mpv_render_param {
                type_: MPV_RENDER_PARAM_SW_FORMAT,
                data: format.as_mut_ptr() as *mut c_void,
            },
            mpv_render_param {
                type_: MPV_RENDER_PARAM_SW_STRIDE,
                data: (&mut stride as *mut usize) as *mut c_void,
            },
            mpv_render_param {
                type_: MPV_RENDER_PARAM_SW_POINTER,
                data: pointer as *mut c_void,
            },
            mpv_render_param { type_: 0, data: ptr::null_mut() },
        ];
        let _ = &mut pointer;
        let rc = unsafe {
            (self.lib.render_context_render)(self.render_ctx, params.as_mut_ptr())
        };
        if rc < 0 {
            Err(format!("mpv_render_context_render(): {}", error_string(&self.lib, rc)))
        } else {
            Ok(())
        }
    }

    // --- Команды и свойства ------------------------------------------------

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let c_args: Vec<CString> = args
            .iter()
            .map(|a| CString::new(*a).map_err(|_| "аргумент команды содержит NUL".to_string()))
            .collect::<Result<_, _>>()?;
        let mut ptrs: Vec<*const c_char> = c_args.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(ptr::null());
        let rc = unsafe { (self.lib.command)(self.handle, ptrs.as_ptr()) };
        if rc < 0 {
            Err(error_string(&self.lib, rc))
        } else {
            Ok(())
        }
    }

    pub fn load_file(&self, path: &str) -> Result<(), String> {
        // Сначала снимаем паузу, иначе новый файл может остаться на паузе.
        let _ = self.set_pause(false);
        self.command(&["loadfile", path, "replace"])
    }

    pub fn stop(&self) -> Result<(), String> {
        self.command(&["stop"])
    }

    pub fn seek_absolute(&self, seconds: f64) -> Result<(), String> {
        self.command(&["seek", &format!("{seconds:.3}"), "absolute"])
    }

    pub fn set_pause(&self, pause: bool) -> Result<(), String> {
        self.set_flag("pause", pause)
    }

    pub fn set_mute(&self, mute: bool) -> Result<(), String> {
        self.set_flag("mute", mute)
    }

    pub fn set_flag(&self, name: &str, value: bool) -> Result<(), String> {
        let c_name = CString::new(name).unwrap();
        let mut flag: i32 = i32::from(value);
        let rc = unsafe {
            (self.lib.set_property)(
                self.handle,
                c_name.as_ptr(),
                MPV_FORMAT_FLAG,
                (&mut flag as *mut i32) as *mut c_void,
            )
        };
        if rc < 0 { Err(error_string(&self.lib, rc)) } else { Ok(()) }
    }

    pub fn set_double(&self, name: &str, value: f64) -> Result<(), String> {
        let c_name = CString::new(name).unwrap();
        let mut value = value;
        let rc = unsafe {
            (self.lib.set_property)(
                self.handle,
                c_name.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut value as *mut f64) as *mut c_void,
            )
        };
        if rc < 0 { Err(error_string(&self.lib, rc)) } else { Ok(()) }
    }

    pub fn set_volume(&self, volume: f64) -> Result<(), String> {
        self.set_double("volume", volume.clamp(0.0, 100.0))
    }

    pub fn set_speed(&self, speed: f64) -> Result<(), String> {
        self.set_double("speed", speed.clamp(0.25, 4.0))
    }

    pub fn get_double(&self, name: &str) -> Option<f64> {
        let c_name = CString::new(name).ok()?;
        let mut value: f64 = 0.0;
        let rc = unsafe {
            (self.lib.get_property)(
                self.handle,
                c_name.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut value as *mut f64) as *mut c_void,
            )
        };
        (rc >= 0).then_some(value)
    }

    pub fn get_i64(&self, name: &str) -> Option<i64> {
        let c_name = CString::new(name).ok()?;
        let mut value: i64 = 0;
        let rc = unsafe {
            (self.lib.get_property)(
                self.handle,
                c_name.as_ptr(),
                MPV_FORMAT_INT64,
                (&mut value as *mut i64) as *mut c_void,
            )
        };
        (rc >= 0).then_some(value)
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        let c_name = CString::new(name).ok()?;
        let raw = unsafe { (self.lib.get_property_string)(self.handle, c_name.as_ptr()) };
        if raw.is_null() {
            return None;
        }
        let value = unsafe { CStr::from_ptr(raw) }.to_string_lossy().into_owned();
        unsafe { (self.lib.free)(raw as *mut c_void) };
        Some(value)
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        unsafe {
            if !self.render_ctx.is_null() {
                (self.lib.render_context_set_update_callback)(self.render_ctx, None, ptr::null_mut());
                (self.lib.render_context_free)(self.render_ctx);
                self.render_ctx = ptr::null_mut();
            }
            if !self.update_ctx.is_null() {
                drop(Box::from_raw(self.update_ctx));
                self.update_ctx = ptr::null_mut();
            }
            if !self.handle.is_null() {
                // Будим поток событий и просим его выйти: terminate_destroy
                // может не доставить MPV_EVENT_SHUTDOWN, и ожидание события
                // в wait_event(handle, -1.0) тогда никогда не завершится.
                self.stop_events.store(true, Ordering::Release);
                (self.lib.wakeup)(self.handle);
                (self.lib.terminate_destroy)(self.handle);
                self.handle = ptr::null_mut();
            }
        }
        if let Some(thread) = self.event_thread.take() {
            let _ = thread.join();
        }
    }
}

fn error_string(lib: &MpvLib, code: i32) -> String {
    let ptr = unsafe { (lib.error_string)(code) };
    if ptr.is_null() {
        return format!("код ошибки {code}");
    }
    unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
}

fn event_loop(lib: Arc<MpvLib>, handle_addr: usize, stop: Arc<AtomicBool>, tx: Sender<MpvEvent>) {
    let handle = handle_addr as *mut mpv_handle;
    loop {
        let event_ptr = unsafe { (lib.wait_event)(handle, -1.0) };
        let shutdown_requested = stop.load(Ordering::Acquire);
        if event_ptr.is_null() {
            break;
        }
        let event = unsafe { &*event_ptr };
        let outgoing = match event.event_id {
            MPV_EVENT_SHUTDOWN => Some(MpvEvent::Shutdown),
            MPV_EVENT_FILE_LOADED => Some(MpvEvent::FileLoaded),
            MPV_EVENT_END_FILE => {
                if event.data.is_null() {
                    None
                } else {
                    let ef = unsafe { &*(event.data as *const mpv_event_end_file) };
                    Some(MpvEvent::EndFile {
                        reason: ef.reason,
                        error: ef.error,
                        error_text: if ef.error != 0 {
                            error_string(&lib, ef.error)
                        } else {
                            String::new()
                        },
                    })
                }
            }
            MPV_EVENT_PROPERTY_CHANGE => {
                if event.data.is_null() {
                    None
                } else {
                    let prop = unsafe { &*(event.data as *const mpv_event_property) };
                    if prop.name.is_null() {
                        None
                    } else {
                        let name = unsafe { CStr::from_ptr(prop.name) }
                            .to_string_lossy()
                            .into_owned();
                        let value = parse_property_value(prop);
                        Some(MpvEvent::Property { name, value })
                    }
                }
            }
            MPV_EVENT_LOG_MESSAGE => {
                if event.data.is_null() {
                    None
                } else {
                    let log = unsafe { &*(event.data as *const mpv_event_log_message) };
                    let text = |p: *const c_char| {
                        if p.is_null() {
                            String::new()
                        } else {
                            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
                        }
                    };
                    Some(MpvEvent::Log {
                        level: text(log.level),
                        prefix: text(log.prefix),
                        text: text(log.text),
                    })
                }
            }
            _ => None,
        };

        let is_shutdown = matches!(outgoing, Some(MpvEvent::Shutdown));
        if let Some(ev) = outgoing {
            let _ = tx.send(ev);
        }
        // Поток завершается по MPV_EVENT_SHUTDOWN или по явному запросу
        // из Mpv::drop (после wakeup), если ядро событие не прислало.
        if is_shutdown || shutdown_requested {
            break;
        }
    }
}

fn parse_property_value(prop: &mpv_event_property) -> PropValue {
    match prop.format {
        MPV_FORMAT_NONE => PropValue::None,
        MPV_FORMAT_FLAG if !prop.data.is_null() => {
            PropValue::Flag(unsafe { *(prop.data as *const i32) } != 0)
        }
        MPV_FORMAT_INT64 if !prop.data.is_null() => {
            PropValue::Int(unsafe { *(prop.data as *const i64) })
        }
        MPV_FORMAT_DOUBLE if !prop.data.is_null() => {
            PropValue::Double(unsafe { *(prop.data as *const f64) })
        }
        MPV_FORMAT_STRING if !prop.data.is_null() => {
            let cstr = unsafe { *(prop.data as *const *const c_char) };
            if cstr.is_null() {
                PropValue::None
            } else {
                PropValue::String(unsafe { CStr::from_ptr(cstr) }.to_string_lossy().into_owned())
            }
        }
        _ => PropValue::None,
    }
}

/// Опции, которые применяются до `mpv_initialize`.
const OPTIONS: &[(&str, &str)] = &[
    ("config", "no"),
    ("load-scripts", "no"),
    ("terminal", "no"),
    ("input-default-bindings", "no"),
    ("input-vo-keyboard", "no"),
    ("osc", "no"),
    ("osd-level", "0"),
    ("vo", "libmpv"),
    ("idle", "yes"),
    ("keep-open", "no"),
    ("force-window", "no"),
    ("hwdec", "no"),
    ("sw-fast", "yes"),
    ("volume", "80"),
    ("volume-max", "100"),
    ("pause", "no"),
    ("sub-auto", "fuzzy"),
    ("ytdl", "no"),
    ("audio-client-name", "Volna Player"),
    ("msg-level", "all=warn"),
];

/// Опции, без которых плеер не сможет работать; остальные (например, `sw-fast`)
/// могут отсутствовать в старых сборках mpv — это не фатально.
const CRITICAL_OPTIONS: &[&str] = &["config", "vo", "idle"];

const OBSERVED_PROPERTIES: &[(&str, i32)] = &[
    ("time-pos", MPV_FORMAT_DOUBLE),
    ("duration", MPV_FORMAT_DOUBLE),
    ("pause", MPV_FORMAT_FLAG),
    ("volume", MPV_FORMAT_DOUBLE),
    ("mute", MPV_FORMAT_FLAG),
    ("speed", MPV_FORMAT_DOUBLE),
    ("media-title", MPV_FORMAT_STRING),
    ("paused-for-cache", MPV_FORMAT_FLAG),
];
