use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

use crate::{
    app_devtools_dir, build_live_path_env_string, detect_sibling_app_dirs,
    discover_versions_for_probe, escape_json, extract_json_str, get_live_path_dirs,
    is_local_port_open, load_custom_scan_dirs, run_os_service_op, sanitize_segment,
    RUNTIME_PROBES, SERVICE_PROBES,
};

#[derive(Clone)]
pub struct ServiceSettings {
    pub service_id: String,
    pub port: u16,
    pub console_port: u16,
    pub bind_host: String,
    pub username: String,
    pub password: String,
    pub data_dir: String,
    pub charset: String,
    pub max_memory: String,
    pub auth_enabled: bool,
    pub appendonly: bool,
}

pub fn service_workspace_dir(svc_id: &str) -> PathBuf {
    app_devtools_dir().join("services").join(svc_id)
}

fn service_settings_file(svc_id: &str) -> PathBuf {
    service_workspace_dir(svc_id).join("settings.conf")
}

fn service_pid_file(svc_id: &str) -> PathBuf {
    service_workspace_dir(svc_id).join("service.pid")
}

pub fn service_log_file(svc_id: &str) -> PathBuf {
    service_workspace_dir(svc_id).join("service.log")
}

pub fn default_service_port(svc_id: &str) -> u16 {
    SERVICE_PROBES
        .iter()
        .find(|p| p.id == svc_id)
        .map(|p| p.default_port)
        .unwrap_or(8080)
}

pub fn default_console_port(svc_id: &str) -> u16 {
    match svc_id {
        "minio" => 9001,
        "rabbitmq" => 15672,
        "spark" => 8080,
        "hadoop" => 9870,
        "hbase" => 16010,
        _ => 0,
    }
}

pub fn default_service_settings(svc_id: &str) -> ServiceSettings {
    let data_dir = service_workspace_dir(svc_id)
        .join("data")
        .to_string_lossy()
        .to_string();
    let (username, password, charset, max_memory) = match svc_id {
        "mysql" => ("root".into(), String::new(), "utf8mb4".into(), String::new()),
        "pgsql" => ("postgres".into(), "postgres".into(), "UTF8".into(), String::new()),
        "mongodb" => ("admin".into(), String::new(), String::new(), String::new()),
        "redis" => (String::new(), String::new(), String::new(), "512mb".into()),
        "minio" => ("minioadmin".into(), "minioadmin".into(), String::new(), String::new()),
        "rabbitmq" => ("guest".into(), "guest".into(), String::new(), String::new()),
        _ => (String::new(), String::new(), String::new(), String::new()),
    };
    ServiceSettings {
        service_id: svc_id.to_string(),
        port: default_service_port(svc_id),
        console_port: default_console_port(svc_id),
        bind_host: "127.0.0.1".to_string(),
        username,
        password,
        data_dir,
        charset,
        max_memory,
        auth_enabled: false,
        appendonly: svc_id == "redis",
    }
}

pub fn load_service_settings(svc_id: &str) -> ServiceSettings {
    let mut cfg = default_service_settings(svc_id);
    let Ok(raw) = fs::read_to_string(service_settings_file(svc_id)) else {
        return cfg;
    };
    let mut kv: HashMap<String, String> = HashMap::new();
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once('=') {
            kv.insert(k.trim().to_string(), v.to_string());
        }
    }
    if let Some(p) = kv.get("port").and_then(|s| s.trim().parse::<u16>().ok()) {
        if p > 0 {
            cfg.port = p;
        }
    }
    if let Some(cp) = kv.get("console_port").and_then(|s| s.trim().parse::<u16>().ok()) {
        cfg.console_port = cp;
    }
    if let Some(v) = kv.get("bind_host") {
        if !v.trim().is_empty() {
            cfg.bind_host = v.trim().to_string();
        }
    }
    if let Some(v) = kv.get("username") {
        cfg.username = v.clone();
    }
    if let Some(v) = kv.get("password") {
        cfg.password = v.clone();
    }
    if let Some(v) = kv.get("data_dir") {
        if !v.trim().is_empty() {
            cfg.data_dir = v.trim().to_string();
        }
    }
    if let Some(v) = kv.get("charset") {
        cfg.charset = v.trim().to_string();
    }
    if let Some(v) = kv.get("max_memory") {
        cfg.max_memory = v.trim().to_string();
    }
    if let Some(v) = kv.get("auth_enabled") {
        cfg.auth_enabled = v.trim() == "true" || v.trim() == "1";
    }
    if let Some(v) = kv.get("appendonly") {
        cfg.appendonly = v.trim() == "true" || v.trim() == "1";
    }
    cfg
}

pub fn save_service_settings(cfg: &ServiceSettings) -> Result<(), String> {
    let ws = service_workspace_dir(&cfg.service_id);
    fs::create_dir_all(&ws).map_err(|e| format!("创建服务配置目录失败: {e}"))?;
    let content = format!(
        "port={}\nconsole_port={}\nbind_host={}\nusername={}\npassword={}\ndata_dir={}\ncharset={}\nmax_memory={}\nauth_enabled={}\nappendonly={}\n",
        cfg.port,
        cfg.console_port,
        cfg.bind_host.replace('\n', ""),
        cfg.username.replace('\n', ""),
        cfg.password.replace('\n', ""),
        cfg.data_dir.replace('\n', ""),
        cfg.charset.replace('\n', ""),
        cfg.max_memory.replace('\n', ""),
        cfg.auth_enabled,
        cfg.appendonly,
    );
    fs::write(service_settings_file(&cfg.service_id), content)
        .map_err(|e| format!("写入服务配置失败: {e}"))
}

pub fn native_config_path(cfg: &ServiceSettings) -> PathBuf {
    let ws = service_workspace_dir(&cfg.service_id);
    match cfg.service_id.as_str() {
        "mysql" => ws.join("my.ini"),
        "redis" => ws.join("redis.conf"),
        "mongodb" => ws.join("mongod.conf"),
        "pgsql" => {
            let pg_conf = PathBuf::from(&cfg.data_dir).join("postgresql.conf");
            if pg_conf.is_file() {
                pg_conf
            } else {
                ws.join("postgresql.conf")
            }
        }
        "minio" => ws.join("minio.env"),
        _ => ws.join("service.conf"),
    }
}

fn forward_slashes(p: &str) -> String {
    p.replace('\\', "/")
}

fn is_msys_redis(home_or_bin: Option<&Path>) -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }
    let Some(dir) = home_or_bin else {
        return false;
    };
    dir.join("msys-2.0.dll").is_file()
        || dir.join("cygwin1.dll").is_file()
        || dir.join("bin").join("msys-2.0.dll").is_file()
}

fn to_cygdrive_path(win_path: &str) -> String {
    let norm = win_path.replace('\\', "/");
    let bytes = norm.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        let rest = norm[2..].trim_start_matches('/');
        format!("/cygdrive/{}/{}", drive, rest)
    } else {
        norm
    }
}

