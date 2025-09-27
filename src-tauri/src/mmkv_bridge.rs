use serde_json::{Map, Value};
use std::ffi::{c_void, CStr, CString};
use std::os::raw::{c_char, c_uchar};
use std::path::Path;
use std::ptr::{self, NonNull};

#[repr(C)]
struct MmkvBridgeString {
    data: *const c_char,
    len: usize,
}

extern "C" {
    fn mmkv_bridge_initialize(root_dir: *const c_char);
    fn mmkv_bridge_open(
        root_dir: *const c_char,
        mmap_id: *const c_char,
        crypt_key: *const c_uchar,
        crypt_key_len: usize,
    ) -> *mut c_void;
    fn mmkv_bridge_close(handle: *mut c_void);
    fn mmkv_bridge_dump_json(handle: *mut c_void) -> MmkvBridgeString;
    fn mmkv_bridge_string_free(string: MmkvBridgeString);
    fn mmkv_bridge_clear_all(handle: *mut c_void) -> bool;
    fn mmkv_bridge_set_string(
        handle: *mut c_void,
        key: *const c_char,
        value: *const c_char,
        value_len: usize,
    ) -> bool;
    fn mmkv_bridge_set_bool(handle: *mut c_void, key: *const c_char, value: bool) -> bool;
    fn mmkv_bridge_set_int32(handle: *mut c_void, key: *const c_char, value: i32) -> bool;
    fn mmkv_bridge_set_int64(handle: *mut c_void, key: *const c_char, value: i64) -> bool;
    fn mmkv_bridge_set_uint64(handle: *mut c_void, key: *const c_char, value: u64) -> bool;
    fn mmkv_bridge_set_double(handle: *mut c_void, key: *const c_char, value: f64) -> bool;
    fn mmkv_bridge_set_bytes(
        handle: *mut c_void,
        key: *const c_char,
        data: *const c_uchar,
        data_len: usize,
    ) -> bool;
    fn mmkv_bridge_sync(handle: *mut c_void) -> bool;
    fn mmkv_bridge_last_error() -> *const c_char;
    fn mmkv_bridge_clear_error();
}

pub struct Mmkv {
    handle: NonNull<c_void>,
}

impl Mmkv {
    pub fn open(root_dir: &Path, mmap_id: &str, crypt_key: Option<&[u8]>) -> Result<Self, String> {
        let root_cstr = match path_to_cstring(root_dir) {
            Ok(value) => value,
            Err(err) => return Err(err),
        };
        let mmap_cstr = CString::new(mmap_id).map_err(|_| "mmap_id contains null byte".to_string())?;

        unsafe {
            mmkv_bridge_initialize(root_cstr.as_ptr());
            mmkv_bridge_clear_error();

            let (key_ptr, key_len);
            if let Some(key) = crypt_key {
                key_ptr = key.as_ptr();
                key_len = key.len();
            } else {
                key_ptr = ptr::null();
                key_len = 0;
            }

            let handle_ptr = mmkv_bridge_open(
                root_cstr.as_ptr(),
                mmap_cstr.as_ptr(),
                key_ptr,
                key_len,
            );

            let handle = NonNull::new(handle_ptr)
                .ok_or_else(|| last_error_message().unwrap_or_else(|| "mmkv_bridge_open failed".into()))?;

            Ok(Self { handle })
        }
    }

    pub fn dump_json(&self) -> Result<Value, String> {
        unsafe {
            mmkv_bridge_clear_error();
            let raw = mmkv_bridge_dump_json(self.handle.as_ptr());
            if raw.data.is_null() || raw.len == 0 {
                mmkv_bridge_string_free(raw);
                return Err(last_error_message().unwrap_or_else(|| "mmkv_bridge_dump_json returned empty".into()));
            }
            let slice = std::slice::from_raw_parts(raw.data as *const u8, raw.len);
            let json: Value = serde_json::from_slice(slice)
                .map_err(|err| format!("解析 JSON 失败: {err}"))?;
            mmkv_bridge_string_free(raw);
            Ok(json)
        }
    }

