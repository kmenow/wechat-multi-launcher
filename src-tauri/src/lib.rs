mod cache;
mod commands;
mod float_window;
mod logger;
mod mmkv_bridge;
mod path_utils;
mod tray;
mod types;
#[cfg(windows)]
mod windows;

use tauri::Manager;

pub const DEFAULT_CRYPT_KEY: &str = "xwechat_crypt_key";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use commands::{
        float_accounts,
        float_get_state,
        float_apply_shape,
        float_set_visibility,
        show_float_window,
        clear_global_config,
        close_wechat_handles,
        detect_wechat_status,
        dump_mmkv,
        greet,
        list_cached_accounts,
        list_profiles,
        list_wechat_handles,
        offline_multi_open,
        terminate_wechat_account,
        update_tray_accounts,
    };

    use float_window::FloatWindowManager;

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(FloatWindowManager::default())
        .setup(|app| {
            // Initialize tray
            if let Err(err) = tray::init(app) {
                crate::logger::warn(format!("托盘初始化失败: {err}"));
            }

            let manager = app.state::<FloatWindowManager>();
            float_window::ensure_initialized(&app.handle(), manager.inner())
                .expect("Failed to initialize float window state");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            list_profiles,
            list_cached_accounts,
            dump_mmkv,
            list_wechat_handles,
            close_wechat_handles,
            detect_wechat_status,
            terminate_wechat_account,
            offline_multi_open,
            clear_global_config,
            update_tray_accounts,
            show_float_window,
            float_accounts,
            float_apply_shape,
            float_get_state,
            float_set_visibility
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