fn resolve_java_home() -> Option<PathBuf> {
    if let Some(jbin) = find_primary_service_bin("java") {
        if jbin.home_dir.is_dir() {
            return Some(jbin.home_dir);
        }
    }
    if let Ok(jh) = std::env::var("JAVA_HOME") {
        let p = PathBuf::from(jh.trim());
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

fn build_service_path_env(extra_dirs: &[&Path]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for d in extra_dirs {
        let s = d.to_string_lossy().to_string();
        if !s.is_empty() {
            parts.push(s);
        }
    }
    let live = build_live_path_env_string(&get_live_path_dirs());
    if !live.is_empty() {
        parts.push(live);
    }
    let sep = if cfg!(target_os = "windows") { ";" } else { ":" };
    parts.join(sep)
}

pub fn render_default_native_config(cfg: &ServiceSettings, home_dir: Option<&Path>) -> String {
    let base_str = home_dir
        .map(|p| forward_slashes(&p.to_string_lossy()))
        .unwrap_or_default();
    let data_str = forward_slashes(&cfg.data_dir);
    match cfg.service_id.as_str() {
        "mysql" => {
            let mut s = String::from("[mysqld]\n");
            s.push_str(&format!("port={}\n", cfg.port));
            s.push_str(&format!("bind-address={}\n", cfg.bind_host));
            if !base_str.is_empty() {
                s.push_str(&format!("basedir={}\n", base_str));
            }
            s.push_str(&format!("datadir={}\n", data_str));
            s.push_str(&format!(
                "character-set-server={}\n",
                if cfg.charset.is_empty() { "utf8mb4" } else { &cfg.charset }
            ));
            s.push_str("max_connections=200\n\n");
            s.push_str("[client]\n");
            s.push_str(&format!("port={}\n", cfg.port));
            s.push_str(&format!(
                "default-character-set={}\n",
                if cfg.charset.is_empty() { "utf8mb4" } else { &cfg.charset }
            ));
            s
        }
        "redis" => {
            let redis_dir_val = if is_msys_redis(home_dir) {
                to_cygdrive_path(&cfg.data_dir)
            } else {
                data_str
            };
            let mut s = String::new();
            s.push_str(&format!("bind {}\n", cfg.bind_host));
            s.push_str(&format!("port {}\n", cfg.port));
            s.push_str("protected-mode yes\n");
            s.push_str(&format!("dir \"{}\"\n", redis_dir_val));
            if !cfg.password.is_empty() {
                s.push_str(&format!("requirepass \"{}\"\n", cfg.password.replace('"', "\\\"")));
            }
            if !cfg.max_memory.is_empty() {
                s.push_str(&format!("maxmemory {}\n", cfg.max_memory));
                s.push_str("maxmemory-policy allkeys-lru\n");
            }
            s.push_str(&format!(
                "appendonly {}\n",
                if cfg.appendonly { "yes" } else { "no" }
            ));
            s
        }
        "mongodb" => {
            let auth = if cfg.auth_enabled { "enabled" } else { "disabled" };
            // Omit systemLog.path so mongod logs cleanly to stdout/stderr -> service.log without Windows file-lock conflicts
            format!(
                "storage:\n  dbPath: \"{}\"\nnet:\n  port: {}\n  bindIp: {}\nsecurity:\n  authorization: {}\n",
                data_str, cfg.port, cfg.bind_host, auth
            )
        }
        "pgsql" => {
            format!(
                "# PostgreSQL 运行参数（初始化数据目录后自动同步至 PGDATA/postgresql.conf）\nlisten_addresses = '{}'\nport = {}\nmax_connections = 100\nshared_buffers = 128MB\n",
                cfg.bind_host, cfg.port
            )
        }
        "minio" => {
            format!(
                "MINIO_ROOT_USER={}\nMINIO_ROOT_PASSWORD={}\nMINIO_ADDRESS={}:{}\nMINIO_CONSOLE_ADDRESS={}:{}\nMINIO_DATA_DIR={}\n",
                if cfg.username.is_empty() { "minioadmin" } else { &cfg.username },
                if cfg.password.is_empty() { "minioadmin" } else { &cfg.password },
                cfg.bind_host,
                cfg.port,
                cfg.bind_host,
                if cfg.console_port == 0 { 9001 } else { cfg.console_port },
                cfg.data_dir
            )
        }
        _ => {
            format!(
                "# {} 服务配置\nport={}\nconsole_port={}\nbind_host={}\ndata_dir={}\n",
                cfg.service_id, cfg.port, cfg.console_port, cfg.bind_host, cfg.data_dir
            )
        }
    }
}

pub fn write_generated_native_config(cfg: &ServiceSettings, home_dir: Option<&Path>) -> Result<PathBuf, String> {
    let ws = service_workspace_dir(&cfg.service_id);
    fs::create_dir_all(&ws).map_err(|e| format!("创建配置目录失败: {e}"))?;
    let path = native_config_path(cfg);

    // For initialized PostgreSQL, patch port & listen_addresses in-place instead of clobbering full postgresql.conf
    if cfg.service_id == "pgsql" && path.is_file() && path.parent() == Some(Path::new(&cfg.data_dir)) {
        if let Ok(existing) = fs::read_to_string(&path) {
            let mut out = Vec::new();
            let mut saw_port = false;
            let mut saw_listen = false;
            for line in existing.lines() {
                let t = line.trim_start();
                if t.starts_with("port ") || t.starts_with("port=") {
                    out.push(format!("port = {}", cfg.port));
                    saw_port = true;
                } else if t.starts_with("listen_addresses ") || t.starts_with("listen_addresses=") {
                    out.push(format!("listen_addresses = '{}'", cfg.bind_host));
                    saw_listen = true;
                } else {
                    out.push(line.to_string());
                }
            }
            if !saw_port {
                out.push(format!("port = {}", cfg.port));
            }
            if !saw_listen {
                out.push(format!("listen_addresses = '{}'", cfg.bind_host));
            }
            fs::write(&path, out.join("\n") + "\n")
                .map_err(|e| format!("更新 postgresql.conf 失败: {e}"))?;
            return Ok(path);
        }
    }

    let content = render_default_native_config(cfg, home_dir);
    if let Some(p) = path.parent() {
        let _ = fs::create_dir_all(p);
    }
    fs::write(&path, content).map_err(|e| format!("写入原生配置文件失败: {e}"))?;
    Ok(path)
}

struct PrimaryServiceBin {
    version: String,
    bin_path: PathBuf,
    bin_dir: PathBuf,
    home_dir: PathBuf,
}

fn find_primary_service_bin(svc_id: &str) -> Option<PrimaryServiceBin> {
    let probe = RUNTIME_PROBES.iter().find(|r| r.id == svc_id)?;
    let path_dirs = get_live_path_dirs();
    let live_path_env = build_live_path_env_string(&path_dirs);
    let custom_dirs = load_custom_scan_dirs();
    let sibling_dirs = detect_sibling_app_dirs(&path_dirs);
    let discovered = discover_versions_for_probe(
        probe,
        &path_dirs,
        &live_path_env,
        &custom_dirs,
        &sibling_dirs,
    );
    let primary = discovered
        .iter()
        .find(|d| d.active_in_path)
        .or_else(|| discovered.first())?;
    Some(PrimaryServiceBin {
        version: primary.version.clone(),
        bin_path: primary.bin_path.clone(),
        bin_dir: primary.bin_dir.clone(),
        home_dir: primary.home_dir.clone(),
    })
}

fn find_tool_in_service(bin: &PrimaryServiceBin, names: &[&str]) -> Option<PathBuf> {
    let dirs = [
        bin.bin_dir.clone(),
        bin.home_dir.join("bin"),
        bin.home_dir.join("sbin"),
        bin.home_dir.clone(),
    ];
    for d in &dirs {
        if let Some(found) = find_tool_in_bin_dir(d, names) {
            return Some(found);
        }
    }
    None
}

fn last_non_empty_log_hint(svc_id: &str) -> String {
    let tail = read_log_tail(svc_id, 12);
    let lines: Vec<&str> = tail
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with("[DevTools]"))
        .collect();
    if lines.is_empty() {
        String::new()
    } else {
        let pick = lines[lines.len().saturating_sub(2)..].join(" | ");
        format!("（日志：{}）", pick.chars().take(180).collect::<String>())
    }
}

fn find_tool_in_bin_dir(bin_dir: &Path, names: &[&str]) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(target_os = "windows") {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for name in names {
        for ext in exts {
            let p = bin_dir.join(format!("{name}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn read_managed_pid(svc_id: &str) -> Option<u32> {
    let raw = fs::read_to_string(service_pid_file(svc_id)).ok()?;
    raw.trim().parse::<u32>().ok()
}

fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("tasklist");
        cmd.args(["/FI", &format!("PID eq {pid}"), "/NH"]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd.output() {
            let s = String::from_utf8_lossy(&out.stdout);
            return s.contains(&pid.to_string());
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map(|st| st.success())
            .unwrap_or(false)
    }
}

fn kill_pid_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.output();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).output();
        thread::sleep(Duration::from_millis(500));
        if is_pid_alive(pid) {
            let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).output();
        }
    }
}

fn append_log_line(svc_id: &str, msg: &str) {
    let path = service_log_file(svc_id);
    if let Some(p) = path.parent() {
        let _ = fs::create_dir_all(p);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        use std::io::Write;
        let _ = writeln!(f, "[DevTools] {}", msg);
    }
}

fn read_log_tail(svc_id: &str, max_lines: usize) -> String {
    let Ok(raw) = fs::read_to_string(service_log_file(svc_id)) else {
        return String::new();
    };
    let lines: Vec<&str> = raw.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

fn is_data_dir_initialized(cfg: &ServiceSettings) -> bool {
    let dir = Path::new(&cfg.data_dir);
    if !dir.is_dir() {
        return false;
    }
    match cfg.service_id.as_str() {
        "mysql" => dir.join("mysql").is_dir() || dir.join("mysql.ibd").is_file(),
        "pgsql" => dir.join("PG_VERSION").is_file(),
        _ => fs::read_dir(dir).map(|mut it| it.next().is_some()).unwrap_or(false),
    }
}

fn init_service_data_internal(cfg: &ServiceSettings, bin: &PrimaryServiceBin) -> Result<String, String> {
    let data_dir = PathBuf::from(&cfg.data_dir);
    fs::create_dir_all(&data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;

    match cfg.service_id.as_str() {
        "mysql" => {
            if is_data_dir_initialized(cfg) {
                return Ok("MySQL 数据目录已初始化，跳过重复初始化".to_string());
            }
            let mysqld = find_tool_in_bin_dir(&bin.bin_dir, &["mysqld"])
                .ok_or_else(|| "当前 MySQL 版本目录中未找到 mysqld 可执行文件".to_string())?;
            append_log_line(
                "mysql",
                &format!("初始化 MySQL 数据目录: {}", data_dir.display()),
            );
            let mut cmd = Command::new(&mysqld);
            cmd.args([
                "--initialize-insecure",
                &format!("--basedir={}", forward_slashes(&bin.home_dir.to_string_lossy())),
                &format!("--datadir={}", forward_slashes(&data_dir.to_string_lossy())),
            ]);
            #[cfg(target_os = "windows")]
            {
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let out = cmd.output().map_err(|e| format!("执行 mysqld 初始化失败: {e}"))?;
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if !stderr.is_empty() {
                append_log_line("mysql", &stderr);
            }
            if !out.status.success() {
                return Err(format!("MySQL 初始化失败: {}", stderr));
            }
            Ok("MySQL 数据目录初始化成功（初始 root 密码为空，启动后自动应用已设置的密码）".to_string())
        }
        "pgsql" => {
            if is_data_dir_initialized(cfg) {
                return Ok("PostgreSQL 数据目录已初始化，跳过重复初始化".to_string());
            }
            let initdb = find_tool_in_bin_dir(&bin.bin_dir, &["initdb"])
                .ok_or_else(|| "当前 PostgreSQL 版本目录中未找到 initdb 可执行文件".to_string())?;
            let user = if cfg.username.is_empty() { "postgres" } else { &cfg.username };
            let mut cmd = Command::new(&initdb);
            cmd.args(["-D", &cfg.data_dir, "-U", user, "--encoding=UTF8"]);
            let pw_tmp = service_workspace_dir("pgsql").join(".init_pw.tmp");
            if !cfg.password.is_empty() {
                let _ = fs::create_dir_all(service_workspace_dir("pgsql"));
                let _ = fs::write(&pw_tmp, &cfg.password);
                cmd.args(["--auth=scram-sha-256", &format!("--pwfile={}", pw_tmp.display())]);
            } else {
                cmd.args(["--auth=trust"]);
            }
            #[cfg(target_os = "windows")]
            {
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let out = cmd.output().map_err(|e| format!("执行 initdb 失败: {e}"))?;
            let _ = fs::remove_file(&pw_tmp);
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            append_log_line("pgsql", combined.trim());
            if !out.status.success() {
                return Err(format!("PostgreSQL 初始化失败: {}", combined.trim()));
            }
            let _ = write_generated_native_config(cfg, Some(&bin.home_dir));
            Ok("PostgreSQL 数据目录初始化成功".to_string())
        }
        _ => Ok(format!("已准备数据目录: {}", data_dir.display())),
    }
}

fn wait_for_port(port: u16, want_open: bool, timeout_ms: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    while Instant::now() < deadline {
        if is_local_port_open(port) == want_open {
            return true;
        }
        thread::sleep(Duration::from_millis(160));
    }
    is_local_port_open(port) == want_open
}

enum StartWaitResult {
    Ready,
    ExitedEarly,
    TimeoutStillAlive,
}

fn wait_child_for_port(child: &mut std::process::Child, port: u16, timeout_ms: u64) -> StartWaitResult {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    while Instant::now() < deadline {
        if is_local_port_open(port) {
            return StartWaitResult::Ready;
        }
        if let Ok(Some(_)) = child.try_wait() {
            return StartWaitResult::ExitedEarly;
        }
        thread::sleep(Duration::from_millis(160));
    }
    if is_local_port_open(port) {
        return StartWaitResult::Ready;
    }
    if let Ok(Some(_)) = child.try_wait() {
        StartWaitResult::ExitedEarly
    } else {
        StartWaitResult::TimeoutStillAlive
    }
}

fn apply_mysql_root_password_live(
    bin: &PrimaryServiceBin,
    port: u16,
    old_pwd: &str,
    new_pwd: &str,
) -> Result<(), String> {
    let mysql_cli = find_tool_in_bin_dir(&bin.bin_dir, &["mysql"])
        .ok_or_else(|| "未找到 mysql 客户端可执行文件".to_string())?;
    let escaped_new = new_pwd.replace('\\', "\\\\").replace('\'', "\\'");
    let sql = format!(
        "ALTER USER 'root'@'localhost' IDENTIFIED BY '{}'; FLUSH PRIVILEGES;",
        escaped_new
    );

    let try_connect = |pwd: &str| -> Result<(), String> {
        let mut cmd = Command::new(&mysql_cli);
        cmd.args([
            "-h",
            "127.0.0.1",
            "-P",
            &port.to_string(),
            "-u",
            "root",
            "-e",
            &sql,
        ]);
        if !pwd.is_empty() {
            cmd.env("MYSQL_PWD", pwd);
        }
        #[cfg(target_os = "windows")]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let out = cmd.output().map_err(|e| format!("执行 mysql 客户端失败: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    };

    if try_connect(old_pwd).is_ok() {
        return Ok(());
    }
    if !old_pwd.is_empty() && try_connect("").is_ok() {
        return Ok(());
    }
    Err("使用旧密码及空密码连接 MySQL 均失败，请确认当前旧密码是否正确".to_string())
}

fn start_managed_service(cfg: &ServiceSettings) -> Result<String, String> {
    if is_local_port_open(cfg.port) {
        return Ok(format!("{} 已在端口 {} 运行中", cfg.service_id, cfg.port));
    }

    let Some(bin) = find_primary_service_bin(&cfg.service_id) else {
        // Fallback to OS service if user has a system service installed outside PATH
        if let Some(probe) = SERVICE_PROBES.iter().find(|p| p.id == cfg.service_id) {
            for svc_name in probe.service_names {
                if let Ok(msg) = run_os_service_op(svc_name, "start") {
                    return Ok(if msg.is_empty() {
                        format!("已通过系统服务启动 {}", svc_name)
                    } else {
                        msg
                    });
                }
            }
        }
        return Err(format!(
            "本机未找到 {} 可执行文件，请先在「版本管理」中下载安装",
            cfg.service_id
        ));
    };

    let data_dir = PathBuf::from(&cfg.data_dir);
    fs::create_dir_all(&data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let ws = service_workspace_dir(&cfg.service_id);
    fs::create_dir_all(&ws).map_err(|e| format!("创建服务目录失败: {e}"))?;

    let mut freshly_initialized = false;
    if matches!(cfg.service_id.as_str(), "mysql" | "pgsql") && !is_data_dir_initialized(cfg) {
        init_service_data_internal(cfg, &bin)?;
        freshly_initialized = true;
    }

    let conf_path = write_generated_native_config(cfg, Some(&bin.home_dir))?;
    let log_path = service_log_file(&cfg.service_id);
    let open_log = || -> Result<fs::File, String> {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| format!("打开日志文件失败: {e}"))
    };

    match cfg.service_id.as_str() {
        "mysql" => {
            let mysqld = find_tool_in_service(&bin, &["mysqld"])
                .ok_or_else(|| "当前 MySQL 版本目录中未找到 mysqld 可执行文件（可能仅安装了客户端）".to_string())?;
            append_log_line(
                "mysql",
                &format!("启动 MySQL ({}) 端口 {}", bin.version, cfg.port),
            );
            let out_f = open_log()?;
            let err_f = out_f.try_clone().map_err(|e| e.to_string())?;
            let mut cmd = Command::new(&mysqld);
            cmd.current_dir(&bin.bin_dir)
                .env("PATH", build_service_path_env(&[&bin.bin_dir]))
                .arg(format!("--defaults-file={}", conf_path.display()))
                .stdin(Stdio::null())
                .stdout(Stdio::from(out_f))
                .stderr(Stdio::from(err_f));
            #[cfg(target_os = "windows")]
            {
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let mut child = cmd.spawn().map_err(|e| format!("启动 mysqld 失败: {e}"))?;
            let _ = fs::write(service_pid_file("mysql"), child.id().to_string());

            match wait_child_for_port(&mut child, cfg.port, 10000) {
                StartWaitResult::Ready => {
                    if freshly_initialized && !cfg.password.is_empty() {
                        let _ = apply_mysql_root_password_live(&bin, cfg.port, "", &cfg.password);
                    }
                    Ok(format!("MySQL {} 已在端口 {} 启动", bin.version, cfg.port))
                }
                StartWaitResult::ExitedEarly => {
                    let _ = fs::remove_file(service_pid_file("mysql"));
                    let hint = last_non_empty_log_hint("mysql");
                    Err(format!("MySQL 进程异常退出，请查看「运行日志」{}", hint))
                }
                StartWaitResult::TimeoutStillAlive => {
                    let hint = last_non_empty_log_hint("mysql");
                    Err(format!("MySQL 端口暂未就绪，请稍候或查看「运行日志」{}", hint))
                }
            }
        }
        "pgsql" => {
            let pg_ctl = find_tool_in_service(&bin, &["pg_ctl"])
                .ok_or_else(|| "未找到 pg_ctl 可执行文件".to_string())?;
            append_log_line(
                "pgsql",
                &format!("启动 PostgreSQL ({}) 端口 {}", bin.version, cfg.port),
            );
            let mut cmd = Command::new(&pg_ctl);
            cmd.current_dir(&bin.bin_dir)
                .env("PATH", build_service_path_env(&[&bin.bin_dir]))
                .args([
                    "-D",
                    &cfg.data_dir,
                    "-l",
                    &log_path.to_string_lossy(),
                    "start",
                ]);
            #[cfg(target_os = "windows")]
            {
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let out = cmd.output().map_err(|e| format!("执行 pg_ctl start 失败: {e}"))?;
            if !out.status.success() {
                let combined = format!(
                    "{} {}",
                    String::from_utf8_lossy(&out.stdout).trim(),
                    String::from_utf8_lossy(&out.stderr).trim()
                );
                append_log_line("pgsql", combined.trim());
                return Err(format!("启动 PostgreSQL 失败: {}", combined.trim()));
            }
            if wait_for_port(cfg.port, true, 6000) {
                Ok(format!("PostgreSQL {} 已在端口 {} 启动", bin.version, cfg.port))
            } else {
                let hint = last_non_empty_log_hint("pgsql");
                Err(format!("PostgreSQL 端口暂未就绪，请查看运行日志{}", hint))
            }
        }
        "redis" => {
            let redis_bin = find_tool_in_service(&bin, &["redis-server"])
                .ok_or_else(|| "未找到 redis-server 可执行文件".to_string())?;
            let use_msys = is_msys_redis(Some(&bin.bin_dir)) || is_msys_redis(Some(&bin.home_dir));
            let conf_arg = if use_msys {
                to_cygdrive_path(&conf_path.to_string_lossy())
            } else {
                conf_path.to_string_lossy().to_string()
            };
            append_log_line(
                "redis",
                &format!("启动 Redis ({}) 端口 {}", bin.version, cfg.port),
            );
            let out_f = open_log()?;
            let err_f = out_f.try_clone().map_err(|e| e.to_string())?;
            let mut cmd = Command::new(&redis_bin);
            cmd.current_dir(&bin.bin_dir)
                .env("PATH", build_service_path_env(&[&bin.bin_dir]))
                .arg(&conf_arg)
                .stdin(Stdio::null())
                .stdout(Stdio::from(out_f))
                .stderr(Stdio::from(err_f));
            #[cfg(target_os = "windows")]
            {
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let mut child = cmd.spawn().map_err(|e| format!("启动 redis-server 失败: {e}"))?;
            let _ = fs::write(service_pid_file("redis"), child.id().to_string());
            match wait_child_for_port(&mut child, cfg.port, 5000) {
                StartWaitResult::Ready => {
                    Ok(format!("Redis {} 已在端口 {} 启动", bin.version, cfg.port))
                }
                StartWaitResult::ExitedEarly => {
                    let _ = fs::remove_file(service_pid_file("redis"));
                    let hint = last_non_empty_log_hint("redis");
                    Err(format!("Redis 启动失败并退出，请查看运行日志{}", hint))
                }
                StartWaitResult::TimeoutStillAlive => {
                    let hint = last_non_empty_log_hint("redis");
                    Err(format!("Redis 端口暂未响应，请查看运行日志{}", hint))
                }
            }
        }
        "mongodb" => {
            let mongod = find_tool_in_service(&bin, &["mongod"])
                .ok_or_else(|| "未找到 mongod 可执行文件".to_string())?;
            append_log_line(
                "mongodb",
                &format!("启动 MongoDB ({}) 端口 {}", bin.version, cfg.port),
            );
            let out_f = open_log()?;
            let err_f = out_f.try_clone().map_err(|e| e.to_string())?;
            let mut cmd = Command::new(&mongod);
            cmd.current_dir(&bin.bin_dir)
                .env("PATH", build_service_path_env(&[&bin.bin_dir]))
                .args(["--config", &conf_path.to_string_lossy()])
                .stdin(Stdio::null())
                .stdout(Stdio::from(out_f))
                .stderr(Stdio::from(err_f));
            #[cfg(target_os = "windows")]
            {
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let mut child = cmd.spawn().map_err(|e| format!("启动 mongod 失败: {e}"))?;
            let _ = fs::write(service_pid_file("mongodb"), child.id().to_string());
            match wait_child_for_port(&mut child, cfg.port, 7000) {
                StartWaitResult::Ready => {
                    Ok(format!("MongoDB {} 已在端口 {} 启动", bin.version, cfg.port))
                }
                StartWaitResult::ExitedEarly => {
                    let _ = fs::remove_file(service_pid_file("mongodb"));
                    let hint = last_non_empty_log_hint("mongodb");
                    Err(format!("MongoDB 启动失败并退出，请查看运行日志{}", hint))
                }
                StartWaitResult::TimeoutStillAlive => {
                    let hint = last_non_empty_log_hint("mongodb");
                    Err(format!("MongoDB 进程已启动但端口未就绪，请查看运行日志{}", hint))
                }
            }
        }
        "minio" => {
            let minio_bin = find_tool_in_service(&bin, &["minio"])
                .unwrap_or_else(|| bin.bin_path.clone());
            let cport = if cfg.console_port == 0 { 9001 } else { cfg.console_port };
            let root_user = if cfg.username.trim().len() >= 3 {
                cfg.username.trim()
            } else {
                "minioadmin"
            };
            let root_pass = if cfg.password.trim().len() >= 8 {
                cfg.password.trim()
            } else {
                "minioadmin"
            };
            append_log_line(
                "minio",
                &format!("启动 MinIO API :{} / Console :{}", cfg.port, cport),
            );
            let out_f = open_log()?;
            let err_f = out_f.try_clone().map_err(|e| e.to_string())?;
            let mut cmd = Command::new(&minio_bin);
            cmd.current_dir(&bin.bin_dir)
                .args([
                    "server",
                    &cfg.data_dir,
                    "--address",
                    &format!("{}:{}", cfg.bind_host, cfg.port),
                    "--console-address",
                    &format!("{}:{}", cfg.bind_host, cport),
                ])
                .env("MINIO_ROOT_USER", root_user)
                .env("MINIO_ROOT_PASSWORD", root_pass)
                .stdin(Stdio::null())
                .stdout(Stdio::from(out_f))
                .stderr(Stdio::from(err_f));
            #[cfg(target_os = "windows")]
            {
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let mut child = cmd.spawn().map_err(|e| format!("启动 MinIO 失败: {e}"))?;
            let _ = fs::write(service_pid_file("minio"), child.id().to_string());
            match wait_child_for_port(&mut child, cfg.port, 5000) {
                StartWaitResult::Ready => {
                    Ok(format!("MinIO 已启动（API :{} / Console :{}）", cfg.port, cport))
                }
                StartWaitResult::ExitedEarly => {
                    let _ = fs::remove_file(service_pid_file("minio"));
                    let hint = last_non_empty_log_hint("minio");
                    Err(format!("MinIO 启动失败，请查看运行日志{}", hint))
                }
                StartWaitResult::TimeoutStillAlive => {
                    let hint = last_non_empty_log_hint("minio");
                    Err(format!("MinIO 端口暂未就绪，请查看运行日志{}", hint))
                }
            }
        }
        "rabbitmq" => {
            if let Some(rmq) = find_tool_in_service(&bin, &["rabbitmq-server"]) {
                append_log_line("rabbitmq", &format!("启动 RabbitMQ 端口 {}", cfg.port));
                let out_f = open_log()?;
                let err_f = out_f.try_clone().map_err(|e| e.to_string())?;
                let mut cmd = if cfg!(target_os = "windows") {
                    let mut c = Command::new("cmd");
                    c.args(["/C", &rmq.to_string_lossy()]);
                    c
                } else {
                    Command::new(&rmq)
                };
                cmd.current_dir(&bin.home_dir)
                    .env("PATH", build_service_path_env(&[&bin.bin_dir]))
                    .env("RABBITMQ_NODE_PORT", cfg.port.to_string())
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(out_f))
                    .stderr(Stdio::from(err_f));
                #[cfg(target_os = "windows")]
                {
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let mut child = cmd.spawn().map_err(|e| format!("启动 RabbitMQ 失败: {e}"))?;
                let _ = fs::write(service_pid_file("rabbitmq"), child.id().to_string());
                match wait_child_for_port(&mut child, cfg.port, 8000) {
                    StartWaitResult::Ready => return Ok(format!("RabbitMQ 已在端口 {} 启动", cfg.port)),
                    StartWaitResult::ExitedEarly => {
                        let _ = fs::remove_file(service_pid_file("rabbitmq"));
                        let hint = last_non_empty_log_hint("rabbitmq");
                        return Err(format!("RabbitMQ 启动失败（请确认已安装 Erlang 环境）{}", hint));
                    }
                    StartWaitResult::TimeoutStillAlive => {
                        return Ok("RabbitMQ 正在初始化启动中，请稍候刷新状态或查看运行日志".to_string());
                    }
                }
            }
            if let Some(probe) = SERVICE_PROBES.iter().find(|p| p.id == "rabbitmq") {
                for name in probe.service_names {
                    if let Ok(msg) = run_os_service_op(name, "start") {
                        return Ok(msg);
                    }
                }
            }
            Err("未找到 RabbitMQ 启动程序（rabbitmq-server），请确认已安装完整 RabbitMQ 与 Erlang 环境".to_string())
        }
        "spark" => {
            if let Some(spark_cls) = find_tool_in_service(&bin, &["spark-class", "spark-class2"]) {
                let Some(java_home) = resolve_java_home() else {
                    return Err("启动 Spark 需要 Java 环境，请先在「Java」中安装并启用一个 JDK 版本".to_string());
                };
                let java_bin = java_home.join("bin");
                let web_port = if cfg.console_port > 0 { cfg.console_port } else { cfg.port };
                append_log_line("spark", &format!("启动 Spark Master Web UI :{} (JAVA_HOME={})", web_port, java_home.display()));
                let out_f = open_log()?;
                let err_f = out_f.try_clone().map_err(|e| e.to_string())?;
                let mut cmd = if cfg!(target_os = "windows") {
                    let mut c = Command::new("cmd");
                    c.args([
                        "/C",
                        &spark_cls.to_string_lossy(),
                        "org.apache.spark.deploy.master.Master",
                        "--host",
                        &cfg.bind_host,
                        "--webui-port",
                        &web_port.to_string(),
                    ]);
                    c
                } else {
                    let mut c = Command::new(&spark_cls);
                    c.args([
                        "org.apache.spark.deploy.master.Master",
                        "--host",
                        &cfg.bind_host,
                        "--webui-port",
                        &web_port.to_string(),
                    ]);
                    c
                };
                cmd.current_dir(&bin.home_dir)
                    .env("JAVA_HOME", &java_home)
                    .env("SPARK_HOME", &bin.home_dir)
                    .env("PATH", build_service_path_env(&[&java_bin, &bin.bin_dir]))
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(out_f))
                    .stderr(Stdio::from(err_f));
                #[cfg(target_os = "windows")]
                {
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let mut child = cmd.spawn().map_err(|e| format!("启动 Spark Master 失败: {e}"))?;
                let _ = fs::write(service_pid_file("spark"), child.id().to_string());
                match wait_child_for_port(&mut child, web_port, 8000) {
                    StartWaitResult::Ready => return Ok(format!("Spark Master 已在端口 {} 启动", web_port)),
                    StartWaitResult::ExitedEarly => {
                        let _ = fs::remove_file(service_pid_file("spark"));
                        let hint = last_non_empty_log_hint("spark");
                        return Err(format!("Spark Master 启动失败并退出{}", hint));
                    }
                    StartWaitResult::TimeoutStillAlive => {
                        return Ok("Spark Master 正在初始化 JVM，请稍候刷新状态或查看运行日志".to_string());
                    }
                }
            }
            Err("未找到 Spark 启动脚本（bin/spark-class），请先在「版本管理」中下载安装".to_string())
        }
        "hbase" => {
            if let Some(hbase_bin) = find_tool_in_service(&bin, &["hbase"]) {
                let Some(java_home) = resolve_java_home() else {
                    return Err("启动 HBase 需要 Java 环境，请先在「Java」中安装并启用 JDK 8/11/17".to_string());
                };
                let java_bin = java_home.join("bin");
                append_log_line("hbase", &format!("启动 HBase Master (JAVA_HOME={})", java_home.display()));
                let out_f = open_log()?;
                let err_f = out_f.try_clone().map_err(|e| e.to_string())?;
                let mut cmd = if cfg!(target_os = "windows") {
                    let mut c = Command::new("cmd");
                    c.args(["/C", &hbase_bin.to_string_lossy(), "master", "start"]);
                    c
                } else {
                    let mut c = Command::new(&hbase_bin);
                    c.args(["master", "start"]);
                    c
                };
                cmd.current_dir(&bin.home_dir)
                    .env("JAVA_HOME", &java_home)
                    .env("HBASE_HOME", &bin.home_dir)
                    .env("PATH", build_service_path_env(&[&java_bin, &bin.bin_dir]))
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(out_f))
                    .stderr(Stdio::from(err_f));
                #[cfg(target_os = "windows")]
                {
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let mut child = cmd.spawn().map_err(|e| format!("启动 HBase 失败: {e}"))?;
                let _ = fs::write(service_pid_file("hbase"), child.id().to_string());
                match wait_child_for_port(&mut child, cfg.port, 8000) {
                    StartWaitResult::Ready => return Ok(format!("HBase Master 已在端口 {} 启动", cfg.port)),
                    StartWaitResult::ExitedEarly => {
                        let _ = fs::remove_file(service_pid_file("hbase"));
                        let hint = last_non_empty_log_hint("hbase");
                        return Err(format!("HBase Master 启动失败并退出{}", hint));
                    }
                    StartWaitResult::TimeoutStillAlive => {
                        return Ok("HBase Master 正在启动中，请稍候刷新状态或查看运行日志".to_string());
                    }
                }
            }
            Err("未找到 HBase 启动程序（bin/hbase），请先在「版本管理」中下载安装".to_string())
        }
        "hadoop" => {
            if let Some(hdfs_bin) = find_tool_in_service(&bin, &["hdfs", "hadoop"]) {
                let Some(java_home) = resolve_java_home() else {
                    return Err("启动 Hadoop 需要 Java 环境，请先在「Java」中安装并启用 JDK 8/11/17".to_string());
                };
                let java_bin = java_home.join("bin");
                append_log_line("hadoop", &format!("启动 Hadoop NameNode (JAVA_HOME={})", java_home.display()));
                let out_f = open_log()?;
                let err_f = out_f.try_clone().map_err(|e| e.to_string())?;
                let mut cmd = if cfg!(target_os = "windows") {
                    let mut c = Command::new("cmd");
                    c.args(["/C", &hdfs_bin.to_string_lossy(), "namenode"]);
                    c
                } else {
                    let mut c = Command::new(&hdfs_bin);
                    c.arg("namenode");
                    c
                };
                cmd.current_dir(&bin.home_dir)
                    .env("JAVA_HOME", &java_home)
                    .env("HADOOP_HOME", &bin.home_dir)
                    .env("PATH", build_service_path_env(&[&java_bin, &bin.bin_dir]))
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(out_f))
                    .stderr(Stdio::from(err_f));
                #[cfg(target_os = "windows")]
                {
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let mut child = cmd.spawn().map_err(|e| format!("启动 Hadoop NameNode 失败: {e}"))?;
                let _ = fs::write(service_pid_file("hadoop"), child.id().to_string());
                match wait_child_for_port(&mut child, cfg.port, 8000) {
                    StartWaitResult::Ready => return Ok(format!("Hadoop NameNode 已在端口 {} 启动", cfg.port)),
                    StartWaitResult::ExitedEarly => {
                        let _ = fs::remove_file(service_pid_file("hadoop"));
                        let hint = last_non_empty_log_hint("hadoop");
                        return Err(format!("Hadoop NameNode 启动失败（Windows 需配置 winutils.exe 并先格式化 NameNode）{}", hint));
                    }
                    StartWaitResult::TimeoutStillAlive => {
                        return Ok("Hadoop NameNode 正在启动中，请稍候刷新状态或查看运行日志".to_string());
                    }
                }
            }
            Err("未找到 Hadoop 启动程序（bin/hdfs），请先在「版本管理」中下载安装".to_string())
        }
        _ => Err(format!("暂不支持托管启动 {}", cfg.service_id)),
    }
}

fn stop_managed_service(cfg: &ServiceSettings) -> Result<String, String> {
    let mut stopped_any = false;

    if cfg.service_id == "pgsql" {
        if let Some(bin) = find_primary_service_bin("pgsql") {
            if let Some(pg_ctl) = find_tool_in_bin_dir(&bin.bin_dir, &["pg_ctl"]) {
                let mut cmd = Command::new(&pg_ctl);
                cmd.args(["-D", &cfg.data_dir, "stop", "-m", "fast"]);
                #[cfg(target_os = "windows")]
                {
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                if let Ok(out) = cmd.output() {
                    if out.status.success() {
                        stopped_any = true;
                        append_log_line("pgsql", "已通过 pg_ctl 停止 PostgreSQL");
                    }
                }
            }
        }
    }

    if let Some(pid) = read_managed_pid(&cfg.service_id) {
        if is_pid_alive(pid) {
            kill_pid_tree(pid);
            stopped_any = true;
            append_log_line(&cfg.service_id, &format!("已停止托管进程 PID {}", pid));
        }
        let _ = fs::remove_file(service_pid_file(&cfg.service_id));
    }

    if stopped_any && wait_for_port(cfg.port, false, 3000) {
        return Ok(format!("{} 已停止", cfg.service_id));
    }

    if !is_local_port_open(cfg.port) {
        return Ok(format!("{} 已停止", cfg.service_id));
    }

    // Still open -> try OS service stop fallback
    if let Some(probe) = SERVICE_PROBES.iter().find(|p| p.id == cfg.service_id) {
        let mut non_missing_err = String::new();
        for name in probe.service_names {
            match run_os_service_op(name, "stop") {
                Ok(msg) => {
                    let _ = wait_for_port(cfg.port, false, 3000);
                    return Ok(if msg.is_empty() {
                        format!("已停止系统服务 {}", name)
                    } else {
                        msg
                    });
                }
                Err(e) if e == "SERVICE_NOT_FOUND" => {}
                Err(e) => non_missing_err = e,
            }
        }
        if !non_missing_err.is_empty() {
            return Err(non_missing_err);
        }
        return Err(format!(
            "端口 {} 由外部进程占用（非本工具启动），可在「端口检测」插件中查看或终止该进程",
            cfg.port
        ));
    }

    Err(format!("未能停止 {}（端口 {} 仍处于占用状态）", cfg.service_id, cfg.port))
}

pub fn handle_control_service_smart(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let svc_id_raw = extract_json_str(&inner_input, "serviceId")
        .or_else(|| extract_json_str(&inner_input, "serviceName"))
        .or_else(|| extract_json_str(raw_json, "serviceId"))
        .or_else(|| extract_json_str(raw_json, "serviceName"))
        .unwrap_or_default();
    let op = extract_json_str(&inner_input, "op")
        .or_else(|| extract_json_str(raw_json, "op"))
        .unwrap_or_else(|| "start".to_string());

    let Some(svc_id) = sanitize_segment(&svc_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少有效的 serviceId 参数\"}}}}",
            escape_json(id)
        );
    };

    let cfg = load_service_settings(&svc_id);
    let res = match op.as_str() {
        "start" => start_managed_service(&cfg),
        "stop" => stop_managed_service(&cfg),
        "restart" => {
            let _ = stop_managed_service(&cfg);
            thread::sleep(Duration::from_millis(450));
            start_managed_service(&cfg)
        }
        _ => Err(format!("不支持的操作: {}", op)),
    };

    match res {
        Ok(msg) => {
            let running = is_local_port_open(cfg.port);
            format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"serviceId\":\"{}\",\"op\":\"{}\",\"running\":{},\"port\":{},\"message\":\"{}\"}}}}",
                escape_json(id),
                escape_json(&svc_id),
                escape_json(&op),
                if running { "true" } else { "false" },
                cfg.port,
                escape_json(&msg)
            )
        }
        Err(e) => format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32000,\"message\":\"{}\"}}}}",
            escape_json(id),
            escape_json(&e)
        ),
    }
}

pub fn handle_get_service_detail(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let svc_id_raw = extract_json_str(&inner_input, "serviceId")
        .or_else(|| extract_json_str(raw_json, "serviceId"))
        .unwrap_or_default();
    let Some(svc_id) = sanitize_segment(&svc_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少 serviceId\"}}}}",
            escape_json(id)
        );
    };

    let cfg = load_service_settings(&svc_id);
    let bin = find_primary_service_bin(&svc_id);
    let running = is_local_port_open(cfg.port);
    let pid = read_managed_pid(&svc_id).filter(|p| is_pid_alive(*p)).unwrap_or(0);
    let initialized = is_data_dir_initialized(&cfg);
    let conf_path = native_config_path(&cfg);
    let config_content = fs::read_to_string(&conf_path)
        .unwrap_or_else(|_| render_default_native_config(&cfg, bin.as_ref().map(|b| b.home_dir.as_path())));
    let log_path = service_log_file(&svc_id);
    let log_tail = read_log_tail(&svc_id, 200);

    let (version, bin_path, home_dir) = match bin {
        Some(b) => (
            b.version,
            b.bin_path.to_string_lossy().to_string(),
            b.home_dir.to_string_lossy().to_string(),
        ),
        None => (String::new(), String::new(), String::new()),
    };

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"serviceId\":\"{}\",\"running\":{},\"pid\":{},\"managedByUs\":{},\"initialized\":{},\"port\":{},\"consolePort\":{},\"bindHost\":\"{}\",\"username\":\"{}\",\"password\":\"{}\",\"dataDir\":\"{}\",\"charset\":\"{}\",\"maxMemory\":\"{}\",\"authEnabled\":{},\"appendonly\":{},\"version\":\"{}\",\"binPath\":\"{}\",\"homeDir\":\"{}\",\"configPath\":\"{}\",\"configContent\":\"{}\",\"logPath\":\"{}\",\"logTail\":\"{}\"}}}}",
        escape_json(id),
        escape_json(&svc_id),
        if running { "true" } else { "false" },
        pid,
        if pid > 0 { "true" } else { "false" },
        if initialized { "true" } else { "false" },
        cfg.port,
        cfg.console_port,
        escape_json(&cfg.bind_host),
        escape_json(&cfg.username),
        escape_json(&cfg.password),
        escape_json(&cfg.data_dir),
        escape_json(&cfg.charset),
        escape_json(&cfg.max_memory),
        if cfg.auth_enabled { "true" } else { "false" },
        if cfg.appendonly { "true" } else { "false" },
        escape_json(&version),
        escape_json(&bin_path),
        escape_json(&home_dir),
        escape_json(&conf_path.to_string_lossy()),
        escape_json(&config_content),
        escape_json(&log_path.to_string_lossy()),
        escape_json(&log_tail),
    )
}

pub fn handle_save_service_config(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let get_field = |k: &str| {
        extract_json_str(&inner_input, k).or_else(|| extract_json_str(raw_json, k))
    };
    let svc_id_raw = get_field("serviceId").unwrap_or_default();
    let Some(svc_id) = sanitize_segment(&svc_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少 serviceId\"}}}}",
            escape_json(id)
        );
    };

    let mut cfg = load_service_settings(&svc_id);
    if let Some(p) = get_field("port").and_then(|s| s.trim().parse::<u16>().ok()) {
        if p > 0 {
            cfg.port = p;
        }
    }
    if let Some(cp) = get_field("consolePort").and_then(|s| s.trim().parse::<u16>().ok()) {
        cfg.console_port = cp;
    }
    if let Some(v) = get_field("bindHost") {
        if !v.trim().is_empty() {
            cfg.bind_host = v.trim().to_string();
        }
    }
    if let Some(v) = get_field("username") {
        cfg.username = v;
    }
    if let Some(v) = get_field("password") {
        cfg.password = v;
    }
    if let Some(v) = get_field("dataDir") {
        if !v.trim().is_empty() {
            cfg.data_dir = v.trim().to_string();
        }
    }
    if let Some(v) = get_field("charset") {
        cfg.charset = v.trim().to_string();
    }
    if let Some(v) = get_field("maxMemory") {
        cfg.max_memory = v.trim().to_string();
    }
    if let Some(v) = get_field("authEnabled") {
        cfg.auth_enabled = v.trim() == "true" || v.trim() == "1";
    }
    if let Some(v) = get_field("appendonly") {
        cfg.appendonly = v.trim() == "true" || v.trim() == "1";
    }

    if let Err(e) = save_service_settings(&cfg) {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"{}\"}}}}",
            escape_json(id),
            escape_json(&e)
        );
    }

    let bin = find_primary_service_bin(&svc_id);
    let _ = write_generated_native_config(&cfg, bin.as_ref().map(|b| b.home_dir.as_path()));

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"serviceId\":\"{}\",\"port\":{},\"message\":\"配置已保存并同步至服务配置文件\"}}}}",
        escape_json(id),
        escape_json(&svc_id),
        cfg.port
    )
}

pub fn handle_save_service_raw_config(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let svc_id_raw = extract_json_str(&inner_input, "serviceId")
        .or_else(|| extract_json_str(raw_json, "serviceId"))
        .unwrap_or_default();
    let content = extract_json_str(&inner_input, "content")
        .or_else(|| extract_json_str(raw_json, "content"))
        .unwrap_or_default();
    let Some(svc_id) = sanitize_segment(&svc_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少 serviceId\"}}}}",
            escape_json(id)
        );
    };

    let cfg = load_service_settings(&svc_id);
    let conf_path = native_config_path(&cfg);
    if let Some(p) = conf_path.parent() {
        let _ = fs::create_dir_all(p);
    }
    if let Err(e) = fs::write(&conf_path, content) {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"写入配置文件失败: {}\"}}}}",
            escape_json(id),
            escape_json(&e.to_string())
        );
    }
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"configPath\":\"{}\",\"message\":\"配置文件已保存，重启服务后生效\"}}}}",
        escape_json(id),
        escape_json(&conf_path.to_string_lossy())
    )
}

pub fn handle_set_service_password(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let get_field = |k: &str| {
        extract_json_str(&inner_input, k).or_else(|| extract_json_str(raw_json, k))
    };
    let svc_id_raw = get_field("serviceId").unwrap_or_default();
    let new_pwd = get_field("newPassword").unwrap_or_default();
    let old_pwd_override = get_field("oldPassword");
    let username_override = get_field("username");

    let Some(svc_id) = sanitize_segment(&svc_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少 serviceId\"}}}}",
            escape_json(id)
        );
    };

    let mut cfg = load_service_settings(&svc_id);
    let old_pwd = old_pwd_override.unwrap_or_else(|| cfg.password.clone());
    if let Some(u) = username_override {
        if !u.trim().is_empty() {
            cfg.username = u.trim().to_string();
        }
    }

    let running = is_local_port_open(cfg.port);
    let bin = find_primary_service_bin(&svc_id);
    let mut live_note = String::new();

    match svc_id.as_str() {
        "mysql" => {
            if running {
                let Some(ref b) = bin else {
                    return format!(
                        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32004,\"message\":\"未找到 mysql 客户端可执行文件，无法在线修改密码\"}}}}",
                        escape_json(id)
                    );
                };
                if let Err(e) = apply_mysql_root_password_live(b, cfg.port, &old_pwd, &new_pwd) {
                    return format!(
                        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"{}\"}}}}",
                        escape_json(id),
                        escape_json(&e)
                    );
                }
                live_note = "MySQL root 密码已在线更新并立即生效".to_string();
            } else {
                live_note = "MySQL root 密码已保存（初始化数据目录或启动服务时生效）".to_string();
            }
        }
        "pgsql" => {
            if running {
                if let Some(ref b) = bin {
                    if let Some(psql) = find_tool_in_bin_dir(&b.bin_dir, &["psql"]) {
                        let user = if cfg.username.is_empty() { "postgres" } else { &cfg.username };
                        let escaped = new_pwd.replace('\'', "''");
                        let sql = format!("ALTER USER \"{}\" WITH PASSWORD '{}';", user, escaped);
                        let mut cmd = Command::new(&psql);
                        cmd.args(["-h", "127.0.0.1", "-p", &cfg.port.to_string(), "-U", user, "-c", &sql]);
                        if !old_pwd.is_empty() {
                            cmd.env("PGPASSWORD", &old_pwd);
                        }
                        #[cfg(target_os = "windows")]
                        {
                            cmd.creation_flags(CREATE_NO_WINDOW);
                        }
                        match cmd.output() {
                            Ok(out) if out.status.success() => {
                                live_note = format!("PostgreSQL 用户 {} 密码已在线更新生效", user);
                            }
                            Ok(out) => {
                                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                                return format!(
                                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"修改 PostgreSQL 密码失败: {}\"}}}}",
                                    escape_json(id),
                                    escape_json(&err)
                                );
                            }
                            Err(e) => {
                                return format!(
                                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"调用 psql 失败: {}\"}}}}",
                                    escape_json(id),
                                    escape_json(&e.to_string())
                                );
                            }
                        }
                    }
                }
            }
            if live_note.is_empty() {
                live_note = "PostgreSQL 密码已保存（初始化或启动后生效）".to_string();
            }
        }
        "redis" => {
            if running {
                if let Some(ref b) = bin {
                    if let Some(cli) = find_tool_in_bin_dir(&b.bin_dir, &["redis-cli"]) {
                        let mut cmd = Command::new(&cli);
                        cmd.args(["-h", "127.0.0.1", "-p", &cfg.port.to_string()]);
                        if !old_pwd.is_empty() {
                            cmd.args(["-a", &old_pwd]);
                        }
                        cmd.args(["CONFIG", "SET", "requirepass", &new_pwd]);
                        #[cfg(target_os = "windows")]
                        {
                            cmd.creation_flags(CREATE_NO_WINDOW);
                        }
                        let _ = cmd.output();
                        live_note = "Redis 访问密码已在线更新并写入 redis.conf".to_string();
                    }
                }
            }
            if live_note.is_empty() {
                live_note = "Redis 密码已写入 redis.conf，启动服务后生效".to_string();
            }
        }
        _ => {
            live_note = "凭据已保存至服务配置（如服务正在运行，请重启以使新凭据生效）".to_string();
        }
    }

    cfg.password = new_pwd;
    if let Err(e) = save_service_settings(&cfg) {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"{}\"}}}}",
            escape_json(id),
            escape_json(&e)
        );
    }
    let _ = write_generated_native_config(&cfg, bin.as_ref().map(|b| b.home_dir.as_path()));

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"serviceId\":\"{}\",\"message\":\"{}\"}}}}",
        escape_json(id),
        escape_json(&svc_id),
        escape_json(&live_note)
    )
}

