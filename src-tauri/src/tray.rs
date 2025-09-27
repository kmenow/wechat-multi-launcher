use tauri::{
    image::Image,
    menu::{MenuBuilder, MenuItemBuilder},
    tray::TrayIconBuilder,
    App,
    AppHandle,
    Emitter,
    Manager,
};

use crate::float_window::{self, FloatWindowManager, FLOAT_WINDOW_LABEL};
use crate::logger;
use serde_json;
use tauri_plugin_positioner::{Position, WindowExt};

#[derive(Debug, Clone)]
pub struct TrayAccount {
    pub wxid: String,
    pub nickname: Option<String>,
    pub online: bool,
}

const ICON_ICO_BYTES: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/icons/icon.ico"));
const ICON_PNG_BYTES: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/icons/icon.png"));

fn load_tray_icon() -> Result<Image<'static>, String> {
    match Image::from_bytes(ICON_ICO_BYTES) {
        Ok(image) => return Ok(image),
        Err(err) => logger::warn(format!("托盘图标 ico 解析失败: {err}")),
    }

    match Image::from_bytes(ICON_PNG_BYTES) {
        Ok(image) => return Ok(image),
        Err(err) => logger::warn(format!("托盘图标 png 解析失败: {err}")),
    }

    logger::warn("托盘图标资源解析失败，使用透明占位图标");
    Ok(Image::new_owned(vec![0u8, 0u8, 0u8, 0u8], 1, 1))
}

pub fn init(app: &App) -> Result<(), String> {
    // 创建初始菜单项
    let show_item = MenuItemBuilder::with_id("show", "显示主窗口")
        .build(app)
        .map_err(|e| e.to_string())?;
    
    let float_show_item = MenuItemBuilder::with_id("float_show", "显示浮窗")
        .build(app)
        .map_err(|e| e.to_string())?;

    let quit_item = MenuItemBuilder::with_id("quit", "退出")
        .build(app)
        .map_err(|e| e.to_string())?;

    // 构建菜单
    let menu = MenuBuilder::new(app)
        .item(&show_item)
        .item(&float_show_item)
        .separator()
        .item(&quit_item)
        .build()
        .map_err(|e| e.to_string())?;
    
    // 创建托盘图标
    let icon = load_tray_icon()?;
    
    let _tray = TrayIconBuilder::with_id("wx4-tray")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)  // 左键点击显示窗口，不显示菜单
        .on_tray_icon_event(|tray, event| {
            tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
            if let tauri::tray::TrayIconEvent::Click { 
                button: tauri::tray::MouseButton::Left, 
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event {
                // 左键单击时显示主窗口
                let _ = tray.app_handle().emit("menu", serde_json::json!({ "id": "show" }));
            }
        })
        .on_menu_event(|app, event| {
            // 发送菜单事件到前端
            let id = event.id.as_ref();
            match id {
                "float_show" => {
                    let manager = app.state::<FloatWindowManager>();
                    if let Err(err) = float_window::set_visibility(app, manager.inner(), true) {
                        eprintln!("显示浮窗失败: {err}");
                    } else if let Some(window) = app.get_webview_window(FLOAT_WINDOW_LABEL) {
                        if let Err(err) = window.move_window(Position::TrayCenter) {
                            eprintln!("浮窗定位失败: {err}");
                        }
                    }
                }
                "quit" => {
                    let _ = app.exit(0);
                }
                _ => {
                    let _ = app.emit("menu", serde_json::json!({ "id": id }));
                }
            }
        })
        .build(app)
        .map_err(|e| e.to_string())?;

    logger::info("托盘初始化成功");
    Ok(())
}

pub fn update_accounts(_app_handle: &AppHandle, _accounts: Vec<TrayAccount>) -> Result<(), String> {
    // 在 Tauri v2 中，托盘菜单主要通过前端 API 管理
    // 这里只需要记录日志，实际的菜单更新在前端处理
    println!("Tray accounts updated");
    Ok(())
}
