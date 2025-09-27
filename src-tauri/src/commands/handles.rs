use serde::Deserialize;

use crate::types::{AccountStatus, WeChatHandleInfo, WeChatHandleSummary};

#[derive(Deserialize)]
pub struct CloseHandlePayload {
    handles: Vec<WeChatHandleInfo>,
}

#[cfg(windows)]
use crate::windows::multi::{
    close_handles as close_handles_impl,
    find_wechat_handles,
    HandleInfo as NativeHandleInfo,
    ProcessHandleSummary as NativeHandleSummary,
};

#[cfg(windows)]
fn convert_summary(native: NativeHandleSummary) -> WeChatHandleSummary {
    WeChatHandleSummary {
        pid: native.pid,
        handles: native
            .handles
            .into_iter()
            .map(WeChatHandleInfo::from)
            .collect(),
    }
}

#[cfg(windows)]
impl From<NativeHandleInfo> for WeChatHandleInfo {
    fn from(value: NativeHandleInfo) -> Self {
        WeChatHandleInfo {
            process_id: value.process_id,
            handle_value: value.handle_value,
            object_name: value.object_name,
        }
    }
}

#[cfg(windows)]
#[tauri::command]
pub fn list_wechat_handles() -> Result<Vec<WeChatHandleSummary>, String> {
    let natives = find_wechat_handles();
    Ok(natives.into_iter().map(convert_summary).collect())
}

#[cfg(not(windows))]
#[tauri::command]
pub fn list_wechat_handles() -> Result<Vec<WeChatHandleSummary>, String> {
    Err("仅支持 Windows".into())
}

#[cfg(windows)]
#[tauri::command]
pub fn close_wechat_handles(payload: CloseHandlePayload) -> Result<Vec<u32>, String> {
    let natives: Vec<NativeHandleInfo> = payload
        .handles
        .into_iter()
        .map(|info| NativeHandleInfo {
            process_id: info.process_id,
            handle_value: info.handle_value,
            object_name: info.object_name,
        })
        .collect();
    Ok(close_handles_impl(&natives))
}

#[cfg(not(windows))]
#[tauri::command]
pub fn close_wechat_handles(_: CloseHandlePayload) -> Result<Vec<u32>, String> {
    Err("仅支持 Windows".into())
}

#[cfg(windows)]
#[tauri::command]
pub fn terminate_wechat_account(wxid: String) -> Result<String, String> {
    let terminated = crate::windows::multi::terminate_accounts(&wxid)?;
    if terminated.is_empty() {
        return Err("未找到匹配的在线进程".into());
    }

    Ok(format!(
        "已终止 {} 个进程: {}",
        terminated.len(),
        terminated
            .into_iter()
            .map(|pid| pid.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

#[cfg(not(windows))]
#[tauri::command]
pub fn terminate_wechat_account(_wxid: String) -> Result<String, String> {
    Err("仅支持 Windows".into())
}

#[cfg(windows)]
#[tauri::command]
pub fn detect_wechat_status(wxids: Vec<String>) -> Vec<AccountStatus> {
    use std::collections::HashSet;

    let normalized_targets: HashSet<String> = wxids
        .iter()
        .map(|wxid| wxid.to_ascii_lowercase())
        .collect();
    crate::logger::info(format!(
        "[detect_wechat_status] received {} wxids: {}",
        normalized_targets.len(),
        normalized_targets
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    ));
    let active = crate::windows::multi::active_wxids(&normalized_targets);

    crate::logger::info(format!(
        "[detect_wechat_status] active matches: {}",
        active
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    ));

    let result: Vec<AccountStatus> = wxids
        .into_iter()
        .map(|wxid| {
            let normalized = wxid.to_ascii_lowercase();
            let online = active.contains(&normalized);
            AccountStatus { wxid, online }
        })
        .collect();

    crate::logger::info(format!(
        "[detect_wechat_status] returning statuses: {}",
        result
            .iter()
            .map(|item| format!("{}:{}", item.wxid, if item.online { "online" } else { "offline" }))
            .collect::<Vec<_>>()
            .join(", ")
    ));

    result
}

#[cfg(not(windows))]
#[tauri::command]
pub fn detect_wechat_status(wxids: Vec<String>) -> Vec<AccountStatus> {
    wxids
        .into_iter()
        .map(|wxid| AccountStatus { wxid, online: false })
        .collect()
}
