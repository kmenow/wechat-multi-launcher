use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use crate::windows::paths;
use dirs_next::data_dir;

pub fn normalize_input_path(value: Option<String>) -> Option<PathBuf> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        }
    })
}

pub fn dir_name_eq(path: &Path, target: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case(target))
        .unwrap_or(false)
}

pub fn determine_mmkv_root(root_arg: Option<String>, mmap_id: &str) -> Result<PathBuf, String> {
    if let Some(mut user_path) = normalize_input_path(root_arg) {
        if user_path.is_file() {
            if let Some(parent) = user_path.parent() {
                user_path = parent.to_path_buf();
            }
        }

        if let Some(resolved) = resolve_mmkv_root(&user_path, mmap_id) {
            return Ok(resolved);
        }

        if user_path.join(mmap_id).exists() {
            return Ok(user_path);
        }

        return Err(format!(
            "未在提供的目录 {} 中找到 {mmap_id}，请检查路径是否正确",
            user_path.display()
        ));
    }

    #[cfg(windows)]
    {
        let base = auto_xwechat_base()?;
        if let Some(resolved) = resolve_mmkv_root(&base, mmap_id) {
            return Ok(resolved);
        }
        return Err(format!(
            "自动检测失败：在 {} 及常见子目录下未找到 {mmap_id}，请手动指定 root_dir",
            base.display()
        ));
    }

    #[cfg(not(windows))]
    {
        Err("请提供 root_dir".into())
    }
}

#[cfg(windows)]
pub fn auto_xwechat_base() -> Result<PathBuf, String> {
    let candidates = paths::candidate_xwechat_roots();
    if candidates.is_empty() {
        return Err("未找到任何可能的 xwechat_files 目录，请手动指定".into());
    }

    if let Some(found) = candidates
        .iter()
        .find(|p| p.join("all_users").join("config").exists())
    {
        return Ok(found.clone());
    }

    if let Some(found) = candidates.iter().find(|p| p.exists()) {
        return Ok(found.clone());
    }

    let attempted = candidates
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!(
        "未能定位 xwechat_files 目录，请手动指定。已尝试: {attempted}"
    ))
}

#[cfg(not(windows))]
pub fn auto_xwechat_base() -> Result<PathBuf, String> {
    Err("自动检测仅支持 Windows".into())
}

pub fn resolve_mmkv_root(base: &Path, mmap_id: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();

    let base_dir = if base.is_file() {
        base.parent()?.to_path_buf()
    } else {
        base.to_path_buf()
    };

    push_candidate_dir(base_dir.clone(), &mut seen, &mut candidates);

    if let Some(parent) = base_dir.parent() {
        push_candidate_dir(parent.to_path_buf(), &mut seen, &mut candidates);
    }

    push_candidate_dir(base_dir.join("config"), &mut seen, &mut candidates);
    push_candidate_dir(base_dir.join("all_users"), &mut seen, &mut candidates);
    push_candidate_dir(base_dir.join("all_users").join("config"), &mut seen, &mut candidates);

    if let Some(parent) = base_dir.parent() {
        push_candidate_dir(parent.join("all_users"), &mut seen, &mut candidates);
        push_candidate_dir(parent.join("all_users").join("config"), &mut seen, &mut candidates);
        push_candidate_dir(parent.join("config"), &mut seen, &mut candidates);
    }

    for candidate in candidates {
        if mmkv_exists(&candidate, mmap_id) {
            return Some(candidate);
        }
    }

    None
}

fn mmkv_exists(dir: &Path, mmap_id: &str) -> bool {
    if !dir.is_dir() {
        return false;
    }

    let primary = dir.join(mmap_id);
    if primary.exists() {
        return true;
    }

    let mut crc = primary.clone();
    crc.set_extension("crc");
    if crc.exists() {
        return true;
    }

    let mmkv = dir.join(format!("{mmap_id}.mmkv"));
    if mmkv.exists() {
        return true;
    }

    false
}

fn push_candidate_dir(path: PathBuf, seen: &mut HashSet<String>, out: &mut Vec<PathBuf>) {
    if !path.is_dir() {
        return;
    }
    let key = path.display().to_string().to_lowercase();
    if seen.insert(key) {
        out.push(path);
    }
}

pub fn app_data_root() -> PathBuf {
    let base = data_dir()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("wechat-multi-launcher")
}

pub fn app_cache_root() -> PathBuf {
    app_data_root().join("cache")
}

pub fn app_log_root() -> PathBuf {
    app_data_root().join("log")
}
