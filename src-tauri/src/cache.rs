use std::fs::{self, create_dir_all, read_to_string, write};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{logger, path_utils};

pub type Result<T> = std::result::Result<T, io::Error>;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct CachedAccount {
    pub auto_auth_key: Option<String>,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub updated_at: String,
    pub content_hash: String,
    pub last_snapshot: Option<String>,
    #[serde(default)]
    pub raw: Option<Value>,
}

/// 全局配置快照在缓存目录下使用的固定文件名前缀。
pub const GLOBAL_SNAPSHOT_NAME: &str = "global";
#[cfg(windows)]
pub const NET_HOST_FILES: [&str; 5] = [
    "ipportrecords2.xml",
    "networkid_mapped.xml",
    "hostredirect.ini",
    "host-redirect.xml",
    "ip.ini",
];

fn cache_root() -> PathBuf {
    path_utils::app_cache_root()
}

fn account_dir(wxid: &str) -> PathBuf {
    cache_root().join(wxid)
}

fn config_file(wxid: &str) -> PathBuf {
    account_dir(wxid).join("config.json")
}

fn snapshot_path(wxid: &str, name: &str) -> PathBuf {
    account_dir(wxid).join(name)
}

pub fn snapshot_temp_dir(wxid: &str) -> PathBuf {
    account_dir(wxid).join("__snapshot_tmp")
}

pub fn load_latest(wxid: &str) -> Result<Option<CachedAccount>> {
    let path = config_file(wxid);
    if !path.exists() {
        return Ok(None);
    }
    let data = read_to_string(path)?;
    let value = serde_json::from_str(&data)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    Ok(Some(value))
}

pub fn save_snapshot(wxid: &str, snapshot_name: &str, source_file: &Path) -> Result<()> {
    let dir = account_dir(wxid);
    create_dir_all(&dir)?;
    let dest = snapshot_path(wxid, snapshot_name);
    let size = fs::metadata(source_file).map(|meta| meta.len()).unwrap_or(0);
    let extra = if snapshot_name.starts_with(GLOBAL_SNAPSHOT_NAME) && size == 0 {
        " [warn: global snapshot size is 0 bytes]"
    } else if snapshot_name.starts_with(GLOBAL_SNAPSHOT_NAME) && size <= 4096 {
        " [note: global snapshot size <= 4KB]"
    } else {
        ""
    };
    logger::info(format!(
        "[cache] snapshot file {} ({} bytes) -> {}{}",
        source_file.display(),
        size,
        dest.display(),
        extra
    ));
    fs::copy(source_file, &dest)?;
    Ok(())
}

pub fn save_directory_snapshot(wxid: &str, snapshot_name: &str, source_dir: &Path) -> Result<()> {
    if !source_dir.exists() {
        return Ok(());
    }
    let dir = account_dir(wxid);
    create_dir_all(&dir)?;
    let dest = snapshot_path(wxid, snapshot_name);
    if dest.exists() {
        logger::info(format!(
            "[cache] clear previous directory snapshot {}",
            dest.display()
        ));
        fs::remove_dir_all(&dest)?;
    }
    logger::info(format!(
        "[cache] snapshot directory {} -> {}",
        source_dir.display(),
        dest.display()
    ));
    copy_dir_recursive(source_dir, &dest)
}

#[cfg(windows)]
pub fn save_net_snapshot(wxid: &str, snapshot_name: &str, net_dir: &Path) -> Result<()> {
    if !net_dir.exists() {
        return Ok(());
    }

    let dir = account_dir(wxid);
    create_dir_all(&dir)?;
    let dest = snapshot_path(wxid, snapshot_name);
    if dest.exists() {
        fs::remove_dir_all(&dest)?;
    }

    logger::info(format!(
        "[cache] snapshot net directory {} -> {}",
        net_dir.display(),
        dest.display()
    ));
    create_dir_all(&dest)?;

    let host_src = net_dir.join("host");
    if host_src.exists() {
        let host_dest = dest.join("host");
        create_dir_all(&host_dest)?;
        for name in NET_HOST_FILES {
            let src = host_src.join(name);
            if src.exists() {
                let target = host_dest.join(name);
                logger::info(format!(
                    "[cache] snapshot host file {} -> {}",
                    src.display(),
                    target.display()
                ));
                fs::copy(&src, &target)?;
            } else {
                logger::warn(format!(
                    "[cache] host file {} missing, skipping",
                    src.display()
                ));
            }
        }
    } else {
        logger::warn(format!(
            "[cache] skip host directory for net snapshot: {} 不存在",
            host_src.display()
        ));
    }

    for name in ["psk.key", "tlsregion.ini"] {
        let src = net_dir.join(name);
        if src.exists() {
            let target = dest.join(name);
            logger::info(format!(
                "[cache] snapshot file {} -> {}",
                src.display(),
                target.display()
            ));
            fs::copy(&src, &target)?;
        } else {
            logger::warn(format!(
                "[cache] skip optional net file {} (missing)",
                src.display()
            ));
        }
    }

    Ok(())
}

pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if file_type.is_dir() {
            logger::info(format!(
                "[fs] recurse directory {} -> {}",
                entry.path().display(),
                target.display()
            ));
            copy_dir_recursive(&entry.path(), &target)?;
        } else if file_type.is_file() {
            logger::info(format!(
                "[fs] copy file {} -> {}",
                entry.path().display(),
                target.display()
            ));
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub fn update_latest(wxid: &str, value: &CachedAccount) -> Result<()> {
    let dir = account_dir(wxid);
    create_dir_all(&dir)?;
    let path = config_file(wxid);
    let json = serde_json::to_string_pretty(value)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
    write(path, json)
}
