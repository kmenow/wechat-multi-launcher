use serde::Deserialize;
use tauri::AppHandle;

use crate::tray::{self, TrayAccount};

#[derive(Deserialize)]
pub struct TrayAccountPayload {
    pub wxid: String,
    pub nickname: Option<String>,
    pub online: bool,
}

#[tauri::command]
pub fn update_tray_accounts(app_handle: AppHandle, accounts: Vec<TrayAccountPayload>) -> Result<(), String> {
    let mapped: Vec<TrayAccount> = accounts
        .into_iter()
        .map(|item| TrayAccount {
            wxid: item.wxid,
            nickname: item.nickname,
            online: item.online,
        })
        .collect();
    tray::update_accounts(&app_handle, mapped)
}