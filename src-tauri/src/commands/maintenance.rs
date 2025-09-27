#[cfg(windows)]
use crate::windows::{
    multi::{close_handles as close_handles_impl, find_wechat_handles, HandleInfo as NativeHandleInfo},
    paths,
};
use crate::logger;
use std::time::Duration;

#[cfg(windows)]
#[tauri::command]
pub fn clear_global_config() -> Result<String, String> {
    let base = paths::first_existing_xwechat_root()
        .ok_or_else(|| "未找到 xwechat_files 目录".to_string())?;
    let dir = base.join("all_users").join("config");

    let summaries = find_wechat_handles();
    let candidates: Vec<NativeHandleInfo> = summaries
        .into_iter()
        .flat_map(|s| s.handles)
        .filter(|h| {
            let lower = h.object_name.to_ascii_lowercase();
            lower.contains("mutex")
                || lower.contains("xwechat_app_instance_identity_mutex_name")
                || lower.contains("wechatmutex")
                || lower.contains("wxautorunmutex")
        })
        .collect();
    logger::info(format!(
        "[clear_global_config] closing {} mutex handles",
        candidates.len()
    ));
    let _ = close_handles_impl(&candidates);
    std::thread::sleep(Duration::from_millis(150));

    let mut removed = 0usize;
    for name in ["global_config", "global_config.crc"].iter() {
        let p = dir.join(name);
        if p.exists() {
            std::fs::remove_file(&p).map_err(|e| format!("删除 {name} 失败: {e}"))?;
            removed += 1;
        }
    }

    let exe = paths::locate_wechat_exe().ok_or_else(|| "无法从注册表获取 WeChat 安装路径".to_string())?;
    logger::info(format!(
        "[clear_global_config] launching WeChat executable {}",
        exe.display()
    ));
    std::process::Command::new(&exe)
        .spawn()
        .map_err(|e| format!("启动 WeChat 失败: {}", e))?;

    Ok(format!("已删除 {removed} 个配置文件，并重新启动 WeChat"))
}

#[cfg(not(windows))]
#[tauri::command]
pub fn clear_global_config() -> Result<String, String> {
    Err("仅支持 Windows".into())
}
