use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod service_mgr;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub(crate) struct RuntimeProbe {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) category: &'static str,
    pub(crate) binaries: &'static [&'static str],
    pub(crate) version_args: &'static [&'static str],
}

pub(crate) struct ServiceProbe {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) category: &'static str,
    pub(crate) default_port: u16,
    pub(crate) service_names: &'static [&'static str],
}

#[derive(Clone)]
pub(crate) struct DiscoveredVersion {
    pub(crate) version: String,
    pub(crate) meta_version: String,
    pub(crate) bin_path: PathBuf,
    pub(crate) home_dir: PathBuf,
    pub(crate) bin_dir: PathBuf,
    pub(crate) source_tag: String,
    pub(crate) managed: bool,
    pub(crate) active_in_path: bool,
}

pub(crate) const RUNTIME_PROBES: &[RuntimeProbe] = &[
    // 语言&运行时
    RuntimeProbe { id: "java", name: "Java", category: "语言&运行时", binaries: &["java"], version_args: &["-version"] },
    RuntimeProbe { id: "nodejs", name: "Node.js", category: "语言&运行时", binaries: &["node"], version_args: &["-v"] },
    RuntimeProbe { id: "python", name: "Python", category: "语言&运行时", binaries: &["python", "python3"], version_args: &["--version"] },
    RuntimeProbe { id: "dotnet", name: ".NET", category: "语言&运行时", binaries: &["dotnet"], version_args: &["--version"] },
    RuntimeProbe { id: "go", name: "Go", category: "语言&运行时", binaries: &["go"], version_args: &["version"] },
    RuntimeProbe { id: "rust", name: "Rust", category: "语言&运行时", binaries: &["rustc"], version_args: &["--version"] },
    RuntimeProbe { id: "flutter", name: "Flutter", category: "语言&运行时", binaries: &["flutter"], version_args: &["--version"] },
    RuntimeProbe { id: "git", name: "Git", category: "语言&运行时", binaries: &["git"], version_args: &["--version"] },
    RuntimeProbe { id: "docker", name: "Docker", category: "语言&运行时", binaries: &["docker"], version_args: &["--version"] },
    RuntimeProbe { id: "php", name: "PHP", category: "语言&运行时", binaries: &["php"], version_args: &["-v"] },
    RuntimeProbe { id: "spark", name: "Spark", category: "语言&运行时", binaries: &["spark-submit", "spark-shell"], version_args: &["--version"] },
    RuntimeProbe { id: "hadoop", name: "Hadoop", category: "语言&运行时", binaries: &["hadoop"], version_args: &["version"] },
    // 数据库服务器
    RuntimeProbe { id: "mysql", name: "MySQL", category: "数据库服务器", binaries: &["mysqld", "mysql"], version_args: &["--version"] },
    RuntimeProbe { id: "pgsql", name: "PostgreSQL", category: "数据库服务器", binaries: &["postgres", "psql"], version_args: &["--version"] },
    RuntimeProbe { id: "mongodb", name: "MongoDB", category: "数据库服务器", binaries: &["mongod", "mongosh", "mongo"], version_args: &["--version"] },
    RuntimeProbe { id: "hbase", name: "HBase", category: "数据库服务器", binaries: &["hbase"], version_args: &["version"] },
    // 缓存&消息队列
    RuntimeProbe { id: "redis", name: "Redis", category: "缓存&消息队列", binaries: &["redis-server", "redis-cli"], version_args: &["--version"] },
    RuntimeProbe { id: "rabbitmq", name: "RabbitMQ", category: "缓存&消息队列", binaries: &["rabbitmq-server", "rabbitmqctl"], version_args: &["version"] },
    // 对象存储
    RuntimeProbe { id: "minio", name: "MinIO", category: "对象存储", binaries: &["minio"], version_args: &["--version"] },
];

pub(crate) const SERVICE_PROBES: &[ServiceProbe] = &[
    ServiceProbe {
        id: "mysql",
        name: "MySQL",
        category: "数据库服务器",
        default_port: 3306,
        service_names: &["MySQL80", "MySQL", "mysql"],
    },
    ServiceProbe {
        id: "pgsql",
        name: "PostgreSQL",
        category: "数据库服务器",
        default_port: 5432,
        service_names: &["postgresql-x64-17", "postgresql-x64-16", "postgresql-x64-15", "postgresql"],
    },
    ServiceProbe {
        id: "mongodb",
        name: "MongoDB",
        category: "数据库服务器",
        default_port: 27017,
        service_names: &["MongoDB", "mongod"],
    },
    ServiceProbe {
        id: "hbase",
        name: "HBase",
        category: "数据库服务器",
        default_port: 16010,
        service_names: &["hbase", "hbase-master"],
    },
    ServiceProbe {
        id: "redis",
        name: "Redis",
        category: "缓存&消息队列",
        default_port: 6379,
        service_names: &["Redis", "redis", "redis-server"],
    },
    ServiceProbe {
        id: "rabbitmq",
        name: "RabbitMQ",
        category: "缓存&消息队列",
        default_port: 5672,
        service_names: &["RabbitMQ", "rabbitmq-server"],
    },
    ServiceProbe {
        id: "spark",
        name: "Spark",
        category: "语言&运行时",
        default_port: 8080,
        service_names: &["spark-master", "spark"],
    },
    ServiceProbe {
        id: "hadoop",
        name: "Hadoop",
        category: "语言&运行时",
        default_port: 9870,
        service_names: &["hadoop-hdfs-namenode", "hadoop"],
    },
    ServiceProbe {
        id: "minio",
        name: "MinIO",
        category: "对象存储",
        default_port: 9000,
        service_names: &["MinIO", "minio"],
    },
];

const DEV_ENV_KEYS: &[&str] = &[
    "JAVA_HOME",
    "NODE_HOME",
    "NVM_HOME",
    "PYTHONPATH",
    "VIRTUAL_ENV",
    "DOTNET_ROOT",
    "GOROOT",
    "GOPATH",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "FLUTTER_HOME",
    "DOCKER_HOST",
    "MYSQL_HOME",
    "PGDATA",
    "HADOOP_HOME",
    "SPARK_HOME",
    "HBASE_HOME",
    "MINIO_ROOT_USER",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
];

#[derive(Clone)]
struct DownloadJob {
    job_id: String,
    env_id: String,
    version: String,
    file_name: String,
    phase: String, // "connecting" | "downloading" | "extracting" | "done" | "error" | "cancelled"
    downloaded_bytes: u64,
    total_bytes: u64,
    speed_bps: u64,
    percent: i32, // 0..=100, or -1 if indeterminate
    extracted: bool,
    dir: String,
    bin_dir: String,
    error: String,
    cancel_flag: Arc<AtomicBool>,
}

fn download_jobs() -> &'static Mutex<HashMap<String, DownloadJob>> {
    static JOBS: OnceLock<Mutex<HashMap<String, DownloadJob>>> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

// In-process mtime cache for binary version probes (FlyEnv BinVersionCache style)
fn bin_version_cache() -> &'static Mutex<HashMap<String, (u64, String)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (u64, String)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let id = extract_json_str(trimmed, "id").unwrap_or_else(|| "1".to_string());
        let action = extract_json_str(trimmed, "action")
            .or_else(|| extract_json_str(trimmed, "method"))
            .unwrap_or_default();

        let response = match action.as_str() {
            "scan_runtimes" => handle_scan_runtimes(&id),
            "list_services" => handle_list_services(&id),
            "control_service" => service_mgr::handle_control_service_smart(&id, trimmed),
            "get_service_detail" => service_mgr::handle_get_service_detail(&id, trimmed),
            "save_service_config" => service_mgr::handle_save_service_config(&id, trimmed),
            "save_service_raw_config" => service_mgr::handle_save_service_raw_config(&id, trimmed),
            "set_service_password" => service_mgr::handle_set_service_password(&id, trimmed),
            "init_service_data" => service_mgr::handle_init_service_data(&id, trimmed),
            "get_service_logs" => service_mgr::handle_get_service_logs(&id, trimmed),
            "clear_service_logs" => service_mgr::handle_clear_service_logs(&id, trimmed),
            "check_path_entries" => handle_check_path_entries(&id),
            "get_env_vars" => handle_get_env_vars(&id),
            "fetch_url" => handle_fetch_url(&id, trimmed),
            "list_managed_versions" => handle_list_managed_versions(&id, trimmed),
            "download_version" => handle_download_version(&id, trimmed),
            "start_download" => handle_start_download(&id, trimmed),
            "get_download_progress" => handle_get_download_progress(&id, trimmed),
            "cancel_download" => handle_cancel_download(&id, trimmed),
            "activate_version" => handle_activate_version(&id, trimmed),
            "remove_version" => handle_remove_version(&id, trimmed),
            "open_version_dir" => handle_open_version_dir(&id, trimmed),
            "get_scan_dirs" => handle_get_scan_dirs(&id),
            "save_scan_dirs" => handle_save_scan_dirs(&id, trimmed),
            "pick_directory" => handle_pick_directory(&id, trimmed),
            _ => format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32601,\"message\":\"未知动作: {}\"}}}}",
                escape_json(&id),
                escape_json(&action)
            ),
        };

        let _ = writeln!(out, "{}", response);
        let _ = out.flush();
    }
}

pub(crate) fn app_devtools_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        if let Ok(local) = env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("DevTools");
        }
    } else if cfg!(target_os = "macos") {
        if let Ok(home) = env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("DevTools");
        }
    } else if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("DevTools");
    }
    env::temp_dir().join("DevTools")
}

/// Dedicated junction/symlink root (`<AppData>/DevTools/env/<envId>`) — FlyEnv-style instant switching.
fn managed_env_links_root() -> PathBuf {
    app_devtools_dir().join("env")
}

/// Default managed versions root (`<AppData>/DevTools/versions/`).
fn default_managed_versions_root() -> PathBuf {
    app_devtools_dir().join("versions")
}

fn download_dir_config_file() -> PathBuf {
    app_devtools_dir().join("env_download_dir.txt")
}

fn load_custom_download_dir() -> Option<PathBuf> {
    let raw = fs::read_to_string(download_dir_config_file()).ok()?;
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let p = PathBuf::from(trimmed);
    if p.is_absolute() {
        Some(p)
    } else {
        None
    }
}

