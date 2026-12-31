use std::fs;
use std::path::{Path, PathBuf};

use devtools_core::AppSettings;
use serde::{Deserialize, Serialize};

use crate::{app_data_dir, open_directory};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedSettings {
    #[serde(default = "default_mirror_mode")]
    mirror_mode: String,
    #[serde(default)]
    http_proxy: String,
    #[serde(default = "default_true")]
    auto_backup_env: bool,
    #[serde(default = "default_close_behavior")]
    close_behavior: String,
}

fn default_mirror_mode() -> String {
    "cn".into()
}

fn default_true() -> bool {
    true
}

fn default_close_behavior() -> String {
    "tray".into()
}

impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            mirror_mode: default_mirror_mode(),
            http_proxy: String::new(),
            auto_backup_env: true,
            close_behavior: default_close_behavior(),
        }
    }
}

fn settings_file() -> PathBuf {
    app_data_dir().join("settings.json")
}

fn load_persisted() -> PersistedSettings {
    fs::read_to_string(settings_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total = total.saturating_add(dir_size_bytes(&p));
        } else if let Ok(meta) = entry.metadata() {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

fn compute_cache_size_mb() -> u64 {
    let root = app_data_dir();
    let dl_bytes = dir_size_bytes(&root.join("downloads"));
    if dl_bytes == 0 {
        0
    } else {
        ((dl_bytes + 524_288) / 1_048_576).max(1)
    }
}

pub fn get_http_proxy() -> String {
    load_persisted().http_proxy.trim().to_string()
}

pub fn get_settings() -> AppSettings {
    let p = load_persisted();
    AppSettings {
        data_root: app_data_dir().to_string_lossy().into_owned(),
        mirror_mode: if p.mirror_mode == "official" {
            "official".into()
        } else {
            "cn".into()
        },
        http_proxy: p.http_proxy,
        auto_backup_env: p.auto_backup_env,
        close_behavior: p.close_behavior,
        cache_size_mb: compute_cache_size_mb(),
    }
}

pub fn save_settings(input: AppSettings) -> Result<AppSettings, String> {
    let persisted = PersistedSettings {
        mirror_mode: if input.mirror_mode == "official" {
            "official".into()
        } else {
            "cn".into()
        },
        http_proxy: input.http_proxy.trim().to_string(),
        auto_backup_env: input.auto_backup_env,
        close_behavior: if input.close_behavior.trim().is_empty() {
            "tray".into()
        } else {
            input.close_behavior.trim().to_string()
        },
    };
    let path = settings_file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let text = serde_json::to_string_pretty(&persisted)
        .map_err(|e| format!("序列化设置失败: {e}"))?;
    fs::write(&path, text).map_err(|e| format!("保存设置文件失败: {e}"))?;
    Ok(get_settings())
}

pub fn clear_download_cache() -> Result<u64, String> {
    let before = compute_cache_size_mb();
    let dl_dir = app_data_dir().join("downloads");
    if dl_dir.exists() {
        fs::remove_dir_all(&dl_dir).map_err(|e| format!("清理缓存目录失败: {e}"))?;
    }
    Ok(before)
}

pub fn open_data_dir() -> Result<(), String> {
    let root = app_data_dir();
    let _ = fs::create_dir_all(&root);
    open_directory(&root.to_string_lossy())
}
