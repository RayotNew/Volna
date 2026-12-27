//! Минимальные FFI-объявления libmpv.
//!
//! Мы не линкуемся с libmpv на этапе сборки, а загружаем `libmpv-2.dll`
//! во время выполнения через `libloading`. Это позволяет собирать плеер
//! без установленного mpv SDK и понятно сообщать об отсутствующей библиотеке.

#![allow(non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;

use libloading::Library;

pub type mpv_handle = c_void;
pub type mpv_render_context = c_void;

// --- mpv_format -----------------------------------------------------------
pub const MPV_FORMAT_NONE: i32 = 0;
pub const MPV_FORMAT_STRING: i32 = 1;
pub const MPV_FORMAT_FLAG: i32 = 3;
pub const MPV_FORMAT_INT64: i32 = 4;
pub const MPV_FORMAT_DOUBLE: i32 = 5;

// --- mpv_event_id ---------------------------------------------------------
pub const MPV_EVENT_NONE: i32 = 0;
pub const MPV_EVENT_SHUTDOWN: i32 = 1;
pub const MPV_EVENT_LOG_MESSAGE: i32 = 2;
pub const MPV_EVENT_END_FILE: i32 = 7;
pub const MPV_EVENT_FILE_LOADED: i32 = 8;
pub const MPV_EVENT_PROPERTY_CHANGE: i32 = 22;

// --- mpv_end_file_reason --------------------------------------------------
pub const MPV_END_FILE_REASON_EOF: i32 = 0;
pub const MPV_END_FILE_REASON_STOP: i32 = 2;
pub const MPV_END_FILE_REASON_QUIT: i32 = 3;
pub const MPV_END_FILE_REASON_ERROR: i32 = 4;
pub const MPV_END_FILE_REASON_REDIRECT: i32 = 5;

// --- mpv_render_param_type ------------------------------------------------
pub const MPV_RENDER_PARAM_API_TYPE: i32 = 1;
pub const MPV_RENDER_PARAM_SW_SIZE: i32 = 17;
pub const MPV_RENDER_PARAM_SW_FORMAT: i32 = 18;
pub const MPV_RENDER_PARAM_SW_STRIDE: i32 = 19;
pub const MPV_RENDER_PARAM_SW_POINTER: i32 = 20;

