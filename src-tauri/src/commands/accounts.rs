use std::fs;
use std::path::Path;

use chrono::Utc;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::cache::{
    load_latest,
    save_snapshot,
    snapshot_temp_dir,
    update_latest,
    CachedAccount,
    GLOBAL_SNAPSHOT_NAME,
};
#[cfg(windows)]
use crate::cache::save_net_snapshot;
use crate::logger;
use crate::mmkv_bridge::Mmkv;
use crate::path_utils::{
    app_cache_root,
    auto_xwechat_base,
    determine_mmkv_root,
    dir_name_eq,
    normalize_input_path,
};
use crate::types::{CachedAccountInfo, ProfileEntry};
use crate::DEFAULT_CRYPT_KEY;

#[cfg(windows)]
use crate::windows::paths;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DumpArgs {
    #[serde(default)]
    #[serde(alias = "root_dir")]
    pub root_dir: Option<String>,
    #[serde(alias = "mmap_id")]
    pub mmap_id: String,
    #[serde(default)]
    #[serde(alias = "crypt_key")]
    pub crypt_key: Option<String>,
}

#[tauri::command]
pub fn list_profiles(base_path: Option<String>) -> Result<Vec<ProfileEntry>, String> {
    let mut root = if let Some(path) = normalize_input_path(base_path) {
        path
    } else {
        #[cfg(windows)]
        {
            auto_xwechat_base()?.join("all_users")
        }
        #[cfg(not(windows))]
        {
            return Err("请提供目录".into());
        }
    };

    if root.is_file() {
        if let Some(parent) = root.parent() {
            root = parent.to_path_buf();
        }
    }

    if dir_name_eq(&root, "config") {
        if let Some(parent) = root.parent() {
            root = parent.to_path_buf();
        }
    }

    if !dir_name_eq(&root, "all_users") {
        let candidate = root.join("all_users");
        if candidate.is_dir() {
            root = candidate;
        }
    }

    if !root.exists() {
        return Err(format!("目录不存在: {}", root.display()));
    }

    let mut profiles = Vec::new();
    let entries = fs::read_dir(&root)
        .map_err(|err| format!("无法读取目录 {}: {}", root.display(), err))?;

    for entry in entries {
        let entry = entry.map_err(|err| format!("遍历目录失败: {}", err))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|err| format!("获取条目类型失败: {}", err))?;

        if file_type.is_dir() {
            profiles.push(ProfileEntry {
                name: entry
                    .file_name()
                    .to_string_lossy()
                    .into_owned(),
                path: path.display().to_string(),
            });
        }
    }

    Ok(profiles)
}