/// Active managed versions root: user-configured download path if set, otherwise `<AppData>/DevTools/versions/`.
fn managed_versions_root() -> PathBuf {
    load_custom_download_dir().unwrap_or_else(default_managed_versions_root)
}

/// Secondary legacy managed root (`<AppData>/DevTools/env_runtimes/`) also scanned for backwards compatibility.
fn legacy_runtimes_root() -> PathBuf {
    app_devtools_dir().join("env_runtimes")
}

/// All managed roots (active custom path + default versions path + legacy path), deduplicated.
fn all_managed_versions_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    for p in [
        managed_versions_root(),
        default_managed_versions_root(),
        legacy_runtimes_root(),
    ] {
        let key = normalize_path_key(&p.to_string_lossy());
        if !key.is_empty() && seen.insert(key) {
            roots.push(p);
        }
    }
    roots
}

fn scan_dirs_config_file() -> PathBuf {
    app_devtools_dir().join("env_scan_dirs.txt")
}

pub(crate) fn load_custom_scan_dirs() -> Vec<PathBuf> {
    let Ok(raw) = fs::read_to_string(scan_dirs_config_file()) else {
        return Vec::new();
    };
    raw.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect()
}

fn handle_get_scan_dirs(id: &str) -> String {
    let dirs: Vec<String> = load_custom_scan_dirs()
        .into_iter()
        .map(|p| format!("\"{}\"", escape_json(&p.to_string_lossy())))
        .collect();
    let default_root = default_managed_versions_root();
    let custom_dir = load_custom_download_dir();
    let active_root = custom_dir.clone().unwrap_or_else(|| default_root.clone());
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"dirs\":[{}],\"versionsRoot\":\"{}\",\"downloadDir\":\"{}\",\"defaultDownloadDir\":\"{}\",\"isCustomDownloadDir\":{}}}}}",
        escape_json(id),
        dirs.join(","),
        escape_json(&active_root.to_string_lossy()),
        escape_json(&active_root.to_string_lossy()),
        escape_json(&default_root.to_string_lossy()),
        custom_dir.is_some()
    )
}

fn handle_save_scan_dirs(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let dirs_text = extract_json_str(&inner_input, "dirsText")
        .or_else(|| extract_json_str(raw_json, "dirsText"))
        .unwrap_or_default();
    let download_dir_opt = extract_json_str(&inner_input, "downloadDir")
        .or_else(|| extract_json_str(raw_json, "downloadDir"));

    if let Some(dl_raw) = download_dir_opt {
        let trimmed = dl_raw.trim().trim_matches('"');
        let cfg = download_dir_config_file();
        if let Some(parent) = cfg.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let default_root = default_managed_versions_root();
        let is_same_as_default = !trimmed.is_empty()
            && normalize_path_key(trimmed) == normalize_path_key(&default_root.to_string_lossy());
        if trimmed.is_empty() || is_same_as_default {
            let _ = fs::remove_file(&cfg);
        } else {
            let p = PathBuf::from(trimmed);
            if !p.is_absolute() {
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"下载路径必须是有效的绝对路径（例如 D:\\\\DevEnv\\\\versions）\"}}}}",
                    escape_json(id)
                );
            }
            if let Err(e) = fs::create_dir_all(&p) {
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"无法创建或访问下载目录 ({}): {}\"}}}}",
                    escape_json(id),
                    escape_json(&p.to_string_lossy()),
                    escape_json(&e.to_string())
                );
            }
            if let Err(e) = fs::write(&cfg, p.to_string_lossy().as_bytes()) {
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"保存下载路径配置失败: {}\"}}}}",
                    escape_json(id),
                    escape_json(&e.to_string())
                );
            }
        }
    }

    let mut clean: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for line in dirs_text.lines() {
        let t = line.trim();
        if !t.is_empty() && seen.insert(t.to_lowercase()) {
            clean.push(t.to_string());
        }
    }
    let path = scan_dirs_config_file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&path, clean.join("\n"));

    let json_dirs: Vec<String> = clean
        .iter()
        .map(|d| format!("\"{}\"", escape_json(d)))
        .collect();
    let active_root = managed_versions_root();
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"dirs\":[{}],\"downloadDir\":\"{}\"}}}}",
        escape_json(id),
        json_dirs.join(","),
        escape_json(&active_root.to_string_lossy())
    )
}

fn handle_pick_directory(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let initial_dir = extract_json_str(&inner_input, "initialDir")
        .or_else(|| extract_json_str(raw_json, "initialDir"))
        .unwrap_or_default();

    #[cfg(target_os = "windows")]
    {
        let init_escaped = initial_dir.replace('\'', "''");
        let ps = format!(
            concat!(
                "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8;",
                "Add-Type -AssemblyName System.Windows.Forms;",
                "$f = New-Object System.Windows.Forms.Form;",
                "$f.TopMost = $true; $f.StartPosition = 'CenterScreen'; $f.Opacity = 0; $f.ShowInTaskbar = $false;",
                "$d = New-Object System.Windows.Forms.FolderBrowserDialog;",
                "$d.Description = '选择软件环境下载保存目录';",
                "$d.ShowNewFolderButton = $true;",
                "if ('{0}' -ne '' -and (Test-Path '{0}')) {{ $d.SelectedPath = '{0}' }};",
                "$res = $d.ShowDialog($f);",
                "$f.Dispose();",
                "if ($res -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.SelectedPath }}"
            ),
            init_escaped
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-STA", "-Command", &ps]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        match cmd.output() {
            Ok(out) => {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let cancelled = picked.is_empty();
                format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"path\":\"{}\",\"cancelled\":{}}}}}",
                    escape_json(id),
                    escape_json(&picked),
                    cancelled
                )
            }
            Err(e) => format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"打开目录选择器失败: {}\"}}}}",
                escape_json(id),
                escape_json(&e.to_string())
            ),
        }
    }

    #[cfg(target_os = "macos")]
    {
        let _ = initial_dir;
        match Command::new("osascript")
            .args(["-e", "POSIX path of (choose folder with prompt \"选择软件环境下载保存目录\")"])
            .output()
        {
            Ok(out) if out.status.success() => {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"path\":\"{}\",\"cancelled\":false}}}}",
                    escape_json(id),
                    escape_json(&picked)
                )
            }
            _ => format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"path\":\"\",\"cancelled\":true}}}}",
                escape_json(id)
            ),
        }
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = initial_dir;
        match Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=选择软件环境下载保存目录"])
            .output()
        {
            Ok(out) if out.status.success() => {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"path\":\"{}\",\"cancelled\":false}}}}",
                    escape_json(id),
                    escape_json(&picked)
                )
            }
            _ => format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"path\":\"\",\"cancelled\":true}}}}",
                escape_json(id)
            ),
        }
    }
}

/// Read fresh merged User + Machine PATH from Windows Registry (like FlyEnv EnvSync),
/// falling back to / merging with process PATH so newly installed or PATH-updated runtimes are always found.
pub(crate) fn get_live_path_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut push_raw = |raw: &str| {
        let sep = if cfg!(target_os = "windows") { ';' } else { ':' };
        for part in raw.split(sep) {
            let trimmed = part.trim().trim_matches('"');
            if trimmed.is_empty() {
                continue;
            }
            let expanded = expand_env_vars(trimmed);
            let norm = normalize_path_key(&expanded);
            if !norm.is_empty() && seen.insert(norm) {
                dirs.push(PathBuf::from(expanded));
            }
        }
    };

    #[cfg(target_os = "windows")]
    {
        if let Some(user_path) = read_win_reg_value(r"HKCU\Environment", "Path") {
            push_raw(&user_path);
        }
        if let Some(machine_path) = read_win_reg_value(
            r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            "Path",
        ) {
            push_raw(&machine_path);
        }
    }

    if let Ok(proc_path) = env::var("PATH") {
        push_raw(&proc_path);
    }

    dirs
}

#[cfg(target_os = "windows")]
fn read_win_reg_value(key: &str, value_name: &str) -> Option<String> {
    let mut cmd = Command::new("reg");
    cmd.args(["query", key, "/v", value_name]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.to_ascii_lowercase().starts_with(&value_name.to_ascii_lowercase()) {
            // Format: "Path    REG_EXPAND_SZ    C:\foo;C:\bar"
            if let Some(idx) = trimmed.find("REG_EXPAND_SZ") {
                return Some(trimmed[idx + "REG_EXPAND_SZ".len()..].trim().to_string());
            }
            if let Some(idx) = trimmed.find("REG_SZ") {
                return Some(trimmed[idx + "REG_SZ".len()..].trim().to_string());
            }
        }
    }
    None
}

fn expand_env_vars(input: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        let mut out = input.to_string();
        for key in ["USERPROFILE", "LOCALAPPDATA", "APPDATA", "ProgramFiles", "ProgramFiles(x86)", "SystemRoot", "WINDIR"] {
            if let Ok(val) = env::var(key) {
                let pat = format!("%{}%", key);
                if out.to_ascii_lowercase().contains(&pat.to_ascii_lowercase()) {
                    // Case-insensitive replace
                    let lower_out = out.to_ascii_lowercase();
                    let lower_pat = pat.to_ascii_lowercase();
                    if let Some(pos) = lower_out.find(&lower_pat) {
                        out.replace_range(pos..pos + pat.len(), &val);
                    }
                }
            }
        }
        out
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(rest) = input.strip_prefix("~/") {
            if let Ok(home) = env::var("HOME") {
                return format!("{}/{}", home, rest);
            }
        }
        input.to_string()
    }
}

fn normalize_path_key(p: &str) -> String {
    let s = p.trim();
    if cfg!(target_os = "windows") {
        s.trim_end_matches('\\').to_ascii_lowercase()
    } else {
        s.trim_end_matches('/').to_string()
    }
}

fn canonical_key(p: &Path) -> String {
    let canon = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    normalize_path_key(&canon.to_string_lossy())
}

pub(crate) fn build_live_path_env_string(path_dirs: &[PathBuf]) -> String {
    let sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    path_dirs
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(sep)
}

