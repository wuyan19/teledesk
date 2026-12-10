//! `tdjson` 动态库加载与最小 FFI 封装。
//!
//! 项目不链接 TDLib 导入库，而是在运行时从可执行文件目录（或
//! `TELEDESK_TDJSON_PATH`）加载 `tdjson.dll`；发布包只需携带该 DLL。
//! 本模块是唯一允许 `unsafe` 的地方，业务代码只看到安全封装。

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use libloading::Library;

use crate::TelegramError;

type CreateFn = unsafe extern "C" fn() -> *mut c_void;
type SendFn = unsafe extern "C" fn(*mut c_void, *const c_char);
type ReceiveFn = unsafe extern "C" fn(*mut c_void, c_double) -> *const c_char;
type DestroyFn = unsafe extern "C" fn(*mut c_void);
type SetLogVerbosityFn = unsafe extern "C" fn(c_int);

const LIBRARY_FILE: &str = if cfg!(windows) {
    "tdjson.dll"
} else {
    "libtdjson.so"
};

/// 进程内已加载的 tdjson 动态库。
pub struct TdjsonLibrary {
    _library: Library,
    create: CreateFn,
    send: SendFn,
    receive: ReceiveFn,
    destroy: DestroyFn,
    set_log_verbosity: Option<SetLogVerbosityFn>,
}

impl TdjsonLibrary {
    /// 加载全局共享的 tdjson 动态库。
    pub fn load_default() -> Result<Arc<Self>, TelegramError> {
        static LIBRARY: OnceLock<Arc<TdjsonLibrary>> = OnceLock::new();
        if let Some(library) = LIBRARY.get() {
            return Ok(Arc::clone(library));
        }

        let library = Arc::new(Self::open(&resolve_library_path())?);
        Ok(Arc::clone(LIBRARY.get_or_init(|| library)))
    }

    /// 从指定路径加载；测试和自定义部署使用。
    pub fn open(path: &Path) -> Result<Self, TelegramError> {
        // SAFETY: 符号签名与 TDLib 公开的 tdjson.h 一致；库句柄保存在结构体内，
        // 函数指针在库卸载前始终有效。
        unsafe {
            let library = Library::new(path).map_err(|error| {
                TelegramError::NativeLibrary(format!("加载 {} 失败: {error}", path.display()))
            })?;

            let create = *library
                .get::<CreateFn>(b"td_json_client_create\0")
                .map_err(|error| missing_symbol("td_json_client_create", &error))?;
            let send = *library
                .get::<SendFn>(b"td_json_client_send\0")
                .map_err(|error| missing_symbol("td_json_client_send", &error))?;
            let receive = *library
                .get::<ReceiveFn>(b"td_json_client_receive\0")
                .map_err(|error| missing_symbol("td_json_client_receive", &error))?;
            let destroy = *library
                .get::<DestroyFn>(b"td_json_client_destroy\0")
                .map_err(|error| missing_symbol("td_json_client_destroy", &error))?;
            let set_log_verbosity = library
                .get::<SetLogVerbosityFn>(b"td_set_log_verbosity_level\0")
                .ok()
                .map(|symbol| *symbol);

            Ok(Self {
                _library: library,
                create,
                send,
                receive,
                destroy,
                set_log_verbosity,
            })
        }
    }

    fn set_verbosity(&self, level: i32) {
        if let Some(set_log_verbosity) = self.set_log_verbosity {
            // SAFETY: 全局 TDLib 日志级别设置，无参数别名冲突。
            unsafe { set_log_verbosity(level) };
        }
    }
}

/// 单个 TDLib 客户端句柄。
pub struct TdjsonClient {
    library: Arc<TdjsonLibrary>,
    handle: *mut c_void,
    closed: AtomicBool,
}

// SAFETY: TDLib 的 tdjson 接口允许跨线程 send；receive 由唯一的接收线程调用，
// 句柄在销毁前保持有效。
unsafe impl Send for TdjsonClient {}
unsafe impl Sync for TdjsonClient {}

