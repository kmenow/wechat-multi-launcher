use crate::path_utils;
use chrono::Local;
use once_cell::sync::Lazy;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;

static LOG_FILE: Lazy<Mutex<Option<File>>> = Lazy::new(|| Mutex::new(init_file()));

fn init_file() -> Option<File> {
    let mut dir = path_utils::app_log_root();
    if let Err(err) = fs::create_dir_all(&dir) {
        eprintln!(
            "[logger] failed to create log directory {}: {err}",
            dir.display()
        );
        return None;
    }
    dir.push("app.log");

    match OpenOptions::new().create(true).append(true).open(&dir) {
        Ok(file) => Some(file),
        Err(err) => {
            eprintln!("[logger] failed to open log file {}: {err}", dir.display());
            None
        }
    }
}

fn log_internal(level: &str, message: &str) {
    let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
    let line = format!("[{}][{}] {}", timestamp, level, message);

    println!("{}", line);

    if let Ok(mut guard) = LOG_FILE.lock() {
        if let Some(file) = guard.as_mut() {
            let _ = writeln!(file, "{}", line);
            let _ = file.flush();
        }
    }
}

pub fn info(message: impl AsRef<str>) {
    log_internal("INFO", message.as_ref());
}

pub fn warn(message: impl AsRef<str>) {
    log_internal("WARN", message.as_ref());
}

pub fn error(message: impl AsRef<str>) {
    log_internal("ERROR", message.as_ref());
}