/// Auto-detect sibling version-manager app directories referenced on PATH (generic `.../env/<tool>` -> `.../app`).
pub(crate) fn detect_sibling_app_dirs(path_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for dir in path_dirs {
        let components: Vec<String> = dir
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
            .collect();
        if let Some(env_idx) = components.iter().position(|c| c == "env") {
            let mut root = PathBuf::new();
            for comp in dir.components().take(env_idx) {
                root.push(comp.as_os_str());
            }
            for sub in ["app", "server"] {
                let cand = root.join(sub);
                if cand.is_dir() && seen.insert(canonical_key(&cand)) {
                    found.push(cand);
                }
            }
        }
    }
    found
}

/// Return well-known OS & version-manager directories for a given environment id (FlyEnv style).
fn well_known_dirs_for(env_id: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut add = |p: PathBuf| {
        if p.is_dir() {
            out.push(p);
        }
    };

    #[cfg(target_os = "windows")]
    {
        let pf = PathBuf::from(env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into()));
        let local = PathBuf::from(env::var("LOCALAPPDATA").unwrap_or_default());
        let roaming = PathBuf::from(env::var("APPDATA").unwrap_or_default());
        let home = PathBuf::from(env::var("USERPROFILE").unwrap_or_default());

        match env_id {
            "java" => {
                add(pf.join("Java"));
                add(pf.join("Eclipse Adoptium"));
                add(pf.join("AdoptOpenJDK"));
                add(pf.join("Zulu"));
                add(pf.join("Microsoft"));
                add(home.join(".jdks"));
            }
            "nodejs" => {
                add(pf.join("nodejs"));
                add(roaming.join("nvm"));
                add(local.join("fnm_multishells"));
                add(home.join(".volta").join("bin"));
            }
            "python" => {
                add(local.join("Programs").join("Python"));
                add(pf.join("Python313"));
                add(pf.join("Python312"));
                add(pf.join("Python311"));
                add(home.join(".pyenv").join("pyenv-win").join("versions"));
            }
            "dotnet" => {
                add(pf.join("dotnet"));
            }
            "go" => {
                add(pf.join("Go"));
                add(PathBuf::from(r"C:\Go"));
            }
            "rust" => {
                add(home.join(".cargo").join("bin"));
                add(home.join(".rustup").join("toolchains"));
            }
            "flutter" => {
                add(PathBuf::from(r"C:\flutter"));
                add(PathBuf::from(r"C:\src\flutter"));
                add(home.join("fvm").join("versions"));
            }
            "git" => {
                add(pf.join("Git"));
            }
            "docker" => {
                add(pf.join("Docker").join("Docker").join("resources").join("bin"));
            }
            "php" => {
                add(PathBuf::from(r"C:\php"));
                add(pf.join("PHP"));
            }
            "mysql" => {
                add(pf.join("MySQL"));
            }
            "pgsql" => {
                add(pf.join("PostgreSQL"));
            }
            "mongodb" => {
                add(pf.join("MongoDB").join("Server"));
            }
            "redis" => {
                add(pf.join("Redis"));
            }
            "rabbitmq" => {
                add(pf.join("RabbitMQ Server"));
            }
            "minio" => {
                add(PathBuf::from(r"C:\minio"));
            }
            _ => {}
        }
        // Scoop apps if user uses Scoop
        let scoop = home.join("scoop").join("apps");
        if scoop.is_dir() {
            add(scoop.join(env_id));
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let home = PathBuf::from(env::var("HOME").unwrap_or_default());
        for brew_root in ["/opt/homebrew/opt", "/opt/homebrew/Cellar", "/usr/local/opt", "/usr/local/Cellar"] {
            let p = PathBuf::from(brew_root);
            if p.is_dir() {
                add(p.join(env_id));
            }
        }
        match env_id {
            "java" => {
                add(PathBuf::from("/Library/Java/JavaVirtualMachines"));
                add(PathBuf::from("/usr/lib/jvm"));
                add(home.join(".sdkman").join("candidates").join("java"));
            }
            "nodejs" => {
                add(home.join(".nvm").join("versions").join("node"));
                add(home.join(".fnm").join("node-versions"));
            }
            "python" => {
                add(home.join(".pyenv").join("versions"));
            }
            "rust" => {
                add(home.join(".cargo").join("bin"));
            }
            "go" => {
                add(PathBuf::from("/usr/local/go"));
            }
            _ => {}
        }
    }

    out
}

fn find_bin_in_dir(dir: &Path, bin_names: &[&str]) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(target_os = "windows") {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    let subdirs: &[&str] = if cfg!(target_os = "macos") {
        &["", "bin", "cmd", "sbin", "Contents/Home/bin"]
    } else {
        &["", "bin", "cmd", "sbin"]
    };

    for sub in subdirs {
        let base = if sub.is_empty() {
            dir.to_path_buf()
        } else {
            dir.join(sub)
        };
        if !base.is_dir() {
            continue;
        }
        for bin in bin_names {
            for ext in exts {
                let cand = base.join(format!("{}{}", bin, ext));
                if cand.is_file() && !is_windows_store_stub(&cand) {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn scan_dir_recursive(
    dir: &Path,
    bin_names: &[&str],
    depth: usize,
    max_depth: usize,
    visited_dirs: &mut HashSet<String>,
    out_bins: &mut Vec<PathBuf>,
) {
    if !dir.is_dir() {
        return;
    }
    let key = canonical_key(dir);
    if !visited_dirs.insert(key) {
        return;
    }
    if let Some(found) = find_bin_in_dir(dir, bin_names) {
        out_bins.push(found);
        // If we are at depth >= 1 (inside a version dir), don't recurse further inside it
        if depth >= 1 {
            return;
        }
    }
    if depth >= max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "node_modules" || name == "target" || name == "lib" || name == "docs" || name == "include" || name == "share" {
            continue;
        }
        scan_dir_recursive(&p, bin_names, depth + 1, max_depth, visited_dirs, out_bins);
    }
}

fn infer_home_and_bin_dir(bin_path: &Path) -> (PathBuf, PathBuf) {
    let bin_dir = bin_path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let dir_name = bin_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let home_dir = if dir_name == "bin" || dir_name == "cmd" || dir_name == "sbin" {
        bin_dir.parent().unwrap_or(&bin_dir).to_path_buf()
    } else {
        bin_dir.clone()
    };
    (home_dir, bin_dir)
}

fn is_under_dir(path: &Path, root: &Path) -> bool {
    let p_key = canonical_key(path);
    let r_key = canonical_key(root);
    !r_key.is_empty() && p_key.starts_with(&r_key)
}

fn classify_source_tag(bin_path: &Path, managed_roots: &[PathBuf]) -> (String, String, bool) {
    for r in managed_roots {
        if is_under_dir(bin_path, r) {
            let (home_dir, _) = infer_home_and_bin_dir(bin_path);
            for cand in [home_dir.join(".devtools-meta.json"), home_dir.parent().unwrap_or(&home_dir).join(".devtools-meta.json")] {
                if let Ok(raw) = fs::read_to_string(cand) {
                    let src = extract_json_str(&raw, "source").unwrap_or_else(|| "本地托管".to_string());
                    let mver = extract_json_str(&raw, "version").unwrap_or_default();
                    return (src, mver, true);
                }
            }
            return ("本地托管".to_string(), String::new(), true);
        }
    }
    let lower = bin_path.to_string_lossy().to_ascii_lowercase();
    if lower.contains("\\nvm\\") || lower.contains("/.nvm/") {
        return ("NVM".to_string(), String::new(), false);
    }
    if lower.contains("\\scoop\\") {
        return ("Scoop".to_string(), String::new(), false);
    }
    if lower.contains("homebrew") || lower.contains("/cellar/") {
        return ("Homebrew".to_string(), String::new(), false);
    }
    if lower.contains(".cargo") || lower.contains(".rustup") {
        return ("Rustup".to_string(), String::new(), false);
    }
    ("本机安装".to_string(), String::new(), false)
}

/// Fast version probe for slow JVM/Flutter wrapper scripts before falling back to spawning CLI.
fn fast_probe_version_from_files(env_id: &str, home_dir: &Path) -> Option<String> {
    match env_id {
        "flutter" => {
            // `<flutter_root>/version` contains exact version like "3.22.3"
            if let Ok(txt) = fs::read_to_string(home_dir.join("version")) {
                let v = txt.trim().to_string();
                if !v.is_empty() && v.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                    return Some(v);
                }
            }
            None
        }
        "hbase" => {
            // Fast scan `lib/hbase-server-X.Y.Z.jar` (skip -tests.jar)
            if let Ok(entries) = fs::read_dir(home_dir.join("lib")) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.ends_with(".jar") && !name.contains("-tests") {
                        if let Some(rest) = name.strip_prefix("hbase-server-") {
                            let stem = rest.strip_suffix(".jar").unwrap_or(rest);
                            if let Some(ver) = find_semver_token(stem) {
                                return Some(ver);
                            }
                        }
                    }
                }
            }
            None
        }
        "spark" => {
            if let Ok(txt) = fs::read_to_string(home_dir.join("RELEASE")) {
                if let Some(ver) = find_semver_token(&txt) {
                    return Some(ver);
                }
            }
            if let Ok(entries) = fs::read_dir(home_dir.join("jars")) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with("spark-core_") {
                        if let Some(idx) = name.find('-') {
                            if let Some(ver) = find_semver_token(&name[idx + 1..]) {
                                return Some(ver);
                            }
                        }
                    }
                }
            }
            None
        }
        "hadoop" => {
            if let Ok(entries) = fs::read_dir(home_dir.join("share").join("hadoop").join("common")) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.ends_with(".jar") && !name.contains("-tests") && !name.contains("-sources") {
                        if let Some(rest) = name.strip_prefix("hadoop-common-") {
                            let stem = rest.strip_suffix(".jar").unwrap_or(rest);
                            if let Some(ver) = find_semver_token(stem) {
                                return Some(ver);
                            }
                        }
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn probe_bin_version_cached(
    bin: &Path,
    args: &[&str],
    probe_id: &str,
    live_path_env: &str,
) -> String {
    let (home_dir, _) = infer_home_and_bin_dir(bin);
    if let Some(fast) = fast_probe_version_from_files(probe_id, &home_dir) {
        return fast;
    }

    let mtime_secs = fs::metadata(bin)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache_key = format!("{}::{}", probe_id, canonical_key(bin));

    if let Ok(cache) = bin_version_cache().lock() {
        if let Some((cached_mtime, cached_ver)) = cache.get(&cache_key) {
            if *cached_mtime == mtime_secs && !cached_ver.is_empty() {
                return cached_ver.clone();
            }
        }
    }

    let ver = run_version_cmd(bin, args, probe_id, live_path_env);
    if !ver.is_empty() {
        if let Ok(mut cache) = bin_version_cache().lock() {
            cache.insert(cache_key, (mtime_secs, ver.clone()));
        }
    }
    ver
}

/// Multi-source local version discovery:
/// 1) Live Registry + Process PATH (marks the first valid PATH match as active)
/// 2) Managed DevTools/versions/<id> and DevTools/env_runtimes/<id>
/// 3) Well-known OS / version manager / sibling app directories
/// 4) User-configured custom scan directories
pub(crate) fn discover_versions_for_probe(
    probe: &RuntimeProbe,
    path_dirs: &[PathBuf],
    live_path_env: &str,
    custom_dirs: &[PathBuf],
    sibling_dirs: &[PathBuf],
) -> Vec<DiscoveredVersion> {
    let managed_roots = all_managed_versions_roots();
    let mut candidate_bins: Vec<(PathBuf, bool)> = Vec::new(); // (bin_path, from_path)

    // 1. Live PATH directories in exact priority order
    for dir in path_dirs {
        if let Some(found) = find_bin_in_dir(dir, probe.binaries) {
            candidate_bins.push((found, true));
        }
    }

    // 2. Managed directories: versions/<id> and env_runtimes/<id>
    let mut visited_dirs: HashSet<String> = HashSet::new();
    let mut extra_bins: Vec<PathBuf> = Vec::new();
    for root in &managed_roots {
        let env_dir = root.join(probe.id);
        scan_dir_recursive(&env_dir, probe.binaries, 0, 2, &mut visited_dirs, &mut extra_bins);
        // Also check alias folders (e.g. "node" for "nodejs", "postgresql" for "pgsql")
        if probe.id == "nodejs" {
            scan_dir_recursive(&root.join("node"), probe.binaries, 0, 2, &mut visited_dirs, &mut extra_bins);
        } else if probe.id == "pgsql" {
            scan_dir_recursive(&root.join("postgresql"), probe.binaries, 0, 2, &mut visited_dirs, &mut extra_bins);
        }
    }

    // 3. Well-known OS / version manager dirs
    for wk in well_known_dirs_for(probe.id) {
        scan_dir_recursive(&wk, probe.binaries, 0, 2, &mut visited_dirs, &mut extra_bins);
    }

    // 4. Sibling app/server dirs inferred from PATH
    for sdir in sibling_dirs {
        let target_names: &[&str] = match probe.id {
            "nodejs" => &["nodejs", "node"],
            "pgsql" => &["postgresql", "pgsql"],
            "go" => &["golang", "go"],
            other => &[other],
        };
        for tn in target_names {
            let sub = sdir.join(tn);
            if sub.is_dir() {
                scan_dir_recursive(&sub, probe.binaries, 0, 2, &mut visited_dirs, &mut extra_bins);
            }
        }
    }

    // 5. Custom user scan dirs
    for cdir in custom_dirs {
        scan_dir_recursive(cdir, probe.binaries, 0, 2, &mut visited_dirs, &mut extra_bins);
    }

    for b in extra_bins {
        candidate_bins.push((b, false));
    }

    // Deduplicate by canonical binary path AND canonical (home_dir + version) so cmd/git.exe + bin/git.exe don't double-count
    let mut seen_bins: HashSet<String> = HashSet::new();
    let mut seen_home_ver: HashSet<String> = HashSet::new();
    let mut discovered: Vec<DiscoveredVersion> = Vec::new();
    let mut first_active_assigned = false;

    for (bin, from_path) in candidate_bins {
        let key = canonical_key(&bin);
        if !seen_bins.insert(key) {
            continue;
        }
        let ver = probe_bin_version_cached(&bin, probe.version_args, probe.id, live_path_env);
        if ver.is_empty() {
            continue;
        }
        let (home_dir, bin_dir) = infer_home_and_bin_dir(&bin);
        let home_ver_key = format!("{}::{}", canonical_key(&home_dir), ver);
        if !seen_home_ver.insert(home_ver_key) {
            continue;
        }
        let (source_tag, meta_version, managed) = classify_source_tag(&bin, &managed_roots);
        let active_in_path = if from_path && !first_active_assigned {
            first_active_assigned = true;
            true
        } else {
            false
        };
        discovered.push(DiscoveredVersion {
            version: ver,
            meta_version,
            bin_path: bin,
            home_dir,
            bin_dir,
            source_tag,
            managed,
            active_in_path,
        });
    }

    // If none was directly in PATH, check active marker in managed dir
    if !first_active_assigned {
        let active_marker = read_active_version_marker(probe.id);
        if !active_marker.is_empty() {
            for item in &mut discovered {
                if item.version == active_marker {
                    item.active_in_path = true;
                    break;
                }
            }
        }
    }

    discovered
}

pub(crate) fn sanitize_segment(raw: &str) -> Option<String> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_' || *c == '+')
        .collect();
    if clean.is_empty() || clean == "." || clean == ".." {
        return None;
    }
    let p = Path::new(&clean);
    if p.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        return None;
    }
    Some(clean)
}

fn env_home_var(env_id: &str) -> Option<&'static str> {
    match env_id {
        "java" => Some("JAVA_HOME"),
        "nodejs" => Some("NODE_HOME"),
        "dotnet" => Some("DOTNET_ROOT"),
        "go" => Some("GOROOT"),
        "flutter" => Some("FLUTTER_HOME"),
        "spark" => Some("SPARK_HOME"),
        "hadoop" => Some("HADOOP_HOME"),
        "hbase" => Some("HBASE_HOME"),
        "mysql" => Some("MYSQL_HOME"),
        _ => None,
    }
}