#[tauri::command]
pub fn list_cached_accounts() -> Result<Vec<CachedAccountInfo>, String> {
    let root = app_cache_root();
    if !root.exists() {
        logger::info("[list_cached_accounts] cache directory missing".to_string());
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(&root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let wxid = entry.file_name().to_string_lossy().into_owned();
        let cfg_path = path.join("config.json");
        if !cfg_path.exists() {
            logger::warn(format!(
                "[list_cached_accounts] skip {} - missing config.json",
                path.display()
            ));
            continue;
        }
        if let Ok(text) = fs::read_to_string(&cfg_path) {
            match serde_json::from_str::<CachedAccount>(&text) {
                Ok(cfg) => {
                    items.push(CachedAccountInfo {
                        wxid,
                        nickname: cfg.nickname,
                        avatar_url: cfg.avatar_url,
                        raw: cfg.raw,
                    });
                }
                Err(err) => {
                    logger::warn(format!(
                        "[list_cached_accounts] invalid config {}: {}",
                        cfg_path.display(),
                        err
                    ));
                }
            }
        }
    }
    logger::info(format!(
        "[list_cached_accounts] returning {} entries",
        items.len()
    ));
    Ok(items)
}

#[tauri::command]
pub fn dump_mmkv(args: DumpArgs) -> Result<Value, String> {
    let root = determine_mmkv_root(args.root_dir, &args.mmap_id)?;
    let key_bytes = args.crypt_key.as_ref().map(|key| key.as_bytes());
    let json = {
        let reader = Mmkv::open(&root, &args.mmap_id, key_bytes)?;
        let dump = reader.dump_json()?;
        logger::info(format!(
            "[mmkv] dumped {} entries from {}",
            dump.as_object().map(|o| o.len()).unwrap_or(0),
            root.display()
        ));
        drop(reader);
        dump
    };
    if let Err(err) = sync_cache(&json, &root, &args.mmap_id) {
        logger::error(format!("failed to sync cache: {err}"));
    }
    Ok(json)
}

fn sync_cache(value: &Value, root_dir: &Path, mmap_id: &str) -> std::result::Result<(), String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "MMKV 数据格式不正确".to_string())?;

    let wxid = [
        "mmkv_key_user_name",
        "mmkv_key_latest_login_username",
        "mmkv_key_latest_login_user_name",
        "mmkv_key_last_login_username",
    ]
    .iter()
    .find_map(|key| obj.get(*key).and_then(|value| value.as_str()))
    .map(|value| value.to_string())
    .ok_or_else(|| "未找到 wxid 信息".to_string())?;

    logger::info(format!(
        "[sync_cache] processing wxid={} root={} mmap={}",
        wxid,
        root_dir.display(),
        mmap_id
    ));

    let auto_auth_key = obj
        .get("mmkv_key_auto_auth_key")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    if auto_auth_key
        .as_ref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        logger::warn(format!(
            "[sync_cache] skip wxid={} due to missing mmkv_key_auto_auth_key",
            wxid
        ));
        return Ok(());
    }

    let nickname = obj
        .get("mmkv_key_nick_name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let avatar_url = obj
        .get("mmkv_key_head_img_url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let mut hasher = Sha256::new();
    hasher
        .update(serde_json::to_vec(value).map_err(|err| err.to_string())?);
    let content_hash = format!("{:x}", hasher.finalize());

    let mut new_data = CachedAccount {
        auto_auth_key: auto_auth_key.clone(),
        nickname,
        avatar_url,
        updated_at: Utc::now().to_rfc3339(),
        content_hash: content_hash.clone(),
        last_snapshot: None,
        raw: Some(value.clone()),
    };

    let latest = load_latest(&wxid).map_err(|err| err.to_string())?;
    let mut write_latest = false;
    let mut needs_snapshot = false;

    if let Some(existing) = latest {
        if existing.content_hash != new_data.content_hash {
            needs_snapshot = true;
            write_latest = true;
            new_data.last_snapshot = existing.last_snapshot;
        } else if existing.auto_auth_key != new_data.auto_auth_key {
            write_latest = true;
            new_data.updated_at = existing.updated_at;
            new_data.last_snapshot = existing.last_snapshot;
        } else {
            new_data.updated_at = existing.updated_at;
            new_data.last_snapshot = existing.last_snapshot;
            new_data.raw = existing.raw;
        }
    } else {
        needs_snapshot = true;
        write_latest = true;
    }

    if needs_snapshot {
        let global_updated = stage_and_promote_snapshot(&wxid, root_dir, mmap_id)?;
        if global_updated {
            new_data.last_snapshot = Some(GLOBAL_SNAPSHOT_NAME.to_string());
        }
        #[cfg(windows)]
        snapshot_net_if_available(&wxid);
    } else {
        logger::info(format!("[sync_cache] content unchanged for wxid={}", wxid));
    }

    if write_latest {
        update_latest(&wxid, &new_data).map_err(|err| err.to_string())?;
        logger::info(format!("[sync_cache] wrote cache metadata for wxid={}", wxid));
    }

    Ok(())
}

fn stage_and_promote_snapshot(
    wxid: &str,
    root_dir: &Path,
    mmap_id: &str,
) -> std::result::Result<bool, String> {
    logger::info(format!(
        "[sync_cache] creating snapshot for wxid={} into cache/{}/",
        wxid,
        wxid
    ));
    let primary = root_dir.join(mmap_id);
    let primary_crc = {
        let mut p = primary.clone();
        p.set_extension("crc");
        p
    };
    let mmkv = root_dir.join(format!("{mmap_id}.mmkv"));
    let mmkv_crc = root_dir.join(format!("{mmap_id}.mmkv.crc"));

    let tmp_dir = snapshot_temp_dir(wxid);
    if tmp_dir.exists() {
        if let Err(err) = fs::remove_dir_all(&tmp_dir) {
            logger::warn(format!(
                "[sync_cache] failed to clear previous temp snapshot for {}: {}",
                wxid,
                err
            ));
        }
    }
    fs::create_dir_all(&tmp_dir).map_err(|err| err.to_string())?;

    let mut tmp_copied = false;

    let stage_file = |source: &Path, name: &str| -> std::result::Result<bool, String> {
        if !source.exists() {
            return Ok(false);
        }
        let dest = tmp_dir.join(name);
        logger::info(format!(
            "[cache] stage file {} -> {}",
            source.display(),
            dest.display()
        ));
        fs::copy(source, &dest)
            .map_err(|err| format!("无法暂存 {name}: {err}"))?;
        Ok(true)
    };

    if stage_file(&primary, GLOBAL_SNAPSHOT_NAME)? {
        tmp_copied = true;
    }
    if stage_file(&primary_crc, &format!("{GLOBAL_SNAPSHOT_NAME}.crc"))? {
        tmp_copied = true;
    }
    if stage_file(&mmkv, &format!("{GLOBAL_SNAPSHOT_NAME}.mmkv"))? {
        tmp_copied = true;
    }
    if stage_file(&mmkv_crc, &format!("{GLOBAL_SNAPSHOT_NAME}.mmkv.crc"))? {
        tmp_copied = true;
    }

    let mut copied_any = false;
    if tmp_copied {
        let mut verified = false;
        match Mmkv::open(&tmp_dir, GLOBAL_SNAPSHOT_NAME, Some(DEFAULT_CRYPT_KEY.as_bytes())) {
            Ok(reader) => {
                match reader.dump_json() {
                    Ok(dump) => {
                        let valid = dump
                            .as_object()
                            .map(|map| map.contains_key("mmkv_key_auto_auth_key") && !map.is_empty())
                            .unwrap_or(false);
                        if valid {
                            verified = true;
                        } else {
                            logger::warn(format!(
                                "[sync_cache] staged snapshot for {} missing关键数据，保持旧备份",
                                wxid
                            ));
                        }
                    }
                    Err(err) => {
                        logger::error(format!(
                            "[sync_cache] failed to verify staged snapshot for {}: {}",
                            wxid,
                            err
                        ));
                    }
                }
            }
            Err(err) => {
                logger::error(format!(
                    "[sync_cache] failed to open staged MMKV for {}: {}",
                    wxid,
                    err
                ));
            }
        }

        if verified {
            let mut final_copied = 0usize;
            for name in [
                GLOBAL_SNAPSHOT_NAME.to_string(),
                format!("{GLOBAL_SNAPSHOT_NAME}.crc"),
                format!("{GLOBAL_SNAPSHOT_NAME}.mmkv"),
                format!("{GLOBAL_SNAPSHOT_NAME}.mmkv.crc"),
            ] {
                let staged_path = tmp_dir.join(&name);
                if !staged_path.exists() {
                    continue;
                }
                if let Err(err) = save_snapshot(wxid, &name, &staged_path).map_err(|err| err.to_string()) {
                    logger::error(format!(
                        "[sync_cache] failed to finalize snapshot file {}: {}",
                        name,
                        err
                    ));
                    final_copied = 0;
                    break;
                } else {
                    final_copied += 1;
                }
            }
            if final_copied > 0 {
                copied_any = true;
            }
        }
    }

    if let Err(err) = fs::remove_dir_all(&tmp_dir) {
        logger::warn(format!(
            "[sync_cache] failed to clean staged snapshot for {}: {}",
            wxid,
            err
        ));
    }

    if !copied_any {
        if primary.exists() {
            save_snapshot(wxid, GLOBAL_SNAPSHOT_NAME, &primary)
                .map_err(|err| err.to_string())?;
            copied_any = true;
        }
        if primary_crc.exists() {
            save_snapshot(
                wxid,
                &format!("{GLOBAL_SNAPSHOT_NAME}.crc"),
                &primary_crc,
            )
            .map_err(|err| err.to_string())?;
            copied_any = true;
        }
        if mmkv.exists() {
            save_snapshot(
                wxid,
                &format!("{GLOBAL_SNAPSHOT_NAME}.mmkv"),
                &mmkv,
            )
            .map_err(|err| err.to_string())?;
            copied_any = true;
        }
        if mmkv_crc.exists() {
            save_snapshot(
                wxid,
                &format!("{GLOBAL_SNAPSHOT_NAME}.mmkv.crc"),
                &mmkv_crc,
            )
            .map_err(|err| err.to_string())?;
            copied_any = true;
        }
    }

    if copied_any {
        logger::info(format!("[sync_cache] snapshot completed for wxid={}", wxid));
    }

    Ok(copied_any)
}

#[cfg(windows)]
fn snapshot_net_if_available(wxid: &str) {
    if let Some(net_dir) = paths::xwechat_net_dir() {
        if net_dir.exists() {
            if let Err(err) = save_net_snapshot(wxid, "net", &net_dir) {
                logger::error(format!("failed to snapshot net directory: {err}"));
            }
        }
    }
}

#[cfg(not(windows))]
fn snapshot_net_if_available(_wxid: &str) {}
