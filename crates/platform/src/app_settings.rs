use std::fs;
use std::path::{Path, PathBuf};

use devtools_core::AppSettings;
use serde::{Deserialize, Serialize};

use crate::{app_data_dir, open_directory};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedSettings {
    #[serde(default)]
    http_proxy: String,
    #[serde(default = "default_close_behavior")]
    close_behavior: String,
}

fn default_close_behavior() -> String {
    "tray".into()
}

impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            http_proxy: String::new(),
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
        http_proxy: p.http_proxy,
        close_behavior: p.close_behavior,
        cache_size_mb: compute_cache_size_mb(),
    }
}

pub fn save_settings(input: AppSettings) -> Result<AppSettings, String> {
    let persisted = PersistedSettings {
        http_proxy: input.http_proxy.trim().to_string(),
        close_behavior: if input.close_behavior.trim().is_empty() {
            "tray".into()
        } else {
            input.close_behavior.trim().to_string()
        },
    };
    let path = settings_file();
    let text = serde_json::to_string_pretty(&persisted)
        .map_err(|e| format!("序列化设置失败: {e}"))?;
    crate::atomic_write_file(&path, &text)?;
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

// ---- OS Autostart on Boot ----

#[cfg(target_os = "windows")]
const WIN_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const WIN_RUN_NAME: &str = "DevTools";

pub fn get_autostart_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("reg")
            .args(["query", WIN_RUN_KEY, "/v", WIN_RUN_NAME])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(target_os = "macos")]
    {
        dirs::home_dir()
            .map(|h| h.join("Library/LaunchAgents/com.devtools.local.plist").is_file())
            .unwrap_or(false)
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        dirs::config_dir()
            .map(|c| c.join("autostart/devtools.desktop").is_file())
            .unwrap_or(false)
    }
}

pub fn set_autostart_enabled(enabled: bool) -> Result<bool, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("获取当前程序路径失败: {e}"))?
        .to_string_lossy()
        .into_owned();

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = if enabled {
            let quoted = format!("\"{exe}\"");
            std::process::Command::new("reg")
                .args(["add", WIN_RUN_KEY, "/v", WIN_RUN_NAME, "/t", "REG_SZ", "/d", &quoted, "/f"])
                .creation_flags(0x0800_0000)
                .output()
                .map_err(|e| format!("设置开机自启失败: {e}"))?
        } else {
            std::process::Command::new("reg")
                .args(["delete", WIN_RUN_KEY, "/v", WIN_RUN_NAME, "/f"])
                .creation_flags(0x0800_0000)
                .output()
                .map_err(|e| format!("取消开机自启失败: {e}"))?
        };
        if enabled && !out.status.success() {
            return Err(format!(
                "写入开机自启注册表失败: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        return Ok(get_autostart_enabled());
    }

    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir().ok_or_else(|| "无法定位用户主目录".to_string())?;
        let plist_path = home.join("Library/LaunchAgents/com.devtools.local.plist");
        if enabled {
            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.devtools.local</string>
  <key>ProgramArguments</key><array><string>{exe}</string></array>
  <key>RunAtLoad</key><true/>
</dict></plist>"#
            );
            crate::atomic_write_file(&plist_path, &plist)?;
        } else if plist_path.exists() {
            let _ = fs::remove_file(&plist_path);
        }
        return Ok(get_autostart_enabled());
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let cfg = dirs::config_dir().ok_or_else(|| "无法定位配置目录".to_string())?;
        let desktop_path = cfg.join("autostart/devtools.desktop");
        if enabled {
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=DevTools\nExec=\"{exe}\"\nX-GNOME-Autostart-enabled=true\n"
            );
            crate::atomic_write_file(&desktop_path, &content)?;
        } else if desktop_path.exists() {
            let _ = fs::remove_file(&desktop_path);
        }
        return Ok(get_autostart_enabled());
    }
}

// ---- Native System Notifications ----