fn read_active_version_marker(env_id: &str) -> String {
    for root in all_managed_versions_roots() {
        let p = root.join(env_id).join(".active_version");
        if let Ok(s) = fs::read_to_string(p) {
            let t = s.trim().to_string();
            if !t.is_empty() {
                return t;
            }
        }
    }
    String::new()
}

fn write_active_version_marker(env_id: &str, version: &str) {
    let dir = managed_versions_root().join(env_id);
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join(".active_version"), version);
}

fn handle_fetch_url(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let url = extract_json_str(&inner_input, "url")
        .or_else(|| extract_json_str(raw_json, "url"))
        .unwrap_or_default();

    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的远程地址: {}\"}}}}",
            escape_json(id),
            escape_json(&url)
        );
    }

    let mut cmd = Command::new("curl");
    cmd.args([
        "-fsSL",
        "--connect-timeout",
        "10",
        "--max-time",
        "25",
        "-A",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) DevTools-EnvManager/2.7",
        &url,
    ]);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    match cmd.output() {
        Ok(out) if out.status.success() => {
            let body = String::from_utf8_lossy(&out.stdout).to_string();
            format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"url\":\"{}\",\"body\":\"{}\"}}}}",
                escape_json(id),
                escape_json(&url),
                escape_json(&body)
            )
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32001,\"message\":\"请求远程版本列表失败 ({}): {}\"}}}}",
                escape_json(id),
                escape_json(&url),
                escape_json(if err.is_empty() { "HTTP 请求失败或超时" } else { &err })
            )
        }
        Err(e) => format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32001,\"message\":\"调用 curl 失败: {}\"}}}}",
            escape_json(id),
            escape_json(&e.to_string())
        ),
    }
}

fn find_inner_root_and_bin(version_dir: &Path) -> (PathBuf, PathBuf) {
    let mut subdirs = Vec::new();
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(version_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                subdirs.push(p);
            } else if p.is_file() {
                files.push(p);
            }
        }
    }

    let root = if subdirs.len() == 1 && files.is_empty() {
        subdirs.remove(0)
    } else {
        version_dir.to_path_buf()
    };

    let bin_candidate = root.join("bin");
    let bin_dir = if bin_candidate.is_dir() {
        bin_candidate
    } else {
        let cmd_candidate = root.join("cmd");
        if cmd_candidate.is_dir() {
            cmd_candidate
        } else {
            root.clone()
        }
    };
    (root, bin_dir)
}

/// Returns ALL discovered local versions for `envId` (system PATH, DevTools/versions, FlyEnv, well-known dirs, custom dirs).
fn handle_list_managed_versions(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let Some(env_id) = sanitize_segment(&env_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少有效的 envId\"}}}}",
            escape_json(id)
        );
    };

    let path_dirs = get_live_path_dirs();
    let live_path_env = build_live_path_env_string(&path_dirs);
    let custom_dirs = load_custom_scan_dirs();
    let sibling_dirs = detect_sibling_app_dirs(&path_dirs);
    let env_root = managed_versions_root().join(&env_id);

    let mut items = Vec::new();
    let mut active_version = String::new();

    if let Some(probe) = RUNTIME_PROBES.iter().find(|p| p.id == env_id) {
        let discovered = discover_versions_for_probe(probe, &path_dirs, &live_path_env, &custom_dirs, &sibling_dirs);
        for d in discovered {
            if d.active_in_path && active_version.is_empty() {
                active_version = d.version.clone();
            }
            items.push(format!(
                "{{\"version\":\"{}\",\"metaVersion\":\"{}\",\"dir\":\"{}\",\"binDir\":\"{}\",\"binPath\":\"{}\",\"source\":\"{}\",\"managed\":{},\"active\":{}}}",
                escape_json(&d.version),
                escape_json(&d.meta_version),
                escape_json(&d.home_dir.to_string_lossy()),
                escape_json(&d.bin_dir.to_string_lossy()),
                escape_json(&d.bin_path.to_string_lossy()),
                escape_json(&d.source_tag),
                if d.managed { "true" } else { "false" },
                if d.active_in_path { "true" } else { "false" },
            ));
        }
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"envId\":\"{}\",\"rootDir\":\"{}\",\"activeVersion\":\"{}\",\"versions\":[{}]}}}}",
        escape_json(id),
        escape_json(&env_id),
        escape_json(&env_root.to_string_lossy()),
        escape_json(&active_version),
        items.join(",")
    )
}

