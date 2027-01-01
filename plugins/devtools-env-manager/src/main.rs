use std::collections::HashSet;
use std::env;
use std::io::{self, BufRead, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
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
    // Special handling for multi-line banners like Spark ("version 3.5.4") or MinIO ("RELEASE.2025-...")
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
                out.push(ch);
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