impl TdjsonClient {
    /// 创建客户端。
    pub fn create(library: Arc<TdjsonLibrary>, log_verbosity: i32) -> Result<Self, TelegramError> {
        library.set_verbosity(log_verbosity);
        // SAFETY: 无参数创建调用，返回句柄由本结构体独占。
        let handle = unsafe { (library.create)() };
        if handle.is_null() {
            return Err(TelegramError::NativeLibrary(
                "td_json_client_create 返回空指针".to_owned(),
            ));
        }
        Ok(Self {
            library,
            handle,
            closed: AtomicBool::new(false),
        })
    }

    /// 发送 JSON 请求；TDLib 的 `send` 不返回执行结果，响应通过接收线程回到调用方。
    pub fn send(&self, request: &str) -> Result<(), TelegramError> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(TelegramError::NotConnected("客户端已关闭".to_owned()));
        }
        let request = CString::new(request)
            .map_err(|error| TelegramError::Protocol(format!("请求包含非法字符: {error}")))?;
        // SAFETY: 句柄有效，C 字符串在调用期间存活。
        unsafe { (self.library.send)(self.handle, request.as_ptr()) };
        Ok(())
    }

    /// 阻塞等待一条 JSON 输出；超时返回 `None`。
    pub fn receive(&self, timeout_seconds: f64) -> Option<String> {
        // SAFETY: 只在唯一接收线程调用；返回指针由 TDLib 持有，立即复制为 Rust 字符串。
        let pointer = unsafe { (self.library.receive)(self.handle, timeout_seconds) };
        if pointer.is_null() {
            return None;
        }
        // SAFETY: 非空指针指向以 NUL 结尾的 UTF-8 文本。
        let text = unsafe { CStr::from_ptr(pointer) };
        Some(text.to_string_lossy().into_owned())
    }

    /// 销毁客户端；调用前必须停止接收线程。
    pub fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        // SAFETY: 唯一销毁调用，此后不再使用句柄。
        unsafe { (self.library.destroy)(self.handle) };
    }
}

impl Drop for TdjsonClient {
    fn drop(&mut self) {
        self.close();
    }
}

fn missing_symbol(name: &str, error: &libloading::Error) -> TelegramError {
    TelegramError::NativeLibrary(format!("tdjson 缺少符号 {name}: {error}"))
}

fn resolve_library_path() -> PathBuf {
    if let Some(path) = std::env::var_os("TELEDESK_TDJSON_PATH") {
        return PathBuf::from(path);
    }

    if let Ok(executable) = std::env::current_exe()
        && let Some(directory) = executable.parent()
    {
        let candidate = directory.join(LIBRARY_FILE);
        if candidate.exists() {
            return candidate;
        }
        // 测试二进制位于 target/<profile>/deps，向上查找一层即可命中可执行文件目录。
        if let Some(parent) = directory.parent() {
            let candidate = parent.join(LIBRARY_FILE);
            if candidate.exists() {
                return candidate;
            }
        }
    }

    PathBuf::from(LIBRARY_FILE)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use super::{TdjsonClient, TdjsonLibrary, resolve_library_path};

    fn vendored_library() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/tdlib/x64/tdjson-x64-1.8.70.dll")
    }

    #[test]
    fn resolves_library_from_executable_directory() {
        let path = resolve_library_path();
        assert!(
            path.exists() || path == Path::new(super::LIBRARY_FILE),
            "解析结果应指向存在的库或退回系统搜索: {}",
            path.display()
        );
    }

    #[test]
    fn loads_vendored_library_and_creates_client() {
        let path = vendored_library();
        if !path.exists() {
            return;
        }
        let library = TdjsonLibrary::open(&path).expect("tdjson 应能加载");
        let client = TdjsonClient::create(Arc::new(library), 0).expect("应能创建 TDLib 客户端");
        client.close();
    }
}