fn probe_remote_content_length(url: &str) -> u64 {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-fsSLI",
        "--connect-timeout",
        "6",
        "--max-time",
        "10",
        "-A",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) DevTools-EnvManager/2.8",
        url,
    ]);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let Ok(out) = cmd.output() else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut last_len: u64 = 0;
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("content-length:") {
            if let Ok(n) = rest.trim().parse::<u64>() {
                if n > 0 {
                    last_len = n;
                }
            }
        }
    }
    last_len
}

fn job_to_json(job: &DownloadJob) -> String {
    format!(
        "{{\"jobId\":\"{}\",\"envId\":\"{}\",\"version\":\"{}\",\"fileName\":\"{}\",\"phase\":\"{}\",\"downloadedBytes\":{},\"totalBytes\":{},\"speedBps\":{},\"percent\":{},\"extracted\":{},\"dir\":\"{}\",\"binDir\":\"{}\",\"error\":\"{}\"}}",
        escape_json(&job.job_id),
        escape_json(&job.env_id),
        escape_json(&job.version),
        escape_json(&job.file_name),
        escape_json(&job.phase),
        job.downloaded_bytes,
        job.total_bytes,
        job.speed_bps,
        job.percent,
        if job.extracted { "true" } else { "false" },
        escape_json(&job.dir),
        escape_json(&job.bin_dir),
        escape_json(&job.error),
    )
}

fn handle_start_download(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let version_raw = extract_json_str(&inner_input, "version")
        .or_else(|| extract_json_str(raw_json, "version"))
        .unwrap_or_default();
    let url = extract_json_str(&inner_input, "url")
        .or_else(|| extract_json_str(raw_json, "url"))
        .unwrap_or_default();
    let source = extract_json_str(&inner_input, "source")
        .or_else(|| extract_json_str(raw_json, "source"))
        .unwrap_or_else(|| "官方源".to_string());
    let req_filename = extract_json_str(&inner_input, "fileName")
        .or_else(|| extract_json_str(raw_json, "fileName"))
        .unwrap_or_default();
    let expected_size: u64 = extract_json_str(&inner_input, "expectedSize")
        .or_else(|| extract_json_str(raw_json, "expectedSize"))
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    let (Some(env_id), Some(version)) = (sanitize_segment(&env_id_raw), sanitize_segment(&version_raw)) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的 envId 或 version 参数\"}}}}",
            escape_json(id)
        );
    };
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的下载地址: {}\"}}}}",
            escape_json(id),
            escape_json(&url)
        );
    }

    let file_name = if !req_filename.trim().is_empty() {
        req_filename.trim().to_string()
    } else {
        url.split('?')
            .next()
            .unwrap_or(&url)
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("package.bin")
            .to_string()
    };

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let job_id = format!("dl_{}_{}_{}", env_id, version, now_ms);
    let cancel_flag = Arc::new(AtomicBool::new(false));

    let init_job = DownloadJob {
        job_id: job_id.clone(),
        env_id: env_id.clone(),
        version: version.clone(),
        file_name: file_name.clone(),
        phase: "connecting".to_string(),
        downloaded_bytes: 0,
        total_bytes: expected_size,
        speed_bps: 0,
        percent: if expected_size > 0 { 0 } else { -1 },
        extracted: false,
        dir: String::new(),
        bin_dir: String::new(),
        error: String::new(),
        cancel_flag: Arc::clone(&cancel_flag),
    };

    if let Ok(mut map) = download_jobs().lock() {
        map.insert(job_id.clone(), init_job.clone());
    }

    let jid = job_id.clone();
    std::thread::spawn(move || {
        let update_job = |f: &dyn Fn(&mut DownloadJob)| {
            if let Ok(mut map) = download_jobs().lock() {
                if let Some(j) = map.get_mut(&jid) {
                    f(j);
                }
            }
        };

        let version_dir = managed_versions_root().join(&env_id).join(&version);
        if let Err(e) = fs::create_dir_all(&version_dir) {
            update_job(&|j| {
                j.phase = "error".into();
                j.error = format!("创建目标目录失败: {}", e);
            });
            return;
        }

        // Probe Content-Length if not already known
        let total = if expected_size > 0 {
            expected_size
        } else {
            probe_remote_content_length(&url)
        };
        if cancel_flag.load(Ordering::Relaxed) {
            update_job(&|j| j.phase = "cancelled".into());
            return;
        }
        update_job(&|j| {
            j.total_bytes = total;
            j.phase = "downloading".into();
            j.percent = if total > 0 { 0 } else { -1 };
        });

        let dest_file = version_dir.join(&file_name);
        let part_file = version_dir.join(format!("{}.part", &file_name));
        let _ = fs::remove_file(&part_file);

        let mut dl_cmd = Command::new("curl");
        dl_cmd
            .args([
                "-fSL",
                "--connect-timeout",
                "15",
                "--max-time",
                "1800",
                "-A",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) DevTools-EnvManager/2.8",
                "-o",
                &part_file.to_string_lossy(),
                &url,
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            dl_cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = match dl_cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                update_job(&|j| {
                    j.phase = "error".into();
                    j.error = format!("启动下载进程失败: {}", e);
                });
                return;
            }
        };

        let mut last_bytes: u64 = 0;
        let mut last_tick = Instant::now();
        let mut smooth_speed: f64 = 0.0;

        loop {
            if cancel_flag.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_file(&part_file);
                update_job(&|j| {
                    j.phase = "cancelled".into();
                    j.speed_bps = 0;
                });
                return;
            }

            let cur_bytes = fs::metadata(&part_file).map(|m| m.len()).unwrap_or(last_bytes);
            let elapsed = last_tick.elapsed().as_secs_f64();
            if elapsed >= 0.2 {
                let inst_speed = cur_bytes.saturating_sub(last_bytes) as f64 / elapsed;
                smooth_speed = if smooth_speed <= 0.1 {
                    inst_speed
                } else {
                    smooth_speed * 0.65 + inst_speed * 0.35
                };
                last_bytes = cur_bytes;
                last_tick = Instant::now();
                let pct = if total > 0 {
                    ((cur_bytes.saturating_mul(100) / total).min(99)) as i32
                } else {
                    -1
                };
                let spd = smooth_speed.max(0.0) as u64;
                update_job(&|j| {
                    j.downloaded_bytes = cur_bytes;
                    j.speed_bps = spd;
                    j.percent = pct;
                });
            }

            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => std::thread::sleep(Duration::from_millis(200)),
                Err(_) => break,
            }
        }

        let output = match child.wait_with_output() {
            Ok(o) => o,
            Err(e) => {
                let _ = fs::remove_file(&part_file);
                update_job(&|j| {
                    j.phase = "error".into();
                    j.error = format!("等待下载进程异常: {}", e);
                });
                return;
            }
        };

        if !output.status.success() {
            let _ = fs::remove_file(&part_file);
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            update_job(&|j| {
                j.phase = "error".into();
                j.speed_bps = 0;
                j.error = if stderr.is_empty() {
                    format!("下载失败 ({})", url)
                } else {
                    stderr.clone()
                };
            });
            return;
        }

        let final_size = fs::metadata(&part_file).map(|m| m.len()).unwrap_or(last_bytes);
        let _ = fs::remove_file(&dest_file);
        if let Err(e) = fs::rename(&part_file, &dest_file) {
            let _ = fs::remove_file(&part_file);
            update_job(&|j| {
                j.phase = "error".into();
                j.error = format!("保存下载文件失败: {}", e);
            });
            return;
        }

        let lower_name = file_name.to_ascii_lowercase();
        let is_archive = lower_name.ends_with(".zip")
            || lower_name.ends_with(".tar.gz")
            || lower_name.ends_with(".tgz")
            || lower_name.ends_with(".tar.xz");

        update_job(&|j| {
            j.downloaded_bytes = final_size;
            if j.total_bytes < final_size {
                j.total_bytes = final_size;
            }
            j.percent = 100;
            j.speed_bps = 0;
            if is_archive {
                j.phase = "extracting".into();
            }
        });

        let mut extracted = false;
        if is_archive {
            let mut tar_cmd = Command::new("tar");
            tar_cmd.args([
                "-xf",
                &dest_file.to_string_lossy(),
                "-C",
                &version_dir.to_string_lossy(),
            ]);
            #[cfg(target_os = "windows")]
            {
                tar_cmd.creation_flags(CREATE_NO_WINDOW);
            }
            if let Ok(o) = tar_cmd.output() {
                if o.status.success() {
                    extracted = true;
                    let _ = fs::remove_file(&dest_file);
                }
            }
        } else if env_id == "minio" && cfg!(target_os = "windows") && !lower_name.ends_with(".exe") {
            let minio_exe = version_dir.join("minio.exe");
            let _ = fs::rename(&dest_file, &minio_exe);
        }

        let (home_dir, bin_dir) = find_inner_root_and_bin(&version_dir);
        let done_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let meta = format!(
            "{{\"envId\":\"{}\",\"version\":\"{}\",\"source\":\"{}\",\"url\":\"{}\",\"fileName\":\"{}\",\"extracted\":{},\"homeDir\":\"{}\",\"binDir\":\"{}\",\"downloadedAtMs\":{}}}",
            escape_json(&env_id),
            escape_json(&version),
            escape_json(&source),
            escape_json(&url),
            escape_json(&file_name),
            if extracted { "true" } else { "false" },
            escape_json(&home_dir.to_string_lossy()),
            escape_json(&bin_dir.to_string_lossy()),
            done_ms
        );
        let _ = fs::write(home_dir.join(".devtools-meta.json"), &meta);
        let _ = fs::write(version_dir.join(".devtools-meta.json"), &meta);

        let dir_s = version_dir.to_string_lossy().to_string();
        let bin_s = bin_dir.to_string_lossy().to_string();
        update_job(&|j| {
            j.phase = "done".into();
            j.extracted = extracted;
            j.dir = dir_s.clone();
            j.bin_dir = bin_s.clone();
            j.percent = 100;
            j.speed_bps = 0;
        });
    });

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{}}}",
        escape_json(id),
        job_to_json(&init_job)
    )
}

