use std::fs;
use std::path::Path;
use std::time::Duration;

use chrono::Local;
use serde::Deserialize;

use crate::cache::GLOBAL_SNAPSHOT_NAME;
#[cfg(windows)]
use crate::cache::NET_HOST_FILES;
use crate::logger;
use crate::path_utils::app_cache_root;

#[cfg(windows)]
use crate::windows::{
    multi::{close_handles as close_handles_impl, find_wechat_handles, HandleInfo as NativeHandleInfo},
    paths,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineArgs {
    pub wxid: String,
}

#[cfg(windows)]
#[tauri::command]
pub fn offline_multi_open(args: OfflineArgs) -> Result<String, String> {
    let wxid = args.wxid;

    // 1) find snapshot under cache/<wxid>/
    let cache_dir = app_cache_root().join(&wxid);
    logger::info(format!(
        "[offline_multi_open] start restore for wxid={} from {}",
        wxid,
        cache_dir.display()
    ));
    if !cache_dir.exists() {
        return Err(format!("未找到缓存目录: {}", cache_dir.display()));
    }
    let latest = GLOBAL_SNAPSHOT_NAME.to_string();
    if !cache_dir.join(&latest).exists() {
        return Err("未发现全局配置备份".into());
    }

    // 2) try to release locks (mutex + config-related files) before restoring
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
        "[offline_multi_open] closing {} mutex handles before restore",
        candidates.len()
    ));
    let _ = close_handles_impl(&candidates);
    // give the system a moment to release mappings
    std::thread::sleep(Duration::from_millis(150));

    // 3) restore to all_users/config
    let base = paths::first_existing_xwechat_root().ok_or_else(|| "未找到 xwechat_files 目录".to_string())?;
    let dest_dir = base.join("all_users").join("config");
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;

    let copy_file = |src: &Path, dst: &Path| -> std::result::Result<(), String> {
        logger::info(format!(
            "[offline_multi_open] restoring file {} -> {}",
            src.display(),
            dst.display()
        ));
        match fs::copy(src, dst) {
            Ok(_) => Ok(()),
            Err(err) => {
                if let Some(code) = err.raw_os_error() {
                    if code == 1224 {
                        let restart_delete_dir = {
                            let candidates = ["RestartDelete", "restart_delete", "restartdelete"];
                            let mut existing = None;
                            for name in &candidates {
                                let path = dest_dir.join(name);
                                if path.exists() {
                                    existing = Some(path);
                                    break;
                                }
                            }
                            existing.unwrap_or_else(|| dest_dir.join("RestartDelete"))
                        };
                        fs::create_dir_all(&restart_delete_dir).map_err(|err| {
                            format!(
                                "创建 RestartDelete 目录 {} 失败: {err}",
                                restart_delete_dir.display()
                            )
                        })?;

                        let timestamp = Local::now().format("%Y%m%d_%H%M%S");
                        let base_name = dst
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("global_config");
                        let backup_name = format!("{base_name}_{timestamp}.bak");
                        let backup = restart_delete_dir.join(backup_name);

                        let renamed = if dst.exists() {
                            logger::info(format!(
                                "[offline_multi_open] destination locked, moving {} -> {}",
                                dst.display(),
                                backup.display()
                            ));
                            fs::rename(dst, &backup).map_err(|rename_err| {
                                format!(
                                    "目标文件正被占用（用户映射），尝试移动到 {} 失败: {}",
                                    backup.display(),
                                    rename_err
                                )
                            })?;
                            true
                        } else {
                            false
                        };
                        fs::copy(src, dst).map_err(|copy_err| {
                            if renamed {
                                format!(
                                    "目标文件正被占用（用户映射）。已暂存到 {}，但重新写入失败: {}",
                                    backup.display(),
                                    copy_err
                                )
                            } else {
                                format!(
                                    "目标文件正被占用（用户映射），且再次写入失败: {}",
                                    copy_err
                                )
                            }
                        })?;
                        Ok(())
                    } else {
                        Err(err.to_string())
                    }
                } else {
                    Err(err.to_string())
                }
            }
        }
    };

    let copy_variant = |ext: &str, src_dir: &Path, dst_dir: &Path| -> std::result::Result<bool, String> {
        let src_name = if ext.is_empty() { latest.clone() } else { format!("{latest}{ext}") };
        let src = src_dir.join(src_name);
        if !src.exists() {
            return Ok(false);
        }
        let dst_name = if ext.is_empty() { "global_config".to_string() } else { format!("global_config{ext}") };
        let dst = dst_dir.join(dst_name);
        copy_file(&src, &dst)?;
        Ok(true)
    };

    let mut restored = 0usize;
    for ext in ["", ".crc", ".mmkv", ".mmkv.crc"].iter() {
        restored += if copy_variant(ext, &cache_dir, &dest_dir)? { 1 } else { 0 };
    }

    let net_snapshot = cache_dir.join("net");
    if net_snapshot.exists() {
        if let Some(net_dest) = paths::xwechat_net_dir() {
            fs::create_dir_all(&net_dest)
                .map_err(|err| format!("确保 net 目录存在失败: {err}"))?;

            logger::info(format!(
                "[offline_multi_open] restoring net snapshot {} -> {}",
                net_snapshot.display(),
                net_dest.display()
            ));

            let host_snapshot = net_snapshot.join("host");
            if host_snapshot.exists() {
                let host_dest = net_dest.join("host");
                fs::create_dir_all(&host_dest)
                    .map_err(|err| format!("创建 host 目标目录失败: {err}"))?;
                for name in NET_HOST_FILES {
                    let src = host_snapshot.join(name);
                    if !src.exists() {
                        logger::warn(format!(
                            "[offline_multi_open] host snapshot缺失文件 {}，跳过",
                            src.display()
                        ));
                        continue;
                    }
                    let dest_file = host_dest.join(name);
                    if dest_file.exists() {
                        logger::info(format!(
                            "[offline_multi_open] overwriting host file {}",
                            dest_file.display()
                        ));
                    } else {
                        logger::info(format!(
                            "[offline_multi_open] restoring host file {} -> {}",
                            src.display(),
                            dest_file.display()
                        ));
                    }
                    fs::copy(&src, &dest_file)
                        .map_err(|err| format!("还原 host 文件 {name} 失败: {err}"))?;
                }
            }

            for name in ["psk.key", "tlsregion.ini"] {
                let src = net_snapshot.join(name);
                if src.exists() {
                    let dest = net_dest.join(name);
                    if dest.exists() {
                        fs::remove_file(&dest)
                            .map_err(|err| format!("删除 {name} 失败: {err}"))?;
                    }
                    logger::info(format!(
                        "[offline_multi_open] restoring file {} -> {}",
                        src.display(),
                        dest.display()
                    ));
                    fs::copy(&src, &dest)
                        .map_err(|err| format!("还原 {name} 失败: {err}"))?;
                }
            }
        }
    }

    if restored == 0 {
        return Err("快照存在但未找到任何可还原的文件".into());
    }

    // 4) launch wechat
    let exe = paths::locate_wechat_exe().ok_or_else(|| "无法从注册表获取 WeChat 安装路径".to_string())?;
    std::process::Command::new(&exe)
        .spawn()
        .map_err(|e| format!("启动 WeChat 失败: {}", e))?;

    Ok(format!("已还原 {} 个文件，并启动 WeChat: {}", restored, exe.display()))
}

#[cfg(not(windows))]
#[tauri::command]
pub fn offline_multi_open(_: OfflineArgs) -> Result<String, String> {
    Err("仅支持 Windows".into())
}
