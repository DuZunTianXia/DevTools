use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

struct RuntimeProbe {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    binaries: &'static [&'static str],
    version_args: &'static [&'static str],
}

struct ServiceProbe {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    default_port: u16,
    binaries: &'static [&'static str],
    version_args: &'static [&'static str],
    service_names: &'static [&'static str],
}

const RUNTIME_PROBES: &[RuntimeProbe] = &[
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

const SERVICE_PROBES: &[ServiceProbe] = &[
    ServiceProbe {
        id: "mysql",
        name: "MySQL",
        category: "数据库服务器",
        default_port: 3306,
        binaries: &["mysqld", "mysql"],
        version_args: &["--version"],
        service_names: &["MySQL80", "MySQL", "mysql"],
    },
    ServiceProbe {
        id: "pgsql",
        name: "PostgreSQL",
        category: "数据库服务器",
        default_port: 5432,
        binaries: &["postgres", "psql"],
        version_args: &["--version"],
        service_names: &["postgresql-x64-17", "postgresql-x64-16", "postgresql-x64-15", "postgresql"],
    },
    ServiceProbe {
        id: "mongodb",
        name: "MongoDB",
        category: "数据库服务器",
        default_port: 27017,
        binaries: &["mongod", "mongosh", "mongo"],
        version_args: &["--version"],
        service_names: &["MongoDB", "mongod"],
    },
    ServiceProbe {
        id: "hbase",
        name: "HBase",
        category: "数据库服务器",
        default_port: 16010,
        binaries: &["hbase"],
        version_args: &["version"],
        service_names: &["hbase", "hbase-master"],
    },
    ServiceProbe {
        id: "redis",
        name: "Redis",
        category: "缓存&消息队列",
        default_port: 6379,
        binaries: &["redis-server", "redis-cli"],
        version_args: &["--version"],
        service_names: &["Redis", "redis", "redis-server"],
    },
    ServiceProbe {
        id: "rabbitmq",
        name: "RabbitMQ",
        category: "缓存&消息队列",
        default_port: 5672,
        binaries: &["rabbitmq-server", "rabbitmqctl"],
        version_args: &["version"],
        service_names: &["RabbitMQ", "rabbitmq-server"],
    },
    ServiceProbe {
        id: "spark",
        name: "Spark",
        category: "语言&运行时",
        default_port: 8080,
        binaries: &["spark-submit", "spark-shell"],
        version_args: &["--version"],
        service_names: &["spark-master", "spark"],
    },
    ServiceProbe {
        id: "hadoop",
        name: "Hadoop",
        category: "语言&运行时",
        default_port: 9870,
        binaries: &["hadoop"],
        version_args: &["version"],
        service_names: &["hadoop-hdfs-namenode", "hadoop"],
    },
    ServiceProbe {
        id: "minio",
        name: "MinIO",
        category: "对象存储",
        default_port: 9000,
        binaries: &["minio"],
        version_args: &["--version"],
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
            "control_service" => handle_control_service(&id, trimmed),
            "check_path_entries" => handle_check_path_entries(&id),
            "get_env_vars" => handle_get_env_vars(&id),
            "fetch_url" => handle_fetch_url(&id, trimmed),
            "list_managed_versions" => handle_list_managed_versions(&id, trimmed),
            "download_version" => handle_download_version(&id, trimmed),
            "activate_version" => handle_activate_version(&id, trimmed),
            "remove_version" => handle_remove_version(&id, trimmed),
            "open_version_dir" => handle_open_version_dir(&id, trimmed),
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

fn managed_runtimes_root() -> PathBuf {
    if cfg!(target_os = "windows") {
        if let Ok(local) = env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("DevTools").join("env_runtimes");
        }
    } else if cfg!(target_os = "macos") {
        if let Ok(home) = env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("DevTools")
                .join("env_runtimes");
        }
    } else if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("DevTools")
            .join("env_runtimes");
    }
    env::temp_dir().join("DevTools").join("env_runtimes")
}

fn sanitize_segment(raw: &str) -> Option<String> {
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
    let p = managed_runtimes_root().join(env_id).join(".active_version");
    fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

fn write_active_version_marker(env_id: &str, version: &str) {
    let dir = managed_runtimes_root().join(env_id);
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join(".active_version"), version);
}