fn handle_get_download_progress(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let job_id = extract_json_str(&inner_input, "jobId")
        .or_else(|| extract_json_str(raw_json, "jobId"))
        .unwrap_or_default();

    if let Ok(map) = download_jobs().lock() {
        if !job_id.is_empty() {
            if let Some(job) = map.get(&job_id) {
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{}}}",
                    escape_json(id),
                    job_to_json(job)
                );
            }
            return format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32006,\"message\":\"未找到下载任务: {}\"}}}}",
                escape_json(id),
                escape_json(&job_id)
            );
        }
        let all: Vec<String> = map.values().map(job_to_json).collect();
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"jobs\":[{}]}}}}",
            escape_json(id),
            all.join(",")
        );
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32006,\"message\":\"读取下载进度失败\"}}}}",
        escape_json(id)
    )
}

fn handle_cancel_download(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let job_id = extract_json_str(&inner_input, "jobId")
        .or_else(|| extract_json_str(raw_json, "jobId"))
        .unwrap_or_default();

    if let Ok(mut map) = download_jobs().lock() {
        if let Some(job) = map.get_mut(&job_id) {
            job.cancel_flag.store(true, Ordering::Relaxed);
            job.phase = "cancelled".into();
            return format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"jobId\":\"{}\"}}}}",
                escape_json(id),
                escape_json(&job_id)
            );
        }
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":false,\"jobId\":\"{}\"}}}}",
        escape_json(id),
        escape_json(&job_id)
    )
}

fn handle_download_version(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let version_raw = extract_json_str(&inner_input, "version")
        .or_else(|| extract_json_str(raw_json, "version"))
        .unwrap_or_default();
    let url = extract_json_str(&inner_input, "url")
        .or_else(|| extract_json_str(raw_json, "url"))
        .unwrap_or_default();
    let source = extract_json_str(&inner_input, "source")
        .or_else(|| extract_json_str(raw_json, "source"))
        .unwrap_or_else(|| "官方源".to_string());
    let req_filename = extract_json_str(&inner_input, "fileName")
        .or_else(|| extract_json_str(raw_json, "fileName"))
        .unwrap_or_default();

    let (Some(env_id), Some(version)) = (sanitize_segment(&env_id_raw), sanitize_segment(&version_raw)) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的 envId 或 version 参数\"}}}}",
            escape_json(id)
        );
    };
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的下载地址: {}\"}}}}",
            escape_json(id),
            escape_json(&url)
        );
    }

    let version_dir = managed_versions_root().join(&env_id).join(&version);
    if let Err(e) = fs::create_dir_all(&version_dir) {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32002,\"message\":\"创建目标目录失败: {}\"}}}}",
            escape_json(id),
            escape_json(&e.to_string())
        );
    }

    let file_name = if !req_filename.trim().is_empty() {
        req_filename.trim().to_string()
    } else {
        url.split('?')
            .next()
            .unwrap_or(&url)
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("package.bin")
            .to_string()
    };

    let dest_file = version_dir.join(&file_name);
    let part_file = version_dir.join(format!("{}.part", &file_name));

    let mut dl_cmd = Command::new("curl");
    dl_cmd.args([
        "-fSL",
        "--connect-timeout",
        "15",
        "--max-time",
        "900",
        "-A",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) DevTools-EnvManager/2.7",
        "-o",
        &part_file.to_string_lossy(),
        &url,
    ]);
    #[cfg(target_os = "windows")]
    {
        dl_cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let dl_out = match dl_cmd.output() {
        Ok(o) => o,
        Err(e) => {
            let _ = fs::remove_file(&part_file);
            return format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32002,\"message\":\"启动下载进程失败: {}\"}}}}",
                escape_json(id),
                escape_json(&e.to_string())
            );
        }
    };

    if !dl_out.status.success() {
        let _ = fs::remove_file(&part_file);
        let stderr = String::from_utf8_lossy(&dl_out.stderr).trim().to_string();
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32002,\"message\":\"下载失败 ({}): {}\"}}}}",
            escape_json(id),
            escape_json(&url),
            escape_json(if stderr.is_empty() { "远程文件不存在或网络超时" } else { &stderr })
        );
    }

    let _ = fs::remove_file(&dest_file);
    if let Err(e) = fs::rename(&part_file, &dest_file) {
        let _ = fs::remove_file(&part_file);
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32002,\"message\":\"保存下载文件失败: {}\"}}}}",
            escape_json(id),
            escape_json(&e.to_string())
        );
    }

    let lower_name = file_name.to_ascii_lowercase();
    let mut extracted = false;
    if lower_name.ends_with(".zip")
        || lower_name.ends_with(".tar.gz")
        || lower_name.ends_with(".tgz")
        || lower_name.ends_with(".tar.xz")
    {
        let mut tar_cmd = Command::new("tar");
        tar_cmd.args([
            "-xf",
            &dest_file.to_string_lossy(),
            "-C",
            &version_dir.to_string_lossy(),
        ]);
        #[cfg(target_os = "windows")]
        {
            tar_cmd.creation_flags(CREATE_NO_WINDOW);
        }
        if let Ok(o) = tar_cmd.output() {
            if o.status.success() {
                extracted = true;
                let _ = fs::remove_file(&dest_file);
            }
        }
    } else if env_id == "minio" && cfg!(target_os = "windows") && !lower_name.ends_with(".exe") {
        let minio_exe = version_dir.join("minio.exe");
        let _ = fs::rename(&dest_file, &minio_exe);
    }

    let (home_dir, bin_dir) = find_inner_root_and_bin(&version_dir);
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let meta = format!(
        "{{\"envId\":\"{}\",\"version\":\"{}\",\"source\":\"{}\",\"url\":\"{}\",\"fileName\":\"{}\",\"extracted\":{},\"homeDir\":\"{}\",\"binDir\":\"{}\",\"downloadedAtMs\":{}}}",
        escape_json(&env_id),
        escape_json(&version),
        escape_json(&source),
        escape_json(&url),
        escape_json(&file_name),
        if extracted { "true" } else { "false" },
        escape_json(&home_dir.to_string_lossy()),
        escape_json(&bin_dir.to_string_lossy()),
        now_ms
    );
    let _ = fs::write(home_dir.join(".devtools-meta.json"), &meta);
    let _ = fs::write(version_dir.join(".devtools-meta.json"), &meta);

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"envId\":\"{}\",\"version\":\"{}\",\"dir\":\"{}\",\"binDir\":\"{}\",\"fileName\":\"{}\",\"extracted\":{}}}}}",
        escape_json(id),
        escape_json(&env_id),
        escape_json(&version),
        escape_json(&version_dir.to_string_lossy()),
        escape_json(&bin_dir.to_string_lossy()),
        escape_json(&file_name),
        if extracted { "true" } else { "false" }
    )
}

/// Activate ANY discovered local version via FlyEnv-style Directory Junction (`<AppData>/DevTools/env/<envId>`)
/// + direct fast Registry write (`reg.exe`, ~15ms, zero deadlock) + detached async WM_SETTINGCHANGE broadcast.
fn handle_activate_version(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let version_raw = extract_json_str(&inner_input, "version")
        .or_else(|| extract_json_str(raw_json, "version"))
        .unwrap_or_default();
    let custom_bin_dir = extract_json_str(&inner_input, "binDir")
        .or_else(|| extract_json_str(raw_json, "binDir"))
        .unwrap_or_default();
    let custom_home_dir = extract_json_str(&inner_input, "dir")
        .or_else(|| extract_json_str(raw_json, "dir"))
        .unwrap_or_default();

    let (Some(env_id), Some(version)) = (sanitize_segment(&env_id_raw), sanitize_segment(&version_raw)) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的 envId 或 version 参数\"}}}}",
            escape_json(id)
        );
    };

    let (home_dir, bin_dir) = if !custom_bin_dir.trim().is_empty() && Path::new(&custom_bin_dir).is_dir() {
        let b = PathBuf::from(&custom_bin_dir);
        let h = if !custom_home_dir.trim().is_empty() && Path::new(&custom_home_dir).is_dir() {
            PathBuf::from(&custom_home_dir)
        } else {
            infer_home_and_bin_dir(&b.join("placeholder")).0
        };
        (h, b)
    } else {
        let vdir_opt = all_managed_versions_roots()
            .into_iter()
            .map(|r| r.join(&env_id).join(&version))
            .find(|p| p.is_dir());
        let Some(vdir) = vdir_opt else {
            return format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32003,\"message\":\"本地未找到该版本目录\"}}}}",
                escape_json(id)
            );
        };
        find_inner_root_and_bin(&vdir)
    };

    // Resolve real canonical target (if user selected a junction/symlink, point our junction to the real dir)
    let real_home = fs::canonicalize(&home_dir).unwrap_or_else(|_| home_dir.clone());
    let real_home_clean = strip_windows_verbatim_prefix(&real_home);
    let real_bin = fs::canonicalize(&bin_dir).unwrap_or_else(|_| bin_dir.clone());
    let real_bin_clean = strip_windows_verbatim_prefix(&real_bin);

    // 1. Create / repoint `<AppData>/DevTools/env/<envId>` Junction (Windows) or Symlink (Unix)
    let env_links_root = managed_env_links_root();
    let _ = fs::create_dir_all(&env_links_root);
    let junction_path = env_links_root.join(&env_id);
    let active_entry_dir = match update_env_junction(&junction_path, &real_home_clean) {
        Ok(()) => {
            // Preserve relative bin/cmd subdir under the junction if bin_dir != home_dir
            if let Ok(rel) = real_bin_clean.strip_prefix(&real_home_clean) {
                if !rel.as_os_str().is_empty() && junction_path.join(rel).is_dir() {
                    junction_path.join(rel)
                } else {
                    junction_path.clone()
                }
            } else {
                junction_path.clone()
            }
        }
        Err(_) => real_bin_clean.clone(),
    };

    let home_var = env_home_var(&env_id);
    let env_root_v = managed_versions_root().join(&env_id);
    let env_root_l = legacy_runtimes_root().join(&env_id);

    // Collect all currently discovered bin dirs for this env so old ones in User PATH get replaced cleanly
    let mut old_env_bin_keys: HashSet<String> = HashSet::new();
    let cur_path_dirs = get_live_path_dirs();
    let live_path_env = build_live_path_env_string(&cur_path_dirs);
    let custom_dirs = load_custom_scan_dirs();
    let sibling_dirs = detect_sibling_app_dirs(&cur_path_dirs);
    if let Some(probe) = RUNTIME_PROBES.iter().find(|p| p.id == env_id) {
        for d in discover_versions_for_probe(probe, &cur_path_dirs, &live_path_env, &custom_dirs, &sibling_dirs) {
            old_env_bin_keys.insert(normalize_path_key(&d.bin_dir.to_string_lossy()));
            old_env_bin_keys.insert(canonical_key(&d.bin_dir));
        }
    }

    #[cfg(target_os = "windows")]
    {
        let existing_user_path = read_win_reg_value(r"HKCU\Environment", "Path").unwrap_or_default();
        let root_v_low = normalize_path_key(&env_root_v.to_string_lossy());
        let root_l_low = normalize_path_key(&env_root_l.to_string_lossy());
        let junc_low = normalize_path_key(&junction_path.to_string_lossy());
        let active_str = active_entry_dir.to_string_lossy().to_string();
        let active_low = normalize_path_key(&active_str);

        let mut next_parts: Vec<String> = Vec::new();
        next_parts.push(active_str.clone());
        let mut seen: HashSet<String> = HashSet::new();
        seen.insert(active_low.clone());

        for raw in existing_user_path.split(';') {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let low = normalize_path_key(trimmed);
            let expanded = expand_env_vars(trimmed);
            let exp_low = normalize_path_key(&expanded);
            let canon_low = canonical_key(Path::new(&expanded));
            if low == active_low
                || exp_low == active_low
                || exp_low.starts_with(&root_v_low)
                || exp_low.starts_with(&root_l_low)
                || exp_low.starts_with(&junc_low)
                || old_env_bin_keys.contains(&exp_low)
                || old_env_bin_keys.contains(&canon_low)
            {
                continue;
            }
            if seen.insert(exp_low) {
                next_parts.push(trimmed.to_string());
            }
        }

        let next_path = next_parts.join(";");
        if let Err(e) = write_win_reg_value(r"HKCU\Environment", "Path", "REG_EXPAND_SZ", &next_path) {
            return format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32004,\"message\":\"写入用户 PATH 失败: {}\"}}}}",
                escape_json(id),
                escape_json(&e)
            );
        }
        if let Some(hv) = home_var {
            let home_val = if junction_path.is_dir() {
                junction_path.to_string_lossy().to_string()
            } else {
                real_home_clean.to_string_lossy().to_string()
            };
            let _ = write_win_reg_value(r"HKCU\Environment", hv, "REG_SZ", &home_val);
        }

        // Detached async WM_SETTINGCHANGE broadcast (never blocks RPC!)
        spawn_windows_env_broadcast();
    }

    write_active_version_marker(&env_id, &version);

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"envId\":\"{}\",\"version\":\"{}\",\"binDir\":\"{}\",\"homeVar\":\"{}\",\"message\":\"已切换至 {} {}\"}}}}",
        escape_json(id),
        escape_json(&env_id),
        escape_json(&version),
        escape_json(&active_entry_dir.to_string_lossy()),
        escape_json(home_var.unwrap_or("")),
        escape_json(&env_id),
        escape_json(&version)
    )
}