pub fn send_system_notification(title: &str, body: &str) -> Result<(), String> {
    let t = title.trim();
    let b = body.trim();
    if t.is_empty() && b.is_empty() {
        return Err("通知标题与内容不能同时为空".into());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let esc = |s: &str| s.replace('\'', "''").replace('\n', " ");
        let script = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
             [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null; \
             $x = New-Object Windows.Data.Xml.Dom.XmlDocument; \
             $x.LoadXml('<toast><visual><binding template=\"ToastText02\"><text id=\"1\">{}</text><text id=\"2\">{}</text></binding></visual></toast>'); \
             $n = [Windows.UI.Notifications.ToastNotification]::new($x); \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('DevTools').Show($n);",
            esc(t),
            esc(b)
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(0x0800_0000)
            .spawn();
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let expr = format!("display notification \"{}\" with title \"{}\"", esc(b), esc(t));
        let _ = std::process::Command::new("osascript")
            .args(["-e", &expr])
            .spawn();
        return Ok(());
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("notify-send")
            .args([t, b])
            .spawn();
        return Ok(());
    }
}

// ---- App Self-Update Check (Gitee + GitHub Releases) ----

const OFFICIAL_GITEE_RELEASE_API: &str =
    "https://gitee.com/api/v5/repos/XiaoLangGittee/DevTools/releases/latest";
const OFFICIAL_GITHUB_RELEASE_API: &str =
    "https://api.github.com/repos/DuZunTianXia/DevTools/releases/latest";

fn parse_release_response(
    current_version: &str,
    source_name: &str,
    val: &serde_json::Value,
) -> Option<devtools_core::AppUpdateCheckResult> {
    let tag = val.get("tag_name").and_then(|v| v.as_str())?.trim();
    if tag.is_empty() {
        return None;
    }
    let clean_latest = tag
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();
    let has_update = crate::plugin_market::is_newer_version(&clean_latest, current_version);
    let release_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let release_notes = val
        .get("body")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let assets = val
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    let name = a.get("name")?.as_str()?.to_string();
                    let url = a.get("browser_download_url")?.as_str()?.to_string();
                    let size = a.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                    Some(devtools_core::AppUpdateAsset {
                        name,
                        download_url: url,
                        size_bytes: size,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Some(devtools_core::AppUpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: Some(clean_latest),
        has_update,
        source: Some(source_name.to_string()),
        release_url,
        release_notes,
        assets,
        error: None,
    })
}

pub fn check_app_update(current_version: &str) -> devtools_core::AppUpdateCheckResult {
    let client = match crate::plugin_publisher::build_http_client() {
        Ok(c) => c,
        Err(e) => {
            return devtools_core::AppUpdateCheckResult {
                current_version: current_version.to_string(),
                latest_version: None,
                has_update: false,
                source: None,
                release_url: None,
                release_notes: None,
                assets: Vec::new(),
                error: Some(e),
            };
        }
    };

    let sources = [
        ("Gitee", OFFICIAL_GITEE_RELEASE_API),
        ("GitHub", OFFICIAL_GITHUB_RELEASE_API),
    ];
    let mut errs = Vec::new();
    let mut no_release_yet = false;

    for (name, url) in sources {
        let mut req = client.get(url);
        if name == "GitHub" {
            req = req.header("Accept", "application/vnd.github+json");
        }
        match req.send() {
            Ok(resp) => {
                if resp.status().as_u16() == 404 {
                    no_release_yet = true;
                    continue;
                }
                if !resp.status().is_success() {
                    errs.push(format!("{name} 返回 HTTP {}", resp.status()));
                    continue;
                }
                if let Ok(val) = resp.json::<serde_json::Value>() {
                    if let Some(parsed) = parse_release_response(current_version, name, &val) {
                        return parsed;
                    }
                    no_release_yet = true;
                } else {
                    errs.push(format!("{name} 响应 JSON 解析失败"));
                }
            }
            Err(e) => errs.push(format!("连接 {name} 失败: {e}")),
        }
    }

    devtools_core::AppUpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: if no_release_yet {
            Some(current_version.to_string())
        } else {
            None
        },
        has_update: false,
        source: None,
        release_url: Some("https://gitee.com/XiaoLangGittee/DevTools/releases".into()),
        release_notes: None,
        assets: Vec::new(),
        error: if no_release_yet {
            None
        } else if errs.is_empty() {
            Some("未能获取最新版本信息".into())
        } else {
            Some(errs.join("；"))
        },
    }
}
