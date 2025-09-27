use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use dirs_next::{config_dir, document_dir, home_dir};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const WEIXIN_REG_SUB_KEY: &str = "Software\\Tencent\\Weixin";
const WECHAT_REG_SUB_KEY: &str = "Software\\Tencent\\WeChat";
const FILE_SAVE_VALUE: &str = "FileSavePath";
const INSTALL_PATH_VALUE: &str = "InstallPath";
const DATA_DIR_NAME: &str = "xwechat_files";
const LEGACY_DATA_DIR_NAME: &str = "WeChat Files";

fn dir_name_eq(path: &Path, target: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case(target))
        .unwrap_or(false)
}

fn parse_config_hint(value: &str) -> Option<PathBuf> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.eq_ignore_ascii_case("MyDocument:") || trimmed.eq_ignore_ascii_case("MyDocument") {
        if let Some(doc) = document_dir() {
            return Some(trim_to_xwechat_root(doc.join("Tencent")));
        }
        return None;
    }

    // Normalize drive letter such as "G:" -> "G:\"
    let candidate = if trimmed.len() == 2 && trimmed.ends_with(':') {
        PathBuf::from(format!("{}\\", trimmed))
    } else {
        PathBuf::from(trimmed)
    };

    Some(trim_to_xwechat_root(candidate))
}

fn trim_to_xwechat_root(mut base: PathBuf) -> PathBuf {
    if dir_name_eq(&base, DATA_DIR_NAME) {
        return base;
    }
    if base.is_file() {
        if let Some(parent) = base.parent() {
            base = parent.to_path_buf();
        }
    }
    if dir_name_eq(&base, "config") {
        if let Some(parent) = base.parent() {
            base = parent.to_path_buf();
        }
    }
    if dir_name_eq(&base, "all_users") {
        if let Some(parent) = base.parent() {
            base = parent.to_path_buf();
        }
    }
    if !dir_name_eq(&base, DATA_DIR_NAME) {
        base = base.join(DATA_DIR_NAME);
    }
    base
}

fn read_filesave_path(sub_key: &str) -> Option<PathBuf> {
    let hive = RegKey::predef(HKEY_CURRENT_USER);
    let key = hive.open_subkey(sub_key).ok()?;
    let value: String = key.get_value(FILE_SAVE_VALUE).ok()?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

fn ensure_child_dir(mut base: PathBuf, dir_name: &str) -> PathBuf {
    if path_ends_with(&base, dir_name) {
        base
    } else {
        base.push(dir_name);
        base
    }
}

fn path_ends_with(path: &Path, dir_name: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case(dir_name))
        .unwrap_or(false)
}

fn push_candidate(path: PathBuf, seen: &mut HashSet<String>, out: &mut Vec<PathBuf>) {
    if path.as_os_str().is_empty() {
        return;
    }
    let normalized = path_string_lowercase(&path);
    if seen.insert(normalized) {
        out.push(path);
    }
}

fn path_string_lowercase(path: &Path) -> String {
    path.display().to_string().to_lowercase()
}

pub fn candidate_xwechat_roots() -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut candidates = Vec::new();

    if let Some(config_root) = config_dir().map(|dir| dir.join("Tencent").join("xwechat").join("config")) {
        if let Ok(entries) = fs::read_dir(&config_root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                if path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.eq_ignore_ascii_case("ini")).unwrap_or(false) {
                    if let Ok(content) = fs::read_to_string(&path) {
                        if let Some(hint) = content.lines().next().and_then(|line| parse_config_hint(line)) {
                            push_candidate(trim_to_xwechat_root(hint), &mut seen, &mut candidates);
                        }
                    }
                }
            }
        }
    }

    if let Some(base) = read_filesave_path(WEIXIN_REG_SUB_KEY) {
        let path = ensure_child_dir(base, DATA_DIR_NAME);
        push_candidate(path, &mut seen, &mut candidates);
    }

    if let Some(legacy_base) = read_filesave_path(WECHAT_REG_SUB_KEY) {
        let legacy_dir = ensure_child_dir(legacy_base.clone(), LEGACY_DATA_DIR_NAME);
        if let Some(parent) = legacy_dir.parent() {
            let path = parent.join(DATA_DIR_NAME);
            push_candidate(path, &mut seen, &mut candidates);
        }
        // 在部分环境下，FileSavePath 可能已经指向实际的目录
        push_candidate(ensure_child_dir(legacy_base, DATA_DIR_NAME), &mut seen, &mut candidates);
    }

    let mut doc_variants = Vec::new();
    if let Some(doc_dir) = document_dir() {
        doc_variants.push(doc_dir);
    } else if let Some(home) = home_dir() {
        doc_variants.push(home.join("Documents"));
    }

    for base in doc_variants {
        push_candidate(trim_to_xwechat_root(base.clone()), &mut seen, &mut candidates);
        push_candidate(trim_to_xwechat_root(base.join("Tencent").join("Weixin")), &mut seen, &mut candidates);
        push_candidate(trim_to_xwechat_root(base.join("Tencent").join("WeChat")), &mut seen, &mut candidates);
        push_candidate(trim_to_xwechat_root(base.join(LEGACY_DATA_DIR_NAME)), &mut seen, &mut candidates);
    }

    candidates
}

pub fn first_existing_xwechat_root() -> Option<PathBuf> {
    candidate_xwechat_roots()
        .into_iter()
        .find(|path| path.exists())
}

pub fn xwechat_net_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("Tencent").join("XWechat").join("net"))
}

pub fn locate_wechat_exe() -> Option<PathBuf> {
    let hive = RegKey::predef(HKEY_CURRENT_USER);
    let mut bases: Vec<PathBuf> = Vec::new();

    if let Ok(key) = hive.open_subkey(WEIXIN_REG_SUB_KEY) {
        if let Ok(value) = key.get_value::<String, _>(INSTALL_PATH_VALUE) {
            let v = value.trim();
            if !v.is_empty() {
                bases.push(PathBuf::from(v));
            }
        }
    }
    if let Ok(key) = hive.open_subkey(WECHAT_REG_SUB_KEY) {
        if let Ok(value) = key.get_value::<String, _>(INSTALL_PATH_VALUE) {
            let v = value.trim();
            if !v.is_empty() {
                bases.push(PathBuf::from(v));
            }
        }
    }

    let candidates = ["WeChat.exe", "Weixin.exe", "WeChatApp.exe"];
    for base in bases {
        for exe in &candidates {
            let p = base.join(exe);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}