fn strip_windows_verbatim_prefix(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        p.to_path_buf()
    }
}

fn update_env_junction(link_path: &Path, target_dir: &Path) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(link_path) {
        if meta.file_type().is_symlink() || meta.is_dir() {
            #[cfg(target_os = "windows")]
            {
                // `rmdir` removes a Windows Junction pointer safely without deleting target contents
                let mut rm = Command::new("cmd");
                rm.args(["/C", "rmdir", "/Q", &link_path.to_string_lossy()]);
                rm.creation_flags(CREATE_NO_WINDOW);
                let _ = rm.output();
            }
            #[cfg(not(target_os = "windows"))]
            {
                let _ = fs::remove_file(link_path);
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let mut mk = Command::new("cmd");
        mk.args([
            "/C",
            "mklink",
            "/J",
            &link_path.to_string_lossy(),
            &target_dir.to_string_lossy(),
        ]);
        mk.creation_flags(CREATE_NO_WINDOW);
        let out = mk.output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        std::os::unix::fs::symlink(target_dir, link_path).map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "windows")]
fn write_win_reg_value(key: &str, value_name: &str, reg_type: &str, data: &str) -> Result<(), String> {
    let mut cmd = Command::new("reg");
    cmd.args(["add", key, "/v", value_name, "/t", reg_type, "/d", data, "/f"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(if !err.is_empty() { err } else { stdout })
    }
}

#[cfg(target_os = "windows")]
fn spawn_windows_env_broadcast() {
    let script = r#"try { Add-Type -Namespace DtEnv -Name Native -MemberDefinition '[System.Runtime.InteropServices.DllImport("user32.dll",CharSet=System.Runtime.InteropServices.CharSet.Unicode)] public static extern System.IntPtr SendMessageTimeout(System.IntPtr hWnd, uint Msg, System.UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out System.UIntPtr lpdwResult);'; $r = [System.UIntPtr]::Zero; [DtEnv.Native]::SendMessageTimeout([System.IntPtr]0xffff, 0x001A, [System.UIntPtr]::Zero, 'Environment', 0x0002, 2000, [ref]$r) | Out-Null } catch {}"#;
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.spawn();
}

fn handle_remove_version(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let version_raw = extract_json_str(&inner_input, "version")
        .or_else(|| extract_json_str(raw_json, "version"))
        .unwrap_or_default();
    let target_dir_raw = extract_json_str(&inner_input, "dir")
        .or_else(|| extract_json_str(raw_json, "dir"))
        .unwrap_or_default();

    let (Some(env_id), Some(version)) = (sanitize_segment(&env_id_raw), sanitize_segment(&version_raw)) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的 envId 或 version 参数\"}}}}",
            escape_json(id)
        );
    };

    let allowed_roots: Vec<PathBuf> = all_managed_versions_roots()
        .into_iter()
        .map(|r| r.join(&env_id))
        .collect();

    let target = if !target_dir_raw.trim().is_empty() {
        let p = PathBuf::from(&target_dir_raw);
        if allowed_roots.iter().any(|r| is_under_dir(&p, r)) {
            p
        } else {
            return format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"安全保护：仅允许删除工具箱托管目录内的版本\"}}}}",
                escape_json(id)
            );
        }
    } else {
        all_managed_versions_roots()
            .into_iter()
            .map(|r| r.join(&env_id).join(&version))
            .find(|p| p.is_dir())
            .unwrap_or_else(|| managed_versions_root().join(&env_id).join(&version))
    };

    if target.is_dir() {
        if let Err(e) = fs::remove_dir_all(&target) {
            return format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"删除本地版本失败: {}\"}}}}",
                escape_json(id),
                escape_json(&e.to_string())
            );
        }
    }
    if read_active_version_marker(&env_id) == version {
        for root in all_managed_versions_roots() {
            let _ = fs::remove_file(root.join(&env_id).join(".active_version"));
        }
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"envId\":\"{}\",\"version\":\"{}\"}}}}",
        escape_json(id),
        escape_json(&env_id),
        escape_json(&version)
    )
}

fn handle_open_version_dir(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let dir_raw = extract_json_str(&inner_input, "dir")
        .or_else(|| extract_json_str(raw_json, "dir"))
        .unwrap_or_default();
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let version_raw = extract_json_str(&inner_input, "version")
        .or_else(|| extract_json_str(raw_json, "version"))
        .unwrap_or_default();

    let target = if !dir_raw.trim().is_empty() && Path::new(&dir_raw).exists() {
        PathBuf::from(dir_raw)
    } else {
        match (sanitize_segment(&env_id_raw), sanitize_segment(&version_raw)) {
            (Some(env_id), Some(version)) => managed_versions_root().join(env_id).join(version),
            (Some(env_id), None) => managed_versions_root().join(env_id),
            _ => managed_versions_root(),
        }
    };
    let _ = fs::create_dir_all(&target);

    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(&target).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&target).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(&target).spawn();
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"dir\":\"{}\"}}}}",
        escape_json(id),
        escape_json(&target.to_string_lossy())
    )
}

fn handle_scan_runtimes(id: &str) -> String {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let path_dirs = get_live_path_dirs();
    let live_path_env = build_live_path_env_string(&path_dirs);
    let custom_dirs = load_custom_scan_dirs();
    let sibling_dirs = detect_sibling_app_dirs(&path_dirs);

    // Parallel probe all 19 environments concurrently using std::thread::scope
    let items: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = RUNTIME_PROBES
            .iter()
            .map(|probe| {
                let path_dirs = &path_dirs;
                let live_path_env = &live_path_env;
                let custom_dirs = &custom_dirs;
                let sibling_dirs = &sibling_dirs;
                s.spawn(move || {
                    let discovered = discover_versions_for_probe(
                        probe,
                        path_dirs,
                        live_path_env,
                        custom_dirs,
                        sibling_dirs,
                    );
                    let primary = discovered
                        .iter()
                        .find(|d| d.active_in_path)
                        .or_else(|| discovered.first());

                    let (installed, version, bin_path, count) = if let Some(p) = primary {
                        (
                            true,
                            p.version.clone(),
                            p.bin_path.to_string_lossy().to_string(),
                            discovered.len(),
                        )
                    } else {
                        (false, String::new(), String::new(), 0)
                    };

                    format!(
                        "{{\"id\":\"{}\",\"name\":\"{}\",\"category\":\"{}\",\"installed\":{},\"version\":\"{}\",\"binPath\":\"{}\",\"versionCount\":{}}}",
                        escape_json(probe.id),
                        escape_json(probe.name),
                        escape_json(probe.category),
                        if installed { "true" } else { "false" },
                        escape_json(&version),
                        escape_json(&bin_path),
                        count,
                    )
                })
            })
            .collect();

        handles
            .into_iter()
            .filter_map(|h| h.join().ok())
            .collect()
    });

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"os\":\"{}\",\"arch\":\"{}\",\"scannedAtMs\":{},\"runtimes\":[{}]}}}}",
        escape_json(id),
        escape_json(env::consts::OS),
        escape_json(env::consts::ARCH),
        now_ms,
        items.join(",")
    )
}

