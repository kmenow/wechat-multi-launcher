use std::collections::HashMap;
use std::collections::HashSet;
use std::ffi::{c_void, OsString};
use std::mem::size_of;
use std::os::windows::ffi::OsStringExt;

use once_cell::sync::Lazy;
use serde::Serialize;
use crate::logger;
use std::collections::HashSet as StdHashSet;
use std::time::Instant;
use windows::Win32::Foundation::{
    CloseHandle, DuplicateHandle, HANDLE, STATUS_INFO_LENGTH_MISMATCH, DUPLICATE_CLOSE_SOURCE,
    DUPLICATE_SAME_ACCESS,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess,
    OpenProcess,
    OpenProcessToken,
    TerminateProcess,
    PROCESS_DUP_HANDLE,
    PROCESS_QUERY_INFORMATION,
    PROCESS_TERMINATE,
    PROCESS_VM_READ,
};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::Foundation::LUID;
use windows::core::{PCWSTR, w};
use windows::Wdk::Foundation::{NtQueryObject, OBJECT_INFORMATION_CLASS};
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS};

const OBJECT_NAME_INFORMATION_CLASS: OBJECT_INFORMATION_CLASS = OBJECT_INFORMATION_CLASS(1);
const OBJECT_TYPE_INFORMATION_CLASS: OBJECT_INFORMATION_CLASS = OBJECT_INFORMATION_CLASS(2);
const SYSTEM_EXTENDED_HANDLE_INFORMATION_CLASS: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(64);

static WECHAT_PROCESS_NAME: Lazy<&'static str> = Lazy::new(|| "weixin.exe");
static MUTEX_PATTERNS: Lazy<Vec<&'static str>> = Lazy::new(|| vec![
    "WeChatMutex",
    "WXAutoRunMutex",
    // From user logs: instance identity mutex observed in the wild
    "XWeChat_App_Instance_Identity_Mutex_Name",
    // Keep older heuristics (note: '*' is literal here, kept for backward compatibility)
    "Global\\*AppCache",
    "Global\\*WeChat",
]);

#[derive(Debug, Serialize, Clone)]
pub struct HandleInfo {
    pub process_id: u32,
    pub handle_value: usize,
    pub object_name: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct ProcessHandleSummary {
    pub pid: u32,
    pub handles: Vec<HandleInfo>,
}

fn os_string_from_wstr(buffer: &[u16]) -> String {
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..len])
        .to_string_lossy()
        .into_owned()
}

fn enumerate_processes() -> Vec<u32> {
    let snapshot = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
        Ok(handle) => handle,
        Err(_) => return vec![],
    };

    let mut entry = PROCESSENTRY32W::default();
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

    let mut result = Vec::new();
    let mut success = unsafe { Process32FirstW(snapshot, &mut entry).is_ok() };
    while success {
        let exe_name = os_string_from_wstr(&entry.szExeFile);
        if exe_name.eq_ignore_ascii_case(*WECHAT_PROCESS_NAME) {
            result.push(entry.th32ProcessID);
        }
        success = unsafe { Process32NextW(snapshot, &mut entry).is_ok() };
    }

    let _ = unsafe { CloseHandle(snapshot) };
    result
}

fn query_handle_name(handle: HANDLE) -> Option<String> {
    let mut return_length: u32 = 0;

    let status = unsafe {
        NtQueryObject(
            handle,
            OBJECT_NAME_INFORMATION_CLASS,
            None,
            0,
            Some(&mut return_length),
        )
    };

    if status != STATUS_INFO_LENGTH_MISMATCH {
        return None;
    }

    let mut buffer = vec![0u8; return_length as usize];
    let status = unsafe {
        NtQueryObject(
            handle,
            OBJECT_NAME_INFORMATION_CLASS,
            Some(buffer.as_mut_ptr() as *mut c_void),
            return_length,
            Some(&mut return_length),
        )
    };

    if status.0 < 0 {
        return None;
    }

    #[repr(C)]
    struct ObjectNameInformation {
        length: u16,
        maximum_length: u16,
        buffer: *const u16,
    }

    let info = unsafe { &*(buffer.as_ptr() as *const ObjectNameInformation) };
    if info.buffer.is_null() || info.length == 0 {
        return None;
    }

    let slice = unsafe { std::slice::from_raw_parts(info.buffer, (info.length / 2) as usize) };
    Some(OsString::from_wide(slice).to_string_lossy().into_owned())
}