pub fn handle_init_service_data(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let svc_id_raw = extract_json_str(&inner_input, "serviceId")
        .or_else(|| extract_json_str(raw_json, "serviceId"))
        .unwrap_or_default();
    let Some(svc_id) = sanitize_segment(&svc_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少 serviceId\"}}}}",
            escape_json(id)
        );
    };
    let cfg = load_service_settings(&svc_id);
    let Some(bin) = find_primary_service_bin(&svc_id) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32004,\"message\":\"未检测到本地 {} 可执行文件，请先下载安装\"}}}}",
            escape_json(id),
            escape_json(&svc_id)
        );
    };
    match init_service_data_internal(&cfg, &bin) {
        Ok(msg) => format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"message\":\"{}\"}}}}",
            escape_json(id),
            escape_json(&msg)
        ),
        Err(e) => format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"{}\"}}}}",
            escape_json(id),
            escape_json(&e)
        ),
    }
}

pub fn handle_get_service_logs(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let svc_id_raw = extract_json_str(&inner_input, "serviceId")
        .or_else(|| extract_json_str(raw_json, "serviceId"))
        .unwrap_or_default();
    let Some(svc_id) = sanitize_segment(&svc_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少 serviceId\"}}}}",
            escape_json(id)
        );
    };
    let log_tail = read_log_tail(&svc_id, 250);
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"logTail\":\"{}\",\"logPath\":\"{}\"}}}}",
        escape_json(id),
        escape_json(&log_tail),
        escape_json(&service_log_file(&svc_id).to_string_lossy())
    )
}

pub fn handle_clear_service_logs(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let svc_id_raw = extract_json_str(&inner_input, "serviceId")
        .or_else(|| extract_json_str(raw_json, "serviceId"))
        .unwrap_or_default();
    let Some(svc_id) = sanitize_segment(&svc_id_raw) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"缺少 serviceId\"}}}}",
            escape_json(id)
        );
    };
    let _ = fs::write(service_log_file(&svc_id), "");
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true}}}}",
        escape_json(id)
    )
}