fn handle_list_services(id: &str) -> String {
    let path_dirs = get_live_path_dirs();
    let live_path_env = build_live_path_env_string(&path_dirs);
    let custom_dirs = load_custom_scan_dirs();
    let sibling_dirs = detect_sibling_app_dirs(&path_dirs);

    // Parallel probe all 9 local services + TCP ports concurrently
    let items: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = SERVICE_PROBES
            .iter()
            .map(|probe| {
                let path_dirs = &path_dirs;
                let live_path_env = &live_path_env;
                let custom_dirs = &custom_dirs;
                let sibling_dirs = &sibling_dirs;
                s.spawn(move || {
                    let svc_cfg = service_mgr::load_service_settings(probe.id);
                    let port = svc_cfg.port;
                    let running = is_local_port_open(port);
                    let rt_probe = RUNTIME_PROBES.iter().find(|r| r.id == probe.id);
                    let discovered = if let Some(rp) = rt_probe {
                        discover_versions_for_probe(
                            rp,
                            path_dirs,
                            live_path_env,
                            custom_dirs,
                            sibling_dirs,
                        )
                    } else {
                        Vec::new()
                    };
                    let primary = discovered
                        .iter()
                        .find(|d| d.active_in_path)
                        .or_else(|| discovered.first());
                    let (installed, version, bin_path) = if let Some(p) = primary {
                        (true, p.version.clone(), p.bin_path.to_string_lossy().to_string())
                    } else {
                        (running, String::new(), String::new())
                    };
                    let service_name = probe.service_names.first().copied().unwrap_or(probe.id);

                    format!(
                        "{{\"id\":\"{}\",\"name\":\"{}\",\"category\":\"{}\",\"port\":{},\"consolePort\":{},\"installed\":{},\"running\":{},\"version\":\"{}\",\"binPath\":\"{}\",\"serviceName\":\"{}\"}}",
                        escape_json(probe.id),
                        escape_json(probe.name),
                        escape_json(probe.category),
                        port,
                        svc_cfg.console_port,
                        if installed { "true" } else { "false" },
                        if running { "true" } else { "false" },
                        escape_json(&version),
                        escape_json(&bin_path),
                        escape_json(service_name),
                    )
                })
            })
            .collect();

        handles
            .into_iter()
            .filter_map(|h| h.join().ok())
            .collect()
    });

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"services\":[{}]}}}}",
        escape_json(id),
        items.join(",")
    )
}

#[allow(dead_code)]
fn handle_control_service(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let svc_id = extract_json_str(&inner_input, "serviceId")
        .or_else(|| extract_json_str(&inner_input, "serviceName"))
        .or_else(|| extract_json_str(raw_json, "serviceId"))
        .or_else(|| extract_json_str(raw_json, "serviceName"))
        .unwrap_or_default();
    let op = extract_json_str(&inner_input, "op")
        .or_else(|| extract_json_str(raw_json, "op"))
        .unwrap_or_else(|| "start".to_string());

    let probe = SERVICE_PROBES.iter().find(|p| p.id == svc_id);
    let candidate_names: Vec<&str> = if let Some(p) = probe {
        p.service_names.to_vec()
    } else if !svc_id.is_empty() {
        vec![svc_id.as_str()]
    } else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少 serviceId 参数\"}}}}",
            escape_json(id)
        );
    };

    let mut last_err = String::new();
    for svc_name in candidate_names {
        let res = run_os_service_op(svc_name, &op);
        match res {
            Ok(msg) => {
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"service\":\"{}\",\"op\":\"{}\",\"message\":\"{}\"}}}}",
                    escape_json(id),
                    escape_json(svc_name),
                    escape_json(&op),
                    escape_json(&msg)
                );
            }
            Err(e) => last_err = e,
        }
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32000,\"message\":\"执行系统服务控制失败（可能需要管理员权限或未注册为系统服务）: {}\"}}}}",
        escape_json(id),
        escape_json(&last_err)
    )
}

pub(crate) fn run_os_service_op(service_name: &str, op: &str) -> Result<String, String> {
    if cfg!(target_os = "windows") {
        let escaped = service_name.replace('\'', "''");
        let ps_action = match op {
            "start" => "Start-Service -Name $s.Name -ErrorAction Stop",
            "stop" => "Stop-Service -Name $s.Name -Force -ErrorAction Stop",
            "restart" => "Restart-Service -Name $s.Name -Force -ErrorAction Stop",
            _ => return Err(format!("不支持的操作: {}", op)),
        };
        let ps = format!(
            "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; \
             $s = Get-Service -Name '{}' -ErrorAction SilentlyContinue; \
             if (-not $s) {{ [Console]::Error.WriteLine('SERVICE_NOT_FOUND'); exit 44 }}; \
             try {{ {}; Write-Output ('已执行系统服务 ' + $s.Name) }} \
             catch {{ [Console]::Error.WriteLine($_.Exception.Message); exit 1 }}",
            escaped, ps_action
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-Command", &ps]);
        #[cfg(target_os = "windows")]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let out = cmd.output().map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if out.status.success() {
            Ok(stdout)
        } else if stderr.contains("SERVICE_NOT_FOUND") {
            Err("SERVICE_NOT_FOUND".to_string())
        } else if stderr.to_lowercase().contains("access")
            || stderr.contains("拒绝访问")
            || stderr.contains("权限")
        {
            Err(format!("需要管理员权限控制系统服务「{}」: {}", service_name, stderr))
        } else {
            Err(if stderr.is_empty() {
                format!("控制系统服务「{}」失败", service_name)
            } else {
                stderr
            })
        }
    } else if cfg!(target_os = "macos") {
        let out = Command::new("brew")
            .args(["services", op, service_name])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    } else {
        let out = Command::new("systemctl")
            .args([op, service_name])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
}

fn handle_check_path_entries(id: &str) -> String {
    let dirs = get_live_path_dirs();
    let mut entries = Vec::new();
    let mut existing = 0usize;
    let mut missing = 0usize;

    for p in dirs {
        let raw = p.to_string_lossy().to_string();
        let exists = p.exists();
        if exists {
            existing += 1;
        } else {
            missing += 1;
        }
        entries.push(format!(
            "{{\"path\":\"{}\",\"exists\":{},\"duplicate\":false}}",
            escape_json(&raw),
            if exists { "true" } else { "false" },
        ));
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"total\":{},\"existing\":{},\"missing\":{},\"duplicates\":0,\"entries\":[{}]}}}}",
        escape_json(id),
        entries.len(),
        existing,
        missing,
        entries.join(",")
    )
}

fn handle_get_env_vars(id: &str) -> String {
    let mut items = Vec::with_capacity(DEV_ENV_KEYS.len());
    for key in DEV_ENV_KEYS {
        let val = env::var(key).unwrap_or_default();
        let set = !val.is_empty();
        items.push(format!(
            "{{\"key\":\"{}\",\"value\":\"{}\",\"set\":{}}}",
            escape_json(key),
            escape_json(&val),
            if set { "true" } else { "false" }
        ));
    }
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"vars\":[{}]}}}}",
        escape_json(id),
        items.join(",")
    )
}

pub(crate) fn is_local_port_open(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok()
}

fn is_windows_store_stub(path: &Path) -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }
    let lower = path.to_string_lossy().to_lowercase();
    lower.contains("\\microsoft\\windowsapps\\")
}

fn run_version_cmd(bin: &Path, args: &[&str], probe_id: &str, live_path_env: &str) -> String {
    let ext = bin
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mut cmd = if cfg!(target_os = "windows") && (ext == "bat" || ext == "cmd") {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(bin).args(args);
        c
    } else {
        let mut c = Command::new(bin);
        c.args(args);
        c
    };

    if let Some(parent) = bin.parent() {
        cmd.current_dir(parent);
    }
    if !live_path_env.is_empty() {
        cmd.env("PATH", live_path_env);
    }
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match cmd.output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let combined = format!("{}\n{}", stdout, stderr);
            let lower = combined.to_lowercase();
            if lower.contains("was not found")
                || lower.contains("microsoft store")
                || lower.contains("is not recognized")
                || lower.contains("no such file")
            {
                return String::new();
            }
            if !out.status.success() && find_semver_token(&combined).is_none() {
                return String::new();
            }
            extract_clean_version(&combined, probe_id)
        }
        Err(_) => String::new(),
    }
}

fn extract_clean_version(raw: &str, probe_id: &str) -> String {
    if probe_id == "spark" {
        for line in raw.lines() {
            let lower = line.to_lowercase();
            if let Some(pos) = lower.find("version") {
                let tail = line[pos + "version".len()..].trim();
                if let Some(tok) = find_semver_token(tail) {
                    return tok;
                }
            }
        }
    }
    if probe_id == "minio" {
        for line in raw.lines() {
            if let Some(pos) = line.find("RELEASE.") {
                let token: String = line[pos..]
                    .chars()
                    .take_while(|c| !c.is_whitespace() && *c != '(')
                    .collect();
                if !token.is_empty() {
                    return token;
                }
            }
        }
    }

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(tok) = find_semver_token(trimmed) {
            return tok;
        }
    }

    raw.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .chars()
        .take(64)
        .collect()
}

fn find_semver_token(line: &str) -> Option<String> {
    for raw_tok in line.split(|c: char| c.is_whitespace() || c == '"' || c == ',' || c == ';' || c == '(' || c == ')') {
        let t = raw_tok.trim();
        if t.is_empty() {
            continue;
        }
        let cleaned = t
            .strip_prefix("go")
            .or_else(|| t.strip_prefix("v="))
            .or_else(|| t.strip_prefix("V="))
            .or_else(|| t.strip_prefix('v'))
            .or_else(|| t.strip_prefix('V'))
            .unwrap_or(t);
        let bytes = cleaned.as_bytes();
        if bytes.len() >= 3 && bytes[0].is_ascii_digit() && cleaned.contains('.') {
            let valid: String = cleaned
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
                .collect();
            if valid.contains('.') && valid.chars().any(|c| c.is_ascii_digit()) {
                return Some(valid);
            }
        }
    }
    None
}

pub(crate) fn extract_json_str(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let idx = json.find(&needle)?;
    let rest = &json[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if let Some(stripped) = after.strip_prefix('"') {
        let mut out = String::new();
        let mut escaped = false;
        for ch in stripped.chars() {
            if escaped {
                match ch {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                return Some(out);
            } else {
                out.push(ch);
            }
        }
        None
    } else {
        let end = after
            .find(|c: char| c == ',' || c == '}' || c.is_whitespace())
            .unwrap_or(after.len());
        let val = after[..end].trim();
        if val.is_empty() {
            None
        } else {
            Some(val.to_string())
        }
    }
}

pub(crate) fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}
