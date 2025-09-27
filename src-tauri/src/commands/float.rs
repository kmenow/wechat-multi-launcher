use std::collections::HashMap;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::commands::accounts::list_cached_accounts;
use crate::float_window::{self, FloatWindowManager, FloatWindowSnapshot};

#[cfg(windows)]
use crate::commands::handles::detect_wechat_status;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FloatAccount {
    pub wxid: String,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub online: bool,
}

#[tauri::command]
pub fn show_float_window(
    app: AppHandle,
    manager: State<FloatWindowManager>,
) -> Result<FloatWindowSnapshot, String> {
    float_window::ensure_initialized(&app, manager.inner())
}

#[tauri::command]
pub fn float_set_visibility(
    app: AppHandle,
    manager: State<FloatWindowManager>,
    visible: bool,
) -> Result<FloatWindowSnapshot, String> {
    float_window::set_visibility(&app, manager.inner(), visible)
}

#[tauri::command]
pub fn float_get_state(manager: State<FloatWindowManager>) -> FloatWindowSnapshot {
    float_window::current_state(manager.inner())
}

#[tauri::command]
pub fn float_accounts() -> Result<Vec<FloatAccount>, String> {
    let cached = list_cached_accounts()?;

    #[cfg(windows)]
    let status_map: HashMap<String, bool> = {
        let wxids: Vec<String> = cached.iter().map(|item| item.wxid.clone()).collect();
        detect_wechat_status(wxids)
            .into_iter()
            .map(|status| (status.wxid, status.online))
            .collect()
    };

    #[cfg(not(windows))]
    let status_map: HashMap<String, bool> = HashMap::new();

    let accounts = cached
        .into_iter()
        .map(|info| {
            let online = status_map.get(&info.wxid).copied().unwrap_or(false);
            FloatAccount {
                wxid: info.wxid,
                nickname: info.nickname,
                avatar_url: info.avatar_url,
                online,
            }
        })
        .collect();

    Ok(accounts)
}

#[tauri::command]
pub fn float_apply_shape(
    app: AppHandle,
    compact: bool,
) -> Result<(), String> {
    float_window::apply_shape(&app, compact)
}