fn query_handle_type_name(handle: HANDLE) -> Option<String> {
    let mut return_length: u32 = 0;

    let status = unsafe { NtQueryObject(handle, OBJECT_TYPE_INFORMATION_CLASS, None, 0, Some(&mut return_length)) };
    if status != STATUS_INFO_LENGTH_MISMATCH {
        return None;
    }

    let mut buffer = vec![0u8; return_length as usize];
    let status = unsafe {
        NtQueryObject(
            handle,
            OBJECT_TYPE_INFORMATION_CLASS,
            Some(buffer.as_mut_ptr() as *mut c_void),
            return_length,
            Some(&mut return_length),
        )
    };
    if status.0 < 0 {
        return None;
    }

    #[repr(C)]
    struct UnicodeString {
        length: u16,
        maximum_length: u16,
        buffer: *const u16,
    }

    // OBJECT_TYPE_INFORMATION starts with UNICODE_STRING TypeName.
    let type_name = unsafe { &*(buffer.as_ptr() as *const UnicodeString) };
    if type_name.buffer.is_null() || type_name.length == 0 {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(type_name.buffer, (type_name.length / 2) as usize) };
    Some(OsString::from_wide(slice).to_string_lossy().into_owned())
}

#[cfg(windows)]
fn enable_debug_privilege() -> Result<(), ()> {
    logger::info("[handles] enabling SeDebugPrivilege".to_string());
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .is_err()
        {
            logger::warn("[handles] OpenProcessToken failed".to_string());
            return Err(());
        }

        let mut luid = LUID::default();
        if LookupPrivilegeValueW(PCWSTR::null(), w!("SeDebugPrivilege"), &mut luid).is_err() {
            let _ = CloseHandle(token);
            logger::warn("[handles] LookupPrivilegeValueW failed".to_string());
            return Err(());
        }

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };

        let _ = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        let _ = CloseHandle(token);
    }
    logger::info("[handles] SeDebugPrivilege applied".to_string());
    Ok(())
}

pub fn find_wechat_handles() -> Vec<ProcessHandleSummary> {
    let start = Instant::now();
    // Best-effort: enable SeDebugPrivilege to improve handle duplication/name resolution.
    if enable_debug_privilege().is_err() {
        logger::warn("[handles] failed to enable SeDebugPrivilege".to_string());
    }
    let process_ids = enumerate_processes();
    if process_ids.is_empty() {
        logger::warn("[handles] enumerate_processes returned empty".to_string());
        return vec![];
    }
    let process_set: HashSet<u32> = process_ids.into_iter().collect();

    let mut buffer_length: u32 = 1 << 18;
    let mut buffer: Vec<u8> = vec![0; buffer_length as usize];

    loop {
        logger::info(format!("[handles] NtQuerySystemInformation request size {}", buffer_length));
        let status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_EXTENDED_HANDLE_INFORMATION_CLASS,
                buffer.as_mut_ptr() as *mut c_void,
                buffer_length,
                &mut buffer_length,
            )
        };

        if status == STATUS_INFO_LENGTH_MISMATCH {
            logger::info(format!(
                "[handles] NtQuerySystemInformation length mismatch, resizing to {}",
                buffer_length
            ));
            buffer.resize(buffer_length as usize, 0);
            continue;
        }

        if status.0 < 0 {
            logger::error(format!(
                "[handles] NtQuerySystemInformation failed with status: 0x{:X}",
                status.0
            ));
            return vec![];
        }

        break;
    }

    #[repr(C)]
    struct SystemHandleInformationHeader {
        handle_count: usize,
        reserved: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SystemHandleEntry {
        object: *mut c_void,
        unique_process_id: usize,
        handle_value: usize,
        granted_access: u32,
        creator_backtrace_index: u16,
        object_type_index: u16,
        handle_attributes: u32,
        reserved: u32,
    }

    let header = unsafe { &*(buffer.as_ptr() as *const SystemHandleInformationHeader) };
    let handle_count = header.handle_count;
    let entries_ptr = unsafe { buffer.as_ptr().add(size_of::<SystemHandleInformationHeader>()) };
    let entries = unsafe { std::slice::from_raw_parts(entries_ptr as *const SystemHandleEntry, handle_count) };

    let mut summaries: HashMap<u32, ProcessHandleSummary> = HashMap::new();

    for entry in entries {
        let pid = entry.unique_process_id as u32;
        if !process_set.contains(&pid) {
            continue;
        }
        logger::info(format!(
            "[handles] processing handle for pid={} value=0x{:X}",
            pid,
            entry.handle_value
        ));
        let handle_value = entry.handle_value as usize;

        let process = match unsafe {
            OpenProcess(
                PROCESS_DUP_HANDLE | PROCESS_QUERY_INFORMATION | PROCESS_VM_READ,
                false,
                pid,
            )
        } {
            Ok(handle) => handle,
            Err(_) => continue,
        };

        let mut duplicated = HANDLE::default();
        let status = unsafe {
            DuplicateHandle(
                process,
                HANDLE(handle_value as usize as *mut c_void),
                GetCurrentProcess(),
                &mut duplicated,
                0,
                false,
                DUPLICATE_SAME_ACCESS,
            )
        };

        let _ = unsafe { CloseHandle(process) };
        if status.is_err() {
            continue;
        }

        let _type_name = query_handle_type_name(duplicated);
        if let Some(name) = query_handle_name(duplicated) {
            let include = {
                let lower = name.to_ascii_lowercase();
                MUTEX_PATTERNS.iter().any(|pattern| name.contains(pattern))
                    || lower.contains("wxid_")
                    || lower.contains("global_config")
                    || lower.ends_with(".mmkv")
                    || lower.contains("\\all_users\\config")
            };
            if include {
                logger::info(format!(
                    "[handles] included handle pid={} name={}",
                    pid,
                    name
                ));
                summaries
                    .entry(pid)
                    .or_insert_with(|| ProcessHandleSummary { pid, handles: Vec::new() })
                    .handles.push(HandleInfo {
                        process_id: pid,
                        handle_value,
                        object_name: name,
                    });
            }
        }

        let _ = unsafe { CloseHandle(duplicated) };
    }

    let elapsed = start.elapsed();
    logger::info(format!(
        "[handles] find_wechat_handles finished in {} ms, matched {} processes",
        elapsed.as_millis(),
        summaries.len()
    ));

    summaries.into_values().collect()
}

