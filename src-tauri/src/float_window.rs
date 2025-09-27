use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

#[cfg(windows)]
use windows_sys::Win32::Graphics::Gdi::{CreateEllipticRgn, DeleteObject, SetWindowRgn, HGDIOBJ};

pub const FLOAT_WINDOW_LABEL: &str = "main";

#[derive(Clone, Copy, Debug, Serialize)]
pub struct FloatWindowSnapshot {
    pub visible: bool,
    pub click_through: bool,
}

impl Default for FloatWindowSnapshot {
    fn default() -> Self {
        Self {
            visible: false,
            click_through: false,
        }
    }
}

pub struct FloatWindowManager {
    state: Mutex<FloatWindowSnapshot>,
}

impl Default for FloatWindowManager {
    fn default() -> Self {
        Self {
            state: Mutex::new(FloatWindowSnapshot::default()),
        }
    }
}

impl FloatWindowManager {
    pub fn snapshot(&self) -> FloatWindowSnapshot {
        self.state
            .lock()
            .map(|guard| *guard)
            .unwrap_or_else(|poisoned| *poisoned.into_inner())
    }

    pub fn update<F>(&self, mut apply: F) -> FloatWindowSnapshot
    where
        F: FnMut(&mut FloatWindowSnapshot),
    {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        apply(&mut guard);
        *guard
    }
}

fn window<R: Runtime>(app: &AppHandle<R>) -> Result<WebviewWindow<R>, String> {
    app.get_webview_window(FLOAT_WINDOW_LABEL)
        .ok_or_else(|| "未找到浮窗窗口".to_string())
}

pub fn ensure_initialized<R: Runtime>(
    app: &AppHandle<R>,
    manager: &FloatWindowManager,
) -> Result<FloatWindowSnapshot, String> {
    let float = window(app)?;
    float.show().map_err(|e| e.to_string())?;
    float
        .set_ignore_cursor_events(false)
        .map_err(|e| e.to_string())?;
    float
        .set_focusable(true)
        .map_err(|e| e.to_string())?;
    let snapshot = manager.update(|state| {
        state.visible = true;
        state.click_through = false;
    });
    Ok(snapshot)
}

pub fn set_visibility<R: Runtime>(
    app: &AppHandle<R>,
    manager: &FloatWindowManager,
    visible: bool,
) -> Result<FloatWindowSnapshot, String> {
    let float = window(app)?;
    if visible {
        float.show().map_err(|e| e.to_string())?;
        float
            .set_focusable(true)
            .map_err(|e| e.to_string())?;
        float
            .set_ignore_cursor_events(false)
            .map_err(|e| e.to_string())?;
    } else {
        float.hide().map_err(|e| e.to_string())?;
        float
            .set_ignore_cursor_events(false)
            .map_err(|e| e.to_string())?;
        float
            .set_focusable(false)
            .map_err(|e| e.to_string())?;
    }

    let snapshot = manager.update(|state| {
        state.visible = visible;
        state.click_through = false;
    });
    Ok(snapshot)
}

pub fn current_state(manager: &FloatWindowManager) -> FloatWindowSnapshot {
    manager.snapshot()
}

pub fn apply_shape<R: Runtime>(app: &AppHandle<R>, compact: bool) -> Result<(), String> {
    let float = window(app)?;

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};

        let hwnd = float.hwnd().map_err(|e| e.to_string())?;
        let hwnd_raw = hwnd.0 as windows_sys::Win32::Foundation::HWND;

        // 检查窗口是否有效且可见
        unsafe {
            if IsWindow(hwnd_raw) == 0 {
                return Err("窗口句柄无效".to_string());
            }

            if IsWindowVisible(hwnd_raw) == 0 {
                return Err("窗口不可见，无法设置形状".to_string());
            }

            if compact {
                // 直接使用预期的逻辑尺寸280x280，而不是依赖inner_size()
                // 因为window.innerWidth/Height显示正确，说明webview确实是280x280
                let logical_width = 450;
                let logical_height = 450;

                // 获取实际物理像素尺寸来计算DPI缩放
                let size = float.inner_size().map_err(|e| e.to_string())?;
                let physical_width = size.width as i32;
                let physical_height = size.height as i32;

                // 计算DPI缩放比例
                let scale_factor = (physical_width as f32 / logical_width as f32)
                    .max(physical_height as f32 / logical_height as f32);

                // 96px逻辑像素直径 = 48px逻辑像素半径，留出阴影空间
                let logical_radius = 56.0;
                let physical_radius = (logical_radius * scale_factor) as i32;

                // 使用逻辑尺寸计算中心点，然后转换为物理像素
                let logical_center_x = logical_width / 2;
                let logical_center_y = logical_height / 2;
                let physical_center_x = (logical_center_x as f32 * scale_factor) as i32;
                let physical_center_y = (logical_center_y as f32 * scale_factor) as i32;

                println!(
                    "Logical: {}x{}, Physical: {}x{}, scale: {:.2}, center: ({}, {}), radius: {}",
                    logical_width, logical_height, physical_width, physical_height,
                    scale_factor, physical_center_x, physical_center_y, physical_radius
                );

                // 创建圆形区域（椭圆，但宽高相等就是圆形）
                let region = CreateEllipticRgn(
                    physical_center_x - physical_radius,  // left
                    physical_center_y - physical_radius,  // top
                    physical_center_x + physical_radius,  // right
                    physical_center_y + physical_radius   // bottom
                );

                if region == 0 {
                    return Err("创建圆形区域失败".to_string());
                }

                // 设置窗口区域 - 只有圆形区域可见和可交互
                let result = SetWindowRgn(hwnd_raw, region, 1);
                if result == 0 {
                    let _ = DeleteObject(region as HGDIOBJ);
                    return Err("设置圆形窗口区域失败".to_string());
                }
                // 注意：region 现在由系统管理，不需要手动删除
            } else {
                // 移除窗口区域限制 - 整个窗口可见和可交互
                if SetWindowRgn(hwnd_raw, 0, 1) == 0 {
                    return Err("清除窗口区域失败".to_string());
                }
            }
        }
    }

    Ok(())
}