/// Fetch a remote URL (JSON or HTML directory index) using OS-native curl without CORS restrictions.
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
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) DevTools-EnvManager/2.5",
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
    // If extraction produced a single top-level directory (e.g. node-v22.14.0-win-x64/), use it as root.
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

    let env_root = managed_runtimes_root().join(&env_id);
    let active_marker = read_active_version_marker(&env_id);
    let mut items = Vec::new();

    if let Ok(entries) = fs::read_dir(&env_root) {
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && !p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .starts_with('.')
            })
            .collect();
        dirs.sort();
        dirs.reverse();

        for dir in dirs {
            let ver = dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            let meta_raw = fs::read_to_string(dir.join(".devtools-meta.json")).unwrap_or_default();
            let source = extract_json_str(&meta_raw, "source").unwrap_or_else(|| "managed".to_string());
            let file_name = extract_json_str(&meta_raw, "fileName").unwrap_or_default();
            let (_, bin_dir) = find_inner_root_and_bin(&dir);
            let is_active = !active_marker.is_empty() && active_marker == ver;
            items.push(format!(
                "{{\"version\":\"{}\",\"dir\":\"{}\",\"binDir\":\"{}\",\"source\":\"{}\",\"fileName\":\"{}\",\"active\":{}}}",
                escape_json(&ver),
                escape_json(&dir.to_string_lossy()),
                escape_json(&bin_dir.to_string_lossy()),
                escape_json(&source),
                escape_json(&file_name),
                if is_active { "true" } else { "false" }
            ));
        }
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"envId\":\"{}\",\"rootDir\":\"{}\",\"activeVersion\":\"{}\",\"versions\":[{}]}}}}",
        escape_json(id),
        escape_json(&env_id),
        escape_json(&env_root.to_string_lossy()),
        escape_json(&active_marker),
        items.join(",")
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
        .unwrap_or_else(|| "official".to_string());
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

    let version_dir = managed_runtimes_root().join(&env_id).join(&version);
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
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) DevTools-EnvManager/2.5",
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
    let _ = fs::write(version_dir.join(".devtools-meta.json"), meta);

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

fn handle_activate_version(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let version_raw = extract_json_str(&inner_input, "version")
        .or_else(|| extract_json_str(raw_json, "version"))
        .unwrap_or_default();

    let (Some(env_id), Some(version)) = (sanitize_segment(&env_id_raw), sanitize_segment(&version_raw)) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的 envId 或 version 参数\"}}}}",
            escape_json(id)
        );
    };

    let env_root = managed_runtimes_root().join(&env_id);
    let version_dir = env_root.join(&version);
    if !version_dir.is_dir() {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32003,\"message\":\"本地未找到该版本目录: {}\"}}}}",
            escape_json(id),
            escape_json(&version_dir.to_string_lossy())
        );
    }

    let (home_dir, bin_dir) = find_inner_root_and_bin(&version_dir);
    let home_var = env_home_var(&env_id);

    #[cfg(target_os = "windows")]
    {
        let env_root_str = env_root.to_string_lossy().replace('\'', "''");
        let bin_dir_str = bin_dir.to_string_lossy().replace('\'', "''");
        let home_dir_str = home_dir.to_string_lossy().replace('\'', "''");
        let mut script = format!(
            "$cur = [Environment]::GetEnvironmentVariable('Path', 'User'); \
             $parts = @(); \
             if ($cur) {{ $parts = $cur -split ';' | Where-Object {{ $_.Trim() -ne '' -and -not $_.ToLower().StartsWith('{env_root_low}') }} }}; \
             $next = (@('{bin}') + $parts) -join ';'; \
             [Environment]::SetEnvironmentVariable('Path', $next, 'User');",
            env_root_low = env_root_str.to_lowercase(),
            bin = bin_dir_str
        );
        if let Some(hv) = home_var {
            script.push_str(&format!(
                " [Environment]::SetEnvironmentVariable('{hv}', '{home}', 'User');",
                hv = hv,
                home = home_dir_str
            ));
        }

        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        match cmd.output() {
            Ok(o) if o.status.success() => {}
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32004,\"message\":\"更新用户 PATH 失败: {}\"}}}}",
                    escape_json(id),
                    escape_json(&err)
                );
            }
            Err(e) => {
                return format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32004,\"message\":\"调用 PowerShell 失败: {}\"}}}}",
                    escape_json(id),
                    escape_json(&e.to_string())
                );
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let current_link = env_root.join("current");
        let _ = fs::remove_file(&current_link);
        let _ = std::os::unix::fs::symlink(&bin_dir, &current_link);
    }

    write_active_version_marker(&env_id, &version);

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"ok\":true,\"envId\":\"{}\",\"version\":\"{}\",\"binDir\":\"{}\",\"homeVar\":\"{}\",\"message\":\"已切换至 {} {}（新开终端即可生效）\"}}}}",
        escape_json(id),
        escape_json(&env_id),
        escape_json(&version),
        escape_json(&bin_dir.to_string_lossy()),
        escape_json(home_var.unwrap_or("")),
        escape_json(&env_id),
        escape_json(&version)
    )
}

