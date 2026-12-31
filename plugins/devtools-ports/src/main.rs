use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, BufWriter, Write};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn sys_cmd(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn extract_json_str(raw: &str, key: &str) -> String {
    let needle = format!("\"{}\"", key);
    let Some(pos) = raw.find(&needle) else {
        return String::new();
    };
    let rest = &raw[pos + needle.len()..];
    let Some(colon) = rest.find(':') else {
        return String::new();
    };
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return String::new();
    }
    let mut out = String::new();
    let mut chars = after[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(esc) = chars.next() {
                    match esc {
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        other => out.push(other),
                    }
                }
            }
            '"' => break,
            other => out.push(other),
        }
    }
    out
}

fn extract_json_id(raw: &str) -> u64 {
    let Some(pos) = raw.find("\"id\"") else {
        return 1;
    };
    let rest = &raw[pos + 4..];
    let Some(colon) = rest.find(':') else {
        return 1;
    };
    let digits: String = rest[colon + 1..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().unwrap_or(1)
}

#[cfg(windows)]
fn parse_csv_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

#[cfg(windows)]
fn list_ports_json() -> String {
    let mut proc_map: HashMap<u32, String> = HashMap::new();
    if let Ok(out) = sys_cmd("tasklist").args(["/FO", "CSV", "/NH"]).output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let fields = parse_csv_fields(line);
            if fields.len() >= 2 {
                if let Ok(pid) = fields[1].parse::<u32>() {
                    proc_map.insert(pid, fields[0].clone());
                }
            }
        }
    }
    let Ok(out) = sys_cmd("netstat").args(["-ano", "-p", "TCP"]).output() else {
        return "[]".into();
    };
    let mut seen: HashSet<(u16, u32)> = HashSet::new();
    let mut rows: Vec<(u16, u32, String, String, String)> = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if !line.contains("LISTENING") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let proto = parts[0].to_uppercase();
        let Some((addr, port_s)) = parts[1].rsplit_once(':') else {
            continue;
        };
        let (Ok(port), Ok(pid)) = (port_s.parse::<u16>(), parts[parts.len() - 1].parse::<u32>())
        else {
            continue;
        };
        if pid == 0 || !seen.insert((port, pid)) {
            continue;
        }
        let name = proc_map
            .get(&pid)
            .cloned()
            .unwrap_or_else(|| format!("PID-{pid}"));
        rows.push((port, pid, proto, addr.to_string(), name));
    }
    rows.sort_by_key(|r| (r.0, r.1));
    let items: Vec<String> = rows
        .into_iter()
        .map(|(port, pid, proto, addr, name)| {
            format!(
                "{{\"port\":{},\"pid\":{},\"protocol\":\"{}\",\"address\":\"{}\",\"processName\":\"{}\"}}",
                port,
                pid,
                json_escape(&proto),
                json_escape(&addr),
                json_escape(&name)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

#[cfg(not(windows))]
fn list_ports_json() -> String {
    let Ok(out) = sys_cmd("lsof")
        .args(["-iTCP", "-sTCP:LISTEN", "-P", "-n"])
        .output()
    else {
        return "[]".into();
    };
    let mut seen: HashSet<(u16, u32)> = HashSet::new();
    let mut items = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 9 {
            continue;
        }
        let name = parts[0];
        let Ok(pid) = parts[1].parse::<u32>() else {
            continue;
        };
        let Some(token) = parts.iter().rev().find(|s| s.contains(':')) else {
            continue;
        };
        let Some((addr, port_s)) = token.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_s.trim_end_matches("(LISTEN)").parse::<u16>() else {
            continue;
        };
        if !seen.insert((port, pid)) {
            continue;
        }
        items.push(format!(
            "{{\"port\":{},\"pid\":{},\"protocol\":\"TCP\",\"address\":\"{}\",\"processName\":\"{}\"}}",
            port,
            pid,
            json_escape(addr),
            json_escape(name)
        ));
    }
    format!("[{}]", items.join(","))
}

fn kill_pid(pid_str: &str) -> Result<String, String> {
    let pid: u32 = pid_str
        .trim()
        .parse()
        .map_err(|_| format!("无效的 PID: {pid_str}"))?;
    #[cfg(windows)]
    let out = sys_cmd("taskkill")
        .args(["/PID", &pid.to_string(), "/F"])
        .output()
        .map_err(|e| format!("执行 taskkill 失败: {e}"))?;
    #[cfg(not(windows))]
    let out = sys_cmd("kill")
        .args(["-9", &pid.to_string()])
        .output()
        .map_err(|e| format!("执行 kill 失败: {e}"))?;

    if out.status.success() {
        Ok(format!("{{\"killed\":{pid}}}"))
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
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
        let id = extract_json_id(&raw);
        let method = extract_json_str(&raw, "method");
        let input = extract_json_str(&raw, "input");

        let resp = match method.as_str() {
            "list_ports" => {
                let data = list_ports_json();
                format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"output\":\"{}\"}}}}",
                    id,
                    json_escape(&data)
                )
            }
            "kill_port" => match kill_pid(&input) {
                Ok(ok_json) => format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"output\":\"{}\"}}}}",
                    id,
                    json_escape(&ok_json)
                ),
                Err(err_msg) => format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{},\"error\":{{\"code\":-32000,\"message\":\"{}\"}}}}",
                    id,
                    json_escape(&err_msg)
                ),
            },
            other => format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":{},\"error\":{{\"code\":-32601,\"message\":\"未知方法: {}\"}}}}",
                id,
                json_escape(other)
            ),
        };

        let _ = writeln!(out, "{resp}");
        let _ = out.flush();
    }
}