#[repr(C)]
pub struct mpv_event {
    pub event_id: i32,
    pub error: i32,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_event_property {
    pub name: *const std::ffi::c_char,
    pub format: i32,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_event_end_file {
    pub reason: i32,
    pub error: i32,
    pub playlist_entry_id: i64,
    pub playlist_insert_id: i64,
    pub playlist_insert_num_entries: i32,
}

#[repr(C)]
pub struct mpv_event_log_message {
    pub prefix: *const std::ffi::c_char,
    pub level: *const std::ffi::c_char,
    pub text: *const std::ffi::c_char,
    pub log_level: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct mpv_render_param {
    pub type_: i32,
    pub data: *mut c_void,
}

pub type MpvRenderUpdateFn = unsafe extern "C" fn(*mut c_void);

type FnCreate = unsafe extern "C" fn() -> *mut mpv_handle;
type FnInitialize = unsafe extern "C" fn(*mut mpv_handle) -> i32;
type FnTerminateDestroy = unsafe extern "C" fn(*mut mpv_handle);
type FnSetOptionString = unsafe extern "C" fn(*mut mpv_handle, *const i8, *const i8) -> i32;
type FnSetProperty = unsafe extern "C" fn(*mut mpv_handle, *const i8, i32, *mut c_void) -> i32;
type FnGetProperty = unsafe extern "C" fn(*mut mpv_handle, *const i8, i32, *mut c_void) -> i32;
type FnGetPropertyString = unsafe extern "C" fn(*mut mpv_handle, *const i8) -> *mut i8;
type FnFree = unsafe extern "C" fn(*mut c_void);
type FnCommand = unsafe extern "C" fn(*mut mpv_handle, *const *const i8) -> i32;
type FnErrorString = unsafe extern "C" fn(i32) -> *const i8;
type FnRequestLogMessages = unsafe extern "C" fn(*mut mpv_handle, *const i8) -> i32;
type FnObserveProperty = unsafe extern "C" fn(*mut mpv_handle, u64, *const i8, i32) -> i32;
type FnWaitEvent = unsafe extern "C" fn(*mut mpv_handle, f64) -> *const mpv_event;
type FnWakeup = unsafe extern "C" fn(*mut mpv_handle);
type FnClientApiVersion = unsafe extern "C" fn() -> u64;

type FnRenderContextCreate = unsafe extern "C" fn(
    *mut *mut mpv_render_context,
    *mut mpv_handle,
    *mut mpv_render_param,
) -> i32;
type FnRenderContextSetUpdateCallback = unsafe extern "C" fn(
    *mut mpv_render_context,
    Option<MpvRenderUpdateFn>,
    *mut c_void,
);
type FnRenderContextUpdate = unsafe extern "C" fn(*mut mpv_render_context) -> u64;
type FnRenderContextRender =
    unsafe extern "C" fn(*mut mpv_render_context, *mut mpv_render_param) -> i32;
type FnRenderContextFree = unsafe extern "C" fn(*mut mpv_render_context);

/// Загруженная библиотека libmpv и все нужные точки входа.
pub struct MpvLib {
    _library: Library,
    pub path: PathBuf,
    pub create: FnCreate,
    pub initialize: FnInitialize,
    pub terminate_destroy: FnTerminateDestroy,
    pub set_option_string: FnSetOptionString,
    pub set_property: FnSetProperty,
    pub get_property: FnGetProperty,
    pub get_property_string: FnGetPropertyString,
    pub free: FnFree,
    pub command: FnCommand,
    pub error_string: FnErrorString,
    pub request_log_messages: FnRequestLogMessages,
    pub observe_property: FnObserveProperty,
    pub wait_event: FnWaitEvent,
    pub wakeup: FnWakeup,
    pub client_api_version: FnClientApiVersion,
    pub render_context_create: FnRenderContextCreate,
    pub render_context_set_update_callback: FnRenderContextSetUpdateCallback,
    pub render_context_update: FnRenderContextUpdate,
    pub render_context_render: FnRenderContextRender,
    pub render_context_free: FnRenderContextFree,
}

impl MpvLib {
    /// Ищет и загружает `libmpv-2.dll`.
    ///
    /// Порядок поиска:
    /// 1. переменная окружения `VOLNA_LIBMPV` (полный путь к DLL);
    /// 2. `<папка exe>/libmpv-2.dll` и `<папка exe>/runtime/libmpv-2.dll`;
    /// 3. `<текущая папка>/runtime/libmpv-2.dll`;
    /// 4. `<папка проекта>/runtime/libmpv-2.dll` (при запуске через `cargo run`);
    /// 5. обычный поиск Windows по `PATH`.
    pub fn load() -> Result<Arc<Self>, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();

        if let Some(custom) = std::env::var_os("VOLNA_LIBMPV") {
            candidates.push(PathBuf::from(custom));
        }

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("libmpv-2.dll"));
                candidates.push(dir.join("runtime").join("libmpv-2.dll"));
            }
        }

        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("runtime").join("libmpv-2.dll"));
            candidates.push(cwd.join("libmpv-2.dll"));
        }

        let manifest_runtime = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("runtime")
            .join("libmpv-2.dll");
        candidates.push(manifest_runtime);

        candidates.push(PathBuf::from("libmpv-2.dll"));

        let mut errors: Vec<String> = Vec::new();
        for candidate in &candidates {
            // Для относительного имени "libmpv-2.dll" не проверяем существование:
            // пусть его поищет сам загрузчик Windows (PATH).
            let is_bare_name = candidate.components().count() == 1;
            if !is_bare_name && !candidate.is_file() {
                continue;
            }
            match unsafe { Library::new(candidate) } {
                Ok(library) => {
                    let lib = unsafe { Self::from_library(library, candidate.clone())? };
                    return Ok(Arc::new(lib));
                }
                Err(err) => errors.push(format!("{}: {err}", candidate.display())),
            }
        }

        let mut message = String::from(
            "Не удалось загрузить libmpv-2.dll.\n\
             Убедитесь, что файл лежит рядом с volna.exe или в подпапке runtime.\n",
        );
        if !errors.is_empty() {
            message.push_str("\nПопытки загрузки:\n");
            for err in errors {
                message.push_str("  • ");
                message.push_str(&err);
                message.push('\n');
            }
        }
        Err(message)
    }

    unsafe fn from_library(library: Library, path: PathBuf) -> Result<Self, String> {
        macro_rules! sym {
            ($name:literal, $ty:ty) => {{
                let symbol: libloading::Symbol<'_, $ty> = library
                    .get(concat!($name, "\0").as_bytes())
                    .map_err(|e| format!("символ {} не найден: {e}", $name))?;
                *symbol
            }};
        }

        let lib = Self {
            create: sym!("mpv_create", FnCreate),
            initialize: sym!("mpv_initialize", FnInitialize),
            terminate_destroy: sym!("mpv_terminate_destroy", FnTerminateDestroy),
            set_option_string: sym!("mpv_set_option_string", FnSetOptionString),
            set_property: sym!("mpv_set_property", FnSetProperty),
            get_property: sym!("mpv_get_property", FnGetProperty),
            get_property_string: sym!("mpv_get_property_string", FnGetPropertyString),
            free: sym!("mpv_free", FnFree),
            command: sym!("mpv_command", FnCommand),
            error_string: sym!("mpv_error_string", FnErrorString),
            request_log_messages: sym!("mpv_request_log_messages", FnRequestLogMessages),
            observe_property: sym!("mpv_observe_property", FnObserveProperty),
            wait_event: sym!("mpv_wait_event", FnWaitEvent),
            wakeup: sym!("mpv_wakeup", FnWakeup),
            client_api_version: sym!("mpv_client_api_version", FnClientApiVersion),
            render_context_create: sym!("mpv_render_context_create", FnRenderContextCreate),
            render_context_set_update_callback: sym!(
                "mpv_render_context_set_update_callback",
                FnRenderContextSetUpdateCallback
            ),
            render_context_update: sym!("mpv_render_context_update", FnRenderContextUpdate),
            render_context_render: sym!("mpv_render_context_render", FnRenderContextRender),
            render_context_free: sym!("mpv_render_context_free", FnRenderContextFree),
            _library: library,
            path,
        };
        Ok(lib)
    }
}