fn handle_remove_version(id: &str, raw_json: &str) -> String {
    let inner_input = extract_json_str(raw_json, "input").unwrap_or_default();
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let version_raw = extract_json_str(&inner_input, "version")
        .or_else(|| extract_json_str(raw_json, "version"))
        .unwrap_or_default();

    let (Some(env_id), Some(version)) = (sanitize_segment(&env_id_raw), sanitize_segment(&version_raw)) else {
        return format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32602,\"message\":\"无效的 envId 或 version 参数\"}}}}",
            escape_json(id)
        );
    };

    let version_dir = managed_runtimes_root().join(&env_id).join(&version);
    if version_dir.is_dir() {
        if let Err(e) = fs::remove_dir_all(&version_dir) {
            return format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"error\":{{\"code\":-32005,\"message\":\"删除本地版本失败: {}\"}}}}",
                escape_json(id),
                escape_json(&e.to_string())
            );
        }
    }
    if read_active_version_marker(&env_id) == version {
        let _ = fs::remove_file(managed_runtimes_root().join(&env_id).join(".active_version"));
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
    let env_id_raw = extract_json_str(&inner_input, "envId")
        .or_else(|| extract_json_str(raw_json, "envId"))
        .unwrap_or_default();
    let version_raw = extract_json_str(&inner_input, "version")
        .or_else(|| extract_json_str(raw_json, "version"))
        .unwrap_or_default();

    let target = match (sanitize_segment(&env_id_raw), sanitize_segment(&version_raw)) {
        (Some(env_id), Some(version)) => managed_runtimes_root().join(env_id).join(version),
        (Some(env_id), None) => managed_runtimes_root().join(env_id),
        _ => managed_runtimes_root(),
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

    let mut items = Vec::with_capacity(RUNTIME_PROBES.len());
    for probe in RUNTIME_PROBES {
        let mut found_path: Option<PathBuf> = None;
        let mut version = String::new();
        for bin in probe.binaries {
            for p in find_all_in_path(bin) {
                if is_windows_store_stub(&p) {
                    continue;
                }
                let ver = run_version_cmd(&p, probe.version_args, probe.id);
                if !ver.is_empty() {
                    found_path = Some(p);
                    version = ver;
                    break;
                }
            }
            if found_path.is_some() {
                break;
            }
        }
        // Fallback to active managed version if system PATH hasn't refreshed in current host process
        let active_managed = read_active_version_marker(probe.id);
        if version.is_empty() && !active_managed.is_empty() {
            let mdir = managed_runtimes_root().join(probe.id).join(&active_managed);
            if mdir.is_dir() {
                version = active_managed;
                found_path = Some(mdir);
            }
        }
        let (installed, bin_path) = if let Some(path) = found_path {
            (true, path.to_string_lossy().to_string())
        } else {
            (false, String::new())
        };

        items.push(format!(
            "{{\"id\":\"{}\",\"name\":\"{}\",\"category\":\"{}\",\"installed\":{},\"version\":\"{}\",\"binPath\":\"{}\"}}",
            escape_json(probe.id),
            escape_json(probe.name),
            escape_json(probe.category),
            if installed { "true" } else { "false" },
            escape_json(&version),
            escape_json(&bin_path),
        ));
    }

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
    let mut items = Vec::with_capacity(SERVICE_PROBES.len());
    for probe in SERVICE_PROBES {
        let mut found_path: Option<PathBuf> = None;
        let mut version = String::new();
        for bin in probe.binaries {
            for p in find_all_in_path(bin) {
                if is_windows_store_stub(&p) {
                    continue;
                }
                let ver = run_version_cmd(&p, probe.version_args, probe.id);
                if !ver.is_empty() {
                    found_path = Some(p);
                    version = ver;
                    break;
                }
            }
            if found_path.is_some() {
                break;
            }
        }
        let running = is_local_port_open(probe.default_port);
        let (installed, bin_path) = if let Some(path) = found_path {
            (true, path.to_string_lossy().to_string())
        } else {
            (running, String::new())
        };
        let service_name = probe.service_names.first().copied().unwrap_or(probe.id);

        items.push(format!(
            "{{\"id\":\"{}\",\"name\":\"{}\",\"category\":\"{}\",\"port\":{},\"installed\":{},\"running\":{},\"version\":\"{}\",\"binPath\":\"{}\",\"serviceName\":\"{}\"}}",
            escape_json(probe.id),
            escape_json(probe.name),
            escape_json(probe.category),
            probe.default_port,
            if installed { "true" } else { "false" },
            if running { "true" } else { "false" },
            escape_json(&version),
            escape_json(&bin_path),
            escape_json(service_name),
        ));
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"services\":[{}]}}}}",
        escape_json(id),
        items.join(",")
    )
}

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

fn run_os_service_op(service_name: &str, op: &str) -> Result<String, String> {
    if cfg!(target_os = "windows") {
        let run_net = |verb: &str| -> Result<String, String> {
            let mut cmd = Command::new("net");
            cmd.args([verb, service_name]);
            #[cfg(target_os = "windows")]
            {
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let out = cmd.output().map_err(|e| e.to_string())?;
            if out.status.success() {
                Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        };
        match op {
            "start" => run_net("start"),
            "stop" => run_net("stop"),
            "restart" => {
                let _ = run_net("stop");
                run_net("start")
            }
            _ => Err(format!("不支持的操作: {}", op)),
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
    let path_var = env::var_os("PATH").unwrap_or_default();
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    let mut existing = 0usize;
    let mut missing = 0usize;
    let mut duplicates = 0usize;

    for p in env::split_paths(&path_var) {
        let raw = p.to_string_lossy().to_string();
        if raw.trim().is_empty() {
            continue;
        }
        let norm = if cfg!(target_os = "windows") {
            raw.trim().trim_end_matches('\\').to_lowercase()
        } else {
            raw.trim().trim_end_matches('/').to_string()
        };
        let is_dup = !seen.insert(norm);
        let exists = Path::new(&raw).exists();
        if exists {
            existing += 1;
        } else {
            missing += 1;
        }
        if is_dup {
            duplicates += 1;
        }
        entries.push(format!(
            "{{\"path\":\"{}\",\"exists\":{},\"duplicate\":{}}}",
            escape_json(&raw),
            if exists { "true" } else { "false" },
            if is_dup { "true" } else { "false" },
        ));
    }

    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":\"{}\",\"result\":{{\"total\":{},\"existing\":{},\"missing\":{},\"duplicates\":{},\"entries\":[{}]}}}}",
        escape_json(id),
        entries.len(),
        existing,
        missing,
        duplicates,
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

fn is_local_port_open(port: u16) -> bool {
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

fn find_all_in_path(bin: &str) -> Vec<PathBuf> {
    let mut results = Vec::new();
    let Some(path_var) = env::var_os("PATH") else {
        return results;
    };
    let exts: Vec<&str> = if cfg!(target_os = "windows") {
        vec![".exe", ".cmd", ".bat", ""]
    } else {
        vec![""]
    };
    for dir in env::split_paths(&path_var) {
        for ext in &exts {
            let candidate = dir.join(format!("{}{}", bin, ext));
            if candidate.is_file() {
                results.push(candidate);
            }
        }
    }
    results
}

fn run_version_cmd(bin: &Path, args: &[&str], probe_id: &str) -> String {
    let mut cmd = Command::new(bin);
    cmd.args(args);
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

fn extract_json_str(json: &str, key: &str) -> Option<String> {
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

fn escape_json(s: &str) -> String {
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