    pub fn clear_all(&self) -> Result<(), String> {
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(mmkv_bridge_clear_all(self.handle.as_ptr()), "mmkv_bridge_clear_all failed")
        }
    }

    pub fn set_string(&self, key: &str, value: &str) -> Result<(), String> {
        let key_c = CString::new(key).map_err(|_| "key contains null byte".to_string())?;
        let bytes = value.as_bytes();
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(
                mmkv_bridge_set_string(
                    self.handle.as_ptr(),
                    key_c.as_ptr(),
                    bytes.as_ptr() as *const c_char,
                    bytes.len(),
                ),
                "mmkv_bridge_set_string failed",
            )
        }
    }

    pub fn set_bool(&self, key: &str, value: bool) -> Result<(), String> {
        let key_c = CString::new(key).map_err(|_| "key contains null byte".to_string())?;
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(
                mmkv_bridge_set_bool(self.handle.as_ptr(), key_c.as_ptr(), value),
                "mmkv_bridge_set_bool failed",
            )
        }
    }

    pub fn set_int32(&self, key: &str, value: i32) -> Result<(), String> {
        let key_c = CString::new(key).map_err(|_| "key contains null byte".to_string())?;
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(
                mmkv_bridge_set_int32(self.handle.as_ptr(), key_c.as_ptr(), value),
                "mmkv_bridge_set_int32 failed",
            )
        }
    }

    pub fn set_int64(&self, key: &str, value: i64) -> Result<(), String> {
        let key_c = CString::new(key).map_err(|_| "key contains null byte".to_string())?;
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(
                mmkv_bridge_set_int64(self.handle.as_ptr(), key_c.as_ptr(), value),
                "mmkv_bridge_set_int64 failed",
            )
        }
    }

    pub fn set_uint64(&self, key: &str, value: u64) -> Result<(), String> {
        let key_c = CString::new(key).map_err(|_| "key contains null byte".to_string())?;
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(
                mmkv_bridge_set_uint64(self.handle.as_ptr(), key_c.as_ptr(), value),
                "mmkv_bridge_set_uint64 failed",
            )
        }
    }

    pub fn set_double(&self, key: &str, value: f64) -> Result<(), String> {
        let key_c = CString::new(key).map_err(|_| "key contains null byte".to_string())?;
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(
                mmkv_bridge_set_double(self.handle.as_ptr(), key_c.as_ptr(), value),
                "mmkv_bridge_set_double failed",
            )
        }
    }

    pub fn set_bytes(&self, key: &str, data: &[u8]) -> Result<(), String> {
        let key_c = CString::new(key).map_err(|_| "key contains null byte".to_string())?;
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(
                mmkv_bridge_set_bytes(
                    self.handle.as_ptr(),
                    key_c.as_ptr(),
                    if data.is_empty() {
                        std::ptr::null()
                    } else {
                        data.as_ptr()
                    },
                    data.len(),
                ),
                "mmkv_bridge_set_bytes failed",
            )
        }
    }

    pub fn sync(&self) -> Result<(), String> {
        unsafe {
            mmkv_bridge_clear_error();
            ensure_success(mmkv_bridge_sync(self.handle.as_ptr()), "mmkv_bridge_sync failed")
        }
    }
}

impl Drop for Mmkv {
    fn drop(&mut self) {
        unsafe {
            mmkv_bridge_close(self.handle.as_ptr());
        }
    }
}

fn path_to_cstring(path: &Path) -> Result<CString, String> {
    let path_str = path
        .to_str()
        .ok_or_else(|| "path contains invalid UTF-8".to_string())?;
    CString::new(path_str).map_err(|_| "path contains interior null byte".to_string())
}

fn last_error_message() -> Option<String> {
    unsafe {
        let ptr = mmkv_bridge_last_error();
        if ptr.is_null() {
            None
        } else {
            Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
        }
    }
}

fn ensure_success(ok: bool, fallback: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(last_error_message().unwrap_or_else(|| fallback.to_string()))
    }
}

fn decode_hex_bytes(value: &str) -> Option<Vec<u8>> {
    let trimmed = value.trim();
    if trimmed.len() < 3 {
        return None;
    }
    if !trimmed.starts_with("0x") && !trimmed.starts_with("0X") {
        return None;
    }
    let hex = &trimmed[2..];
    if hex.len() % 2 != 0 || hex.is_empty() {
        return None;
    }
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    let chars: Vec<char> = hex.chars().collect();
    for chunk in chars.chunks(2) {
        let hi = chunk.get(0)?.to_digit(16)?;
        let lo = chunk.get(1)?.to_digit(16)?;
        bytes.push(((hi << 4) | lo) as u8);
    }
    Some(bytes)
}

pub fn restore_from_map(
    root_dir: &Path,
    mmap_id: &str,
    crypt_key: Option<&[u8]>,
    map: &Map<String, Value>,
) -> Result<bool, String> {
    if map.is_empty() {
        return Ok(false);
    }

    let mmkv = Mmkv::open(root_dir, mmap_id, crypt_key)?;
    mmkv.clear_all()?;

    for (key, value) in map {
        match value {
            Value::String(text) => {
                if let Some(bytes) = decode_hex_bytes(text) {
                    mmkv.set_bytes(key, &bytes)?;
                } else {
                    mmkv.set_string(key, text)?;
                }
            }
            Value::Bool(flag) => {
                mmkv.set_bool(key, *flag)?;
            }
            Value::Number(num) => {
                if num.is_i64() {
                    let val = num
                        .as_i64()
                        .ok_or_else(|| format!("无法解析 {key} 的整型值"))?;
                    if val >= i32::MIN as i64 && val <= i32::MAX as i64 {
                        mmkv.set_int32(key, val as i32)?;
                    } else {
                        mmkv.set_int64(key, val)?;
                    }
                } else if num.is_u64() {
                    let val = num
                        .as_u64()
                        .ok_or_else(|| format!("无法解析 {key} 的无符号整型值"))?;
                    mmkv.set_uint64(key, val)?;
                } else if num.is_f64() {
                    let val = num
                        .as_f64()
                        .ok_or_else(|| format!("无法解析 {key} 的浮点值"))?;
                    mmkv.set_double(key, val)?;
                }
            }
            Value::Null => {}
            _ => {
                // 对于对象或数组，降级存为字符串，避免丢失信息。
                let serialized = value.to_string();
                mmkv.set_string(key, &serialized)?;
            }
        }
    }

    mmkv.sync()?;
    Ok(true)
}
