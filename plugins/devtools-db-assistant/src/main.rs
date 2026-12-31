use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn sys_cmd<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DbConnectionConfig {
    kind: String,
    host: String,
    port: u16,
    user: Option<String>,
    password: Option<String>,
    database: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SqlQueryResult {
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    row_count: usize,
    duration_ms: u64,
    message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RedisKeyInfo {
    key: String,
    key_type: String,
    ttl: i64,
    value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RedisExecResult {
    output: String,
    duration_ms: u64,
}

// =========================================================================
// Native Rust Redis RESP Client
// =========================================================================

#[derive(Debug, Clone)]
enum RespValue {
    Simple(String),
    Error(String),
    Integer(i64),
    Bulk(Option<String>),
    Array(Vec<RespValue>),
}

impl RespValue {
    fn as_display(&self) -> String {
        match self {
            RespValue::Simple(s) => s.clone(),
            RespValue::Error(e) => format!("(error) {e}"),
            RespValue::Integer(n) => format!("(integer) {n}"),
            RespValue::Bulk(Some(s)) => s.clone(),
            RespValue::Bulk(None) => "(nil)".into(),
            RespValue::Array(items) => {
                if items.is_empty() {
                    "(empty array)".into()
                } else {
                    items
                        .iter()
                        .enumerate()
                        .map(|(i, v)| format!("{}) {}", i + 1, v.as_display()))
                        .collect::<Vec<_>>()
                        .join("\n")
                }
            }
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            RespValue::Simple(s) => Some(s.as_str()),
            RespValue::Bulk(Some(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

fn send_resp_cmd(stream: &mut TcpStream, args: &[&str]) -> Result<RespValue, String> {
    let mut payload = format!("*{}\r\n", args.len());
    for arg in args {
        payload.push_str(&format!("${}\r\n{}\r\n", arg.len(), arg));
    }
    stream
        .write_all(payload.as_bytes())
        .map_err(|e| format!("发送 Redis 命令失败: {e}"))?;
    stream.flush().map_err(|e| format!("刷新 Redis 连接失败: {e}"))?;
    let mut reader = BufReader::new(stream);
    read_resp_value(&mut reader)
}

fn read_line_crlf<R: BufRead>(reader: &mut R) -> Result<String, String> {
    let mut line = String::new();
    let n = reader
        .read_line(&mut line)
        .map_err(|e| format!("读取 Redis 响应失败: {e}"))?;
    if n == 0 {
        return Err("Redis 连接已断开".into());
    }
    Ok(line.trim_end_matches(&['\r', '\n'][..]).to_string())
}

fn read_resp_value<R: BufRead>(reader: &mut R) -> Result<RespValue, String> {
    let line = read_line_crlf(reader)?;
    let mut chars = line.chars();
    let prefix = chars.next().ok_or_else(|| "空的 Redis 响应".to_string())?;
    let rest: String = chars.collect();
    match prefix {
        '+' => Ok(RespValue::Simple(rest)),
        '-' => Ok(RespValue::Error(rest)),
        ':' => Ok(RespValue::Integer(rest.parse::<i64>().unwrap_or(0))),
        '$' => {
            let len: isize = rest.parse().unwrap_or(-1);
            if len < 0 {
                return Ok(RespValue::Bulk(None));
            }
            let mut buf = vec![0u8; len as usize];
            reader
                .read_exact(&mut buf)
                .map_err(|e| format!("读取 Redis Bulk 内容失败: {e}"))?;
            let mut crlf = [0u8; 2];
            let _ = reader.read_exact(&mut crlf);
            Ok(RespValue::Bulk(Some(
                String::from_utf8_lossy(&buf).into_owned(),
            )))
        }
        '*' => {
            let count: isize = rest.parse().unwrap_or(-1);
            if count <= 0 {
                return Ok(RespValue::Array(Vec::new()));
            }
            let mut items = Vec::with_capacity(count as usize);
            for _ in 0..count {
                items.push(read_resp_value(reader)?);
            }
            Ok(RespValue::Array(items))
        }
        _ => Ok(RespValue::Simple(line)),
    }
}

fn connect_redis(conn: &DbConnectionConfig) -> Result<TcpStream, String> {
    let host = if conn.host.trim().is_empty() {
        "127.0.0.1"
    } else {
        conn.host.trim()
    };
    let port = if conn.port == 0 { 6379 } else { conn.port };
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect(&addr)
        .map_err(|e| format!("无法连接到 Redis ({addr}): {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    if let Some(pwd) = conn.password.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let res = send_resp_cmd(&mut stream, &["AUTH", pwd])?;
        if let RespValue::Error(err) = res {
            return Err(format!("Redis 认证失败: {err}"));
        }
    }
    if let Some(db) = conn.database.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if db.chars().all(|c| c.is_ascii_digit()) {
            let _ = send_resp_cmd(&mut stream, &["SELECT", db]);
        }
    }
    Ok(stream)
}

fn split_cli_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in input.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => quote = Some(ch),
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

fn redis_exec(conn: &DbConnectionConfig, command_line: &str) -> Result<RedisExecResult, String> {
    let tokens = split_cli_tokens(command_line);
    if tokens.is_empty() {
        return Err("请输入 Redis 命令，例如 PING / INFO / KEYS *".into());
    }
    let started = Instant::now();
    let mut stream = connect_redis(conn)?;
    let refs: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let value = send_resp_cmd(&mut stream, &refs)?;
    Ok(RedisExecResult {
        output: value.as_display(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

fn redis_list_keys(
    conn: &DbConnectionConfig,
    pattern: &str,
    limit: usize,
) -> Result<Vec<RedisKeyInfo>, String> {
    let mut stream = connect_redis(conn)?;
    let pat = if pattern.trim().is_empty() { "*" } else { pattern.trim() };
    let keys_val = send_resp_cmd(&mut stream, &["KEYS", pat])?;
    let keys: Vec<String> = match keys_val {
        RespValue::Array(arr) => arr
            .into_iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .take(limit.clamp(1, 200))
            .collect(),
        RespValue::Error(e) => return Err(format!("获取 Redis Key 列表失败: {e}")),
        _ => Vec::new(),
    };

    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        let key_type = send_resp_cmd(&mut stream, &["TYPE", &key])
            .ok()
            .and_then(|v| v.as_str().map(|s| s.to_uppercase()))
            .unwrap_or_else(|| "STRING".into());
        let ttl = match send_resp_cmd(&mut stream, &["TTL", &key]) {
            Ok(RespValue::Integer(n)) => n,
            _ => -1,
        };
        let val = match key_type.as_str() {
            "STRING" => send_resp_cmd(&mut stream, &["GET", &key])
                .map(|v| v.as_display())
                .unwrap_or_default(),
            "HASH" => send_resp_cmd(&mut stream, &["HGETALL", &key])
                .map(|v| match v {
                    RespValue::Array(items) => {
                        let mut map = serde_json::Map::new();
                        let mut iter = items.into_iter();
                        while let (Some(k), Some(val)) = (iter.next(), iter.next()) {
                            map.insert(k.as_display(), serde_json::Value::String(val.as_display()));
                        }
                        serde_json::to_string_pretty(&map).unwrap_or_default()
                    }
                    other => other.as_display(),
                })
                .unwrap_or_default(),
            "LIST" => send_resp_cmd(&mut stream, &["LRANGE", &key, "0", "50"])
                .map(|v| v.as_display())
                .unwrap_or_default(),
            "SET" => send_resp_cmd(&mut stream, &["SMEMBERS", &key])
                .map(|v| v.as_display())
                .unwrap_or_default(),
            "ZSET" => send_resp_cmd(&mut stream, &["ZRANGE", &key, "0", "50", "WITHSCORES"])
                .map(|v| v.as_display())
                .unwrap_or_default(),
            _ => "(不支持直接预览的类型)".into(),
        };
        out.push(RedisKeyInfo { key, key_type, ttl, value: val });
    }
    Ok(out)
}

// =========================================================================
// SQL CLI Engine (MySQL / MariaDB / PostgreSQL)
// =========================================================================

fn find_exe_recursive(dir: &Path, exe: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return None; };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.file_name().and_then(|n| n.to_str()).map(|n| n.eq_ignore_ascii_case(exe)).unwrap_or(false) {
            return Some(p);
        }
        if p.is_dir() {
            if let Some(found) = find_exe_recursive(&p, exe, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn locate_sql_cli(kind: &str) -> Option<PathBuf> {
    let (target_ids, exe_candidates): (&[&str], &[&str]) = match kind {
        "postgresql" => (&["postgresql"], &["psql.exe", "psql"]),
        "mariadb" => (&["mariadb", "mysql"], &["mariadb.exe", "mysql.exe", "mariadb", "mysql"]),
        _ => (&["mysql", "mariadb"], &["mysql.exe", "mariadb.exe", "mysql", "mariadb"]),
    };

    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let runtimes = PathBuf::from(local_app).join("DevTools").join("runtimes");
        for tid in target_ids {
            let dir = runtimes.join(tid);
            if dir.is_dir() {
                for exe in exe_candidates {
                    if let Some(found) = find_exe_recursive(&dir, exe, 4) {
                        return Some(found);
                    }
                }
            }
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for exe in exe_candidates {
                let candidate = dir.join(exe);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn sql_query(conn: &DbConnectionConfig, sql: &str) -> Result<SqlQueryResult, String> {
    let sql_trimmed = sql.trim();
    if sql_trimmed.is_empty() {
        return Err("SQL 语句不能为空".into());
    }
    let kind = conn.kind.to_lowercase();
    let cli = locate_sql_cli(&kind).ok_or_else(|| {
        format!(
            "未检测到 {} 客户端命令行工具，请先安装对应数据库或将其加入 PATH",
            if kind == "postgresql" { "psql" } else { "mysql" }
        )
    })?;

    let host = if conn.host.trim().is_empty() { "127.0.0.1" } else { conn.host.trim() };
    let port = if conn.port == 0 {
        if kind == "postgresql" { 5432 } else { 3306 }
    } else {
        conn.port
    };
    let user = conn
        .user
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(if kind == "postgresql" { "postgres" } else { "root" });

    let started = Instant::now();
    let mut cmd = sys_cmd(&cli);

    if kind == "postgresql" {
        let db = conn
            .database
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("postgres");
        if let Some(pwd) = conn.password.as_deref().filter(|s| !s.is_empty()) {
            cmd.env("PGPASSWORD", pwd);
        }
        cmd.args([
            "-h", host, "-p", &port.to_string(), "-U", user, "-d", db,
            "-A", "-F", "\t", "-P", "footer=off", "-c", sql_trimmed,
        ]);
    } else {
        cmd.args([
            "-h", host, "-P", &port.to_string(), "-u", user,
            "--batch", "--raw", "--default-character-set=utf8mb4", "--connect-timeout=5",
        ]);
        if let Some(pwd) = conn.password.as_deref().filter(|s| !s.is_empty()) {
            cmd.env("MYSQL_PWD", pwd);
        }
        if let Some(db) = conn.database.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            cmd.arg(db);
        }
        cmd.args(["-e", sql_trimmed]);
    }

    let out = cmd.output().map_err(|e| format!("调用数据库客户端执行 SQL 失败: {e}"))?;
    let duration_ms = started.elapsed().as_millis() as u64;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let fallback = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Err(if !err.is_empty() { err } else { fallback });
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut lines = stdout.lines().filter(|l| !l.is_empty());
    let Some(header_line) = lines.next() else {
        return Ok(SqlQueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            row_count: 0,
            duration_ms,
            message: format!("执行成功（耗时 {duration_ms} ms，无返回行）"),
        });
    };

    let columns: Vec<String> = header_line.split('\t').map(|s| s.to_string()).collect();
    let rows: Vec<Vec<String>> = lines
        .take(500)
        .map(|l| l.split('\t').map(|s| s.to_string()).collect())
        .collect();
    let row_count = rows.len();

    Ok(SqlQueryResult {
        columns,
        rows,
        row_count,
        duration_ms,
        message: format!("执行成功，返回 {row_count} 行（耗时 {duration_ms} ms）"),
    })
}

fn sql_list_databases(conn: &DbConnectionConfig) -> Result<Vec<String>, String> {
    let sql = if conn.kind.eq_ignore_ascii_case("postgresql") {
        "SELECT datname FROM pg_database WHERE datistemplate = false ORDER BY datname;"
    } else {
        "SHOW DATABASES;"
    };
    let mut c = conn.clone();
    if !conn.kind.eq_ignore_ascii_case("postgresql") {
        c.database = None;
    }
    let res = sql_query(&c, sql)?;
    Ok(res.rows.into_iter().filter_map(|r| r.into_iter().next()).collect())
}

fn sql_list_tables(conn: &DbConnectionConfig) -> Result<Vec<String>, String> {
    let sql = if conn.kind.eq_ignore_ascii_case("postgresql") {
        "SELECT tablename FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename;"
    } else {
        "SHOW TABLES;"
    };
    let res = sql_query(conn, sql)?;
    Ok(res.rows.into_iter().filter_map(|r| r.into_iter().next()).collect())
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        if raw.trim().is_empty() {
            continue;
        }
        let req_val: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "error": { "code": -32700, "message": format!("JSON 解析失败: {e}") }
                });
                let _ = writeln!(out, "{err_resp}");
                let _ = out.flush();
                continue;
            }
        };

        let id = req_val.get("id").cloned().unwrap_or(serde_json::json!(1));
        let method = req_val.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let input = req_val.pointer("/params/input").and_then(|v| v.as_str()).unwrap_or("");
        let payload: serde_json::Value = serde_json::from_str(input).unwrap_or(serde_json::Value::Null);

        let result: Result<String, String> = match method {
            "db_databases" => serde_json::from_value::<DbConnectionConfig>(
                payload.get("conn").cloned().unwrap_or(payload.clone()),
            )
            .map_err(|e| format!("连接参数无效: {e}"))
            .and_then(|c| sql_list_databases(&c))
            .map(|v| serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())),
            "db_tables" => serde_json::from_value::<DbConnectionConfig>(
                payload.get("conn").cloned().unwrap_or(payload.clone()),
            )
            .map_err(|e| format!("连接参数无效: {e}"))
            .and_then(|c| sql_list_tables(&c))
            .map(|v| serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())),
            "db_query" => serde_json::from_value::<DbConnectionConfig>(
                payload.get("conn").cloned().unwrap_or_default(),
            )
            .map_err(|e| format!("连接参数无效: {e}"))
            .and_then(|c| {
                let sql = payload.get("sql").and_then(|v| v.as_str()).unwrap_or("");
                sql_query(&c, sql)
            })
            .map(|v| serde_json::to_string(&v).unwrap_or_else(|_| "{}".into())),
            "redis_keys" => serde_json::from_value::<DbConnectionConfig>(
                payload.get("conn").cloned().unwrap_or_default(),
            )
            .map_err(|e| format!("连接参数无效: {e}"))
            .and_then(|c| {
                let pat = payload.get("pattern").and_then(|v| v.as_str()).unwrap_or("*");
                let lim = payload.get("limit").and_then(|v| v.as_u64()).unwrap_or(80) as usize;
                redis_list_keys(&c, pat, lim)
            })
            .map(|v| serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())),
            "redis_exec" => serde_json::from_value::<DbConnectionConfig>(
                payload.get("conn").cloned().unwrap_or_default(),
            )
            .map_err(|e| format!("连接参数无效: {e}"))
            .and_then(|c| {
                let cmd_line = payload.get("commandLine").and_then(|v| v.as_str()).unwrap_or("");
                redis_exec(&c, cmd_line)
            })
            .map(|v| serde_json::to_string(&v).unwrap_or_else(|_| "{}".into())),
            "redis_ping" => {
                let target = if input.trim().is_empty() { "127.0.0.1:6379" } else { input.trim() };
                let (h, p) = target.rsplit_once(':').unwrap_or((target, "6379"));
                let conn = DbConnectionConfig {
                    kind: "redis".into(),
                    host: h.into(),
                    port: p.parse().unwrap_or(6379),
                    user: None,
                    password: None,
                    database: None,
                };
                redis_exec(&conn, "PING").map(|v| serde_json::to_string(&v).unwrap_or_else(|_| "{}".into()))
            }
            other => Err(format!("未知方法: {other}")),
        };

        let resp = match result {
            Ok(out_str) => serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "output": out_str }
            }),
            Err(err) => serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32000, "message": err }
            }),
        };

        let _ = writeln!(out, "{resp}");
        let _ = out.flush();
    }
}