pub fn terminate_process(pid: u32) -> std::result::Result<(), String> {
    logger::info(format!("[handles] terminating process pid={}", pid));
    unsafe {
        let process = match OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_INFORMATION, false, pid) {
            Ok(handle) => handle,
            Err(err) => {
                return Err(format!("打开进程 {} 失败: {}", pid, err));
            }
        };

        let result = TerminateProcess(process, 1);
        let _ = CloseHandle(process);
        match result {
            Ok(()) => Ok(()),
            Err(err) => Err(format!("终止进程 {} 失败: {}", pid, err)),
        }
    }
}

pub fn terminate_accounts(wxid: &str) -> std::result::Result<Vec<u32>, String> {
    let normalized = wxid.to_ascii_lowercase();
    let mut terminated = StdHashSet::new();

    for summary in find_wechat_handles() {
        if summary
            .handles
            .iter()
            .any(|handle| handle.object_name.to_ascii_lowercase().contains(&normalized))
        {
            match terminate_process(summary.pid) {
                Ok(()) => {
                    terminated.insert(summary.pid);
                }
                Err(err) => {
                    logger::warn(format!(
                        "[handles] failed to terminate pid {} for wxid {}: {}",
                        summary.pid, wxid, err
                    ));
                }
            }
        }
    }

    Ok(terminated.into_iter().collect())
}

pub fn close_handles(handles: &[HandleInfo]) -> Vec<u32> {
    let mut closed_pids = Vec::new();

    for info in handles {
        let process = match unsafe {
            OpenProcess(PROCESS_DUP_HANDLE | PROCESS_QUERY_INFORMATION, false, info.process_id)
        } {
            Ok(handle) => handle,
            Err(_) => continue,
        };

        let mut duplicated = HANDLE::default();
        let status = unsafe {
            DuplicateHandle(
                process,
                HANDLE(info.handle_value as usize as *mut c_void),
                GetCurrentProcess(),
                &mut duplicated,
                0,
                false,
                DUPLICATE_CLOSE_SOURCE,
            )
        };

        let _ = unsafe { CloseHandle(process) };
        if status.is_ok() {
            closed_pids.push(info.process_id);
        }
        if !duplicated.is_invalid() {
            let _ = unsafe { CloseHandle(duplicated) };
        }
    }

    closed_pids
}

pub fn active_wxids(targets: &HashSet<String>) -> HashSet<String> {
    let mut matched = HashSet::new();
    if targets.is_empty() {
        return matched;
    }

    logger::info(format!(
        "[handles] scanning {} targets: {}",
        targets.len(),
        targets
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    ));

    for summary in find_wechat_handles() {
        for handle in summary.handles {
            let lower = handle.object_name.to_ascii_lowercase();
            logger::info(format!(
                "[handles] pid={} handle={} name={} lowercase={}",
                summary.pid,
                handle.handle_value,
                handle.object_name,
                lower
            ));
            for candidate in targets {
                if matched.contains(candidate) {
                    continue;
                }
                if lower.contains(candidate) {
                    logger::info(format!(
                        "[handles] matched wxid={} via handle {}",
                        candidate,
                        handle.object_name
                    ));
                    matched.insert(candidate.clone());
                }
            }
        }
        if matched.len() == targets.len() {
            logger::info("[handles] all targets matched, stopping scan".to_string());
            break;
        }
    }

    matched
}
