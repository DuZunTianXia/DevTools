use std::fs;
use std::path::{Path, PathBuf};

use devtools_core::{
    ApproveSubmissionRequest, PluginPackageResult, PluginRecord, PluginSubmissionDraft,
    PluginSubmissionItem, PublishTargetResult, PublisherTarget, RejectSubmissionRequest,
    ReviewDownloadResult, SubmissionSubmitResult,
};
use reqwest::blocking::Client;
use serde_json::{json, Value};

use crate::plugin_host::{self, current_os_name};
use crate::plugin_market;
use crate::plugin_publisher;
use crate::{app_data_dir, open_directory};

pub const SUBMISSION_LABEL: &str = "plugin-submission";

pub fn reviews_root_dir() -> PathBuf {
    app_data_dir().join("reviews")
}

pub fn open_reviews_dir() -> Result<(), String> {
    let dir = reviews_root_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建审核目录失败: {e}"))?;
    open_directory(&dir.to_string_lossy())
}

fn sanitize_filename_part(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn build_prefilled_issue_url(
    provider: &str,
    owner: &str,
    repo: &str,
    title: &str,
    body: &str,
) -> String {
    let owner = owner.trim();
    let repo = repo.trim();
    if provider.eq_ignore_ascii_case("gitee") {
        format!(
            "https://gitee.com/{owner}/{repo}/issues/new?issue[title]={}&issue[description]={}",
            url_encode(title),
            url_encode(body)
        )
    } else {
        format!(
            "https://github.com/{owner}/{repo}/issues/new?labels={}&title={}&body={}",
            url_encode(SUBMISSION_LABEL),
            url_encode(title),
            url_encode(body)
        )
    }
}

pub fn format_submission_markdown(
    plugin: &PluginRecord,
    platform_key: &str,
    download_url: &str,
    sha256: &str,
    changelog: &str,
) -> String {
    let meta = json!({
        "schema": "devtools-plugin-submission/v1",
        "pluginId": plugin.id,
        "pluginName": plugin.name,
        "version": plugin.version,
        "description": plugin.description,
        "author": plugin.author,
        "category": plugin.category,
        "icon": plugin.icon,
        "kind": plugin.kind,
        "platform": platform_key,
        "downloadUrl": download_url.trim(),
        "sha256": sha256.trim().to_ascii_lowercase(),
        "changelog": changelog.trim(),
        "openSource": plugin.open_source.unwrap_or(false),
        "distribution": plugin.distribution.clone().unwrap_or_else(|| "precompiled".into()),
        "repoUrl": plugin.repo_url
    });
    let pretty = serde_json::to_string_pretty(&meta).unwrap_or_default();
    let repo_line = plugin
        .repo_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|u| format!("- **开源地址**：{u}\n"))
        .unwrap_or_default();
    format!(
        "### 插件发布申请：{name} (`{id}` v{version})\n\n\
        - **平台**：`{platform_key}`\n\
        - **安装包地址**：{url}\n\
        - **SHA-256**：`{hash}`\n\
        {repo_line}- **更新说明**：{cl}\n\n\
        <!-- 管理员客户端将自动解析以下 JSON 块用于下载校验与合并发布，请勿手动删改 -->\n\
        ```json\n{pretty}\n```\n",
        name = plugin.name,
        id = plugin.id,
        version = plugin.version,
        url = download_url.trim(),
        hash = sha256.trim().to_ascii_lowercase(),
        cl = if changelog.trim().is_empty() {
            "无"
        } else {
            changelog.trim()
        }
    )
}

pub fn parse_submission_json_from_body(body: &str) -> Option<Value> {
    let mut rest = body;
    while let Some(start) = rest.find("```json") {
        let after = &rest[start + 7..];
        let Some(end) = after.find("```") else {
            break;
        };
        let block = after[..end].trim();
        if let Ok(val) = serde_json::from_str::<Value>(block) {
            if val.get("pluginId").and_then(|v| v.as_str()).is_some()
                && val.get("downloadUrl").and_then(|v| v.as_str()).is_some()
            {
                return Some(val);
            }
        }
        rest = &after[end + 3..];
    }
    None
}

fn create_issue_via_api(
    client: &Client,
    provider: &str,
    owner: &str,
    repo: &str,
    token: &str,
    title: &str,
    body: &str,
) -> Result<String, String> {
    if provider.eq_ignore_ascii_case("gitee") {
        let url = format!("https://gitee.com/api/v5/repos/{owner}/issues");
        let resp = client
            .post(&url)
            .json(&json!({
                "access_token": token,
                "repo": repo,
                "title": title,
                "body": body,
                "labels": SUBMISSION_LABEL
            }))
            .send()
            .map_err(|e| format!("提交 Gitee 申请 Issue 失败: {e}"))?;
        if !resp.status().is_success() {
            let st = resp.status();
            let txt = resp.text().unwrap_or_default();
            return Err(format!("提交 Gitee Issue 失败 (HTTP {st}): {txt}"));
        }
        let j: Value = resp
            .json()
            .map_err(|e| format!("解析 Gitee Issue 响应失败: {e}"))?;
        Ok(j.get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string())
    } else {
        let url = format!("https://api.github.com/repos/{owner}/{repo}/issues");
        let resp = client
            .post(&url)
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .json(&json!({
                "title": title,
                "body": body,
                "labels": [SUBMISSION_LABEL]
            }))
            .send()
            .map_err(|e| format!("提交 GitHub 申请 Issue 失败: {e}"))?;
        if !resp.status().is_success() {
            let st = resp.status();
            let txt = resp.text().unwrap_or_default();
            return Err(format!("提交 GitHub Issue 失败 (HTTP {st}): {txt}"));
        }
        let j: Value = resp
            .json()
            .map_err(|e| format!("解析 GitHub Issue 响应失败: {e}"))?;
        Ok(j.get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string())
    }
}

pub fn submit_plugin_submission(
    draft: PluginSubmissionDraft,
) -> Result<SubmissionSubmitResult, String> {
    let owner = draft.owner.trim().trim_matches('/');
    let repo = draft.repo.trim().trim_matches('/');
    let download_url = draft.download_url.trim();
    if owner.is_empty() || repo.is_empty() {
        return Err("请填写目标市场仓库的 Owner 与 Repo".into());
    }
    if download_url.is_empty() {
        return Err("请填写 .dtplugin 安装包的公网下载直链".into());
    }

    let plugin = plugin_host::list_plugins()
        .into_iter()
        .find(|p| p.id == draft.plugin_id)
        .ok_or_else(|| format!("未找到插件: {}", draft.plugin_id))?;

    let pkg = plugin_market::package_plugin(&draft.plugin_id)?;
    let sha256 = pkg
        .sha256
        .clone()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let platform = if draft.universal_platform || pkg.output_path.contains("-universal.dtplugin") {
        "*".to_string()
    } else {
        current_os_name().to_string()
    };

    let title = format!(
        "[Plugin] {} ({} v{})",
        plugin.name, plugin.id, plugin.version
    );
    let body = format_submission_markdown(
        &plugin,
        &platform,
        download_url,
        &sha256,
        &draft.changelog,
    );

    let maybe_token = draft
        .token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(tok) = maybe_token {
        let client = plugin_publisher::build_http_client()?;
        let issue_url = create_issue_via_api(
            &client,
            &draft.provider,
            owner,
            repo,
            tok,
            &title,
            &body,
        )?;
        Ok(SubmissionSubmitResult {
            mode: "api_created".into(),
            issue_url,
            title,
            body,
            package_path: pkg.output_path,
            sha256,
            platform,
        })
    } else {
        let issue_url =
            build_prefilled_issue_url(&draft.provider, owner, repo, &title, &body);
        Ok(SubmissionSubmitResult {
            mode: "browser_prefill".into(),
            issue_url,
            title,
            body,
            package_path: pkg.output_path,
            sha256,
            platform,
        })
    }
}

fn fetch_issues_for_target(
    client: &Client,
    target: &PublisherTarget,
) -> Result<Vec<PluginSubmissionItem>, String> {
    let is_gitee = target.provider.eq_ignore_ascii_case("gitee");
    let raw_issues: Vec<Value> = if is_gitee {
        let url = format!(
            "https://gitee.com/api/v5/repos/{}/{}/issues",
            target.owner, target.repo
        );
        let mut req = client.get(&url).query(&[
            ("state", "open"),
            ("labels", SUBMISSION_LABEL),
            ("per_page", "50"),
        ]);
        if !target.token.trim().is_empty() {
            req = req.query(&[("access_token", target.token.trim())]);
        }
        let resp = req
            .send()
            .map_err(|e| format!("拉取 Gitee 审核队列失败 ({}): {e}", target.name))?;
        if !resp.status().is_success() {
            let st = resp.status();
            let txt = resp.text().unwrap_or_default();
            return Err(format!("拉取 Gitee 审核队列失败 (HTTP {st}): {txt}"));
        }
        resp.json()
            .map_err(|e| format!("解析 Gitee Issues 响应失败: {e}"))?
    } else {
        let url = format!(
            "https://api.github.com/repos/{}/{}/issues",
            target.owner, target.repo
        );
        let mut req = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .query(&[
                ("state", "open"),
                ("labels", SUBMISSION_LABEL),
                ("per_page", "50"),
            ]);
        if !target.token.trim().is_empty() {
            req = req.bearer_auth(target.token.trim());
        }
        let resp = req
            .send()
            .map_err(|e| format!("拉取 GitHub 审核队列失败 ({}): {e}", target.name))?;
        if !resp.status().is_success() {
            let st = resp.status();
            let txt = resp.text().unwrap_or_default();
            return Err(format!("拉取 GitHub 审核队列失败 (HTTP {st}): {txt}"));
        }
        resp.json()
            .map_err(|e| format!("解析 GitHub Issues 响应失败: {e}"))?
    };

    let mut items = Vec::new();
    for issue in raw_issues {
        // Skip pull requests returned by GitHub /issues endpoint
        if issue.get("pull_request").is_some() {
            continue;
        }
        let body = issue.get("body").and_then(|v| v.as_str()).unwrap_or("");
        let Some(meta) = parse_submission_json_from_body(body) else {
            continue;
        };
        let issue_number = issue.get("number").and_then(|v| v.as_u64()).unwrap_or(0);
        if issue_number == 0 {
            continue;
        }
        let str_or = |key: &str, fallback: &str| {
            meta.get(key)
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(fallback)
                .to_string()
        };
        let plugin_id = str_or("pluginId", "");
        let download_url = str_or("downloadUrl", "");
        if plugin_id.is_empty() || download_url.is_empty() {
            continue;
        }

        items.push(PluginSubmissionItem {
            source_target_id: target.id.clone(),
            source_target_name: target.name.clone(),
            provider: target.provider.clone(),
            owner: target.owner.clone(),
            repo: target.repo.clone(),
            issue_number,
            issue_url: issue
                .get("html_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            title: issue
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            issue_author: issue
                .get("user")
                .and_then(|u| u.get("login"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string(),
            created_at: issue
                .get("created_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            plugin_id: plugin_id.clone(),
            plugin_name: str_or("pluginName", &plugin_id),
            version: str_or("version", "1.0.0"),
            description: str_or("description", ""),
            author: str_or("author", "Community"),
            category: str_or("category", "扩展工具"),
            icon: meta
                .get("icon")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            kind: str_or("kind", "hybrid"),
            platform: str_or("platform", "windows"),
            download_url,
            sha256: meta
                .get("sha256")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty()),
            changelog: str_or("changelog", ""),
            open_source: meta
                .get("openSource")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            distribution: str_or("distribution", "precompiled"),
            repo_url: meta
                .get("repoUrl")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        });
    }
    Ok(items)
}

fn token_has_repo_write_permission(client: &Client, target: &PublisherTarget) -> bool {
    let tok = target.token.trim();
    if tok.is_empty() || target.owner.trim().is_empty() || target.repo.trim().is_empty() {
        return false;
    }
    if target.provider.eq_ignore_ascii_case("gitee") {
        let url = format!(
            "https://gitee.com/api/v5/repos/{}/{}",
            target.owner.trim(),
            target.repo.trim()
        );
        let Ok(resp) = client.get(&url).query(&[("access_token", tok)]).send() else {
            return false;
        };
        if !resp.status().is_success() {
            return false;
        }
        let Ok(val) = resp.json::<Value>() else {
            return false;
        };
        // Gitee returns `permission: { push, admin }`
        let perm = val.get("permission").or_else(|| val.get("permissions"));
        perm.and_then(|p| {
            let push = p.get("push").and_then(|v| v.as_bool()).unwrap_or(false);
            let admin = p.get("admin").and_then(|v| v.as_bool()).unwrap_or(false);
            Some(push || admin)
        })
        .unwrap_or(false)
    } else {
        let url = format!(
            "https://api.github.com/repos/{}/{}",
            target.owner.trim(),
            target.repo.trim()
        );
        let Ok(resp) = client
            .get(&url)
            .bearer_auth(tok)
            .header("Accept", "application/vnd.github+json")
            .send()
        else {
            return false;
        };
        if !resp.status().is_success() {
            return false;
        }
        let Ok(val) = resp.json::<Value>() else {
            return false;
        };
        // GitHub returns `permissions: { admin, maintain, push }`
        val.get("permissions")
            .and_then(|p| {
                let push = p.get("push").and_then(|v| v.as_bool()).unwrap_or(false);
                let maintain = p.get("maintain").and_then(|v| v.as_bool()).unwrap_or(false);
                let admin = p.get("admin").and_then(|v| v.as_bool()).unwrap_or(false);
                Some(push || maintain || admin)
            })
            .unwrap_or(false)
    }
}

/// Returns the IDs of configured publisher targets for which the local Token
/// actually has push/maintain/admin permission on GitHub or Gitee.
pub fn list_manageable_target_ids() -> Vec<String> {
    let config = plugin_publisher::get_publisher_config();
    let candidates: Vec<PublisherTarget> = config
        .targets
        .into_iter()
        .filter(|t| !t.token.trim().is_empty())
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let Ok(client) = plugin_publisher::build_http_client() else {
        return Vec::new();
    };
    candidates
        .into_iter()
        .filter(|t| token_has_repo_write_permission(&client, t))
        .map(|t| t.id)
        .collect()
}

pub fn list_pending_submissions(
    target_ids: Option<Vec<String>>,
) -> Result<Vec<PluginSubmissionItem>, String> {
    let config = plugin_publisher::get_publisher_config();
    let targets: Vec<PublisherTarget> = match target_ids.filter(|v| !v.is_empty()) {
        Some(ids) => config
            .targets
            .into_iter()
            .filter(|t| ids.contains(&t.id))
            .collect(),
        None => config.targets.into_iter().filter(|t| t.enabled).collect(),
    };
    if targets.is_empty() {
        return Ok(Vec::new());
    }

    let client = plugin_publisher::build_http_client()?;
    let mut all = Vec::new();
    let mut errs = Vec::new();
    for target in &targets {
        match fetch_issues_for_target(&client, target) {
            Ok(mut list) => all.append(&mut list),
            Err(e) => errs.push(e),
        }
    }
    if all.is_empty() && !errs.is_empty() {
        return Err(errs.join("\n"));
    }
    Ok(all)
}

pub fn download_submission_for_review(
    download_url: &str,
    expected_sha256: Option<&str>,
    plugin_id: &str,
    version: &str,
) -> Result<ReviewDownloadResult, String> {
    let trimmed = download_url.trim();
    if trimmed.is_empty() {
        return Err("申请未提供下载直链".into());
    }
    let client = plugin_publisher::build_http_client()?;
    let resp = client
        .get(trimmed)
        .send()
        .map_err(|e| format!("下载待审核插件包失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "下载待审核插件包失败，服务端返回状态码 {}",
            resp.status()
        ));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| format!("读取待审核插件包数据失败: {e}"))?;

    let actual_sha = plugin_market::sha256_hex(&bytes);
    let sha_matched = match expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
        Some(exp) => {
            let norm = exp
                .strip_prefix("sha256:")
                .or_else(|| exp.strip_prefix("SHA256:"))
                .unwrap_or(exp)
                .trim()
                .to_ascii_lowercase();
            actual_sha == norm
        }
        None => true,
    };

    let dir = reviews_root_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建审核目录失败: {e}"))?;
    let file_name = format!(
        "{}-v{}-review.dtplugin",
        sanitize_filename_part(plugin_id),
        sanitize_filename_part(version)
    );
    let out_path = dir.join(file_name);
    fs::write(&out_path, &bytes).map_err(|e| format!("写入审核安装包失败: {e}"))?;

    Ok(ReviewDownloadResult {
        file_path: out_path.to_string_lossy().into_owned(),
        size_bytes: bytes.len() as u64,
        sha256: actual_sha,
        sha256_matched: sha_matched,
    })
}

fn comment_and_close_issue(
    client: &Client,
    target: &PublisherTarget,
    issue_number: u64,
    comment: &str,
    result_label: &str,
) {
    if target.token.trim().is_empty() {
        return;
    }
    if target.provider.eq_ignore_ascii_case("gitee") {
        let base = format!(
            "https://gitee.com/api/v5/repos/{}/{}/issues",
            target.owner, target.repo
        );
        let _ = client
            .post(format!("{base}/{issue_number}/comments"))
            .json(&json!({
                "access_token": target.token,
                "body": comment
            }))
            .send();
        let _ = client
            .patch(format!(
                "https://gitee.com/api/v5/repos/{}/issues/{issue_number}",
                target.owner
            ))
            .json(&json!({
                "access_token": target.token,
                "repo": target.repo,
                "state": "closed",
                "labels": format!("{SUBMISSION_LABEL},{result_label}")
            }))
            .send();
    } else {
        let base = format!(
            "https://api.github.com/repos/{}/{}/issues/{issue_number}",
            target.owner, target.repo
        );
        let _ = client
            .post(format!("{base}/comments"))
            .bearer_auth(&target.token)
            .header("Accept", "application/vnd.github+json")
            .json(&json!({ "body": comment }))
            .send();
        let _ = client
            .patch(&base)
            .bearer_auth(&target.token)
            .header("Accept", "application/vnd.github+json")
            .json(&json!({
                "state": "closed",
                "labels": [SUBMISSION_LABEL, result_label]
            }))
            .send();
    }
}

pub fn approve_and_merge_submission(
    req: ApproveSubmissionRequest,
) -> Result<Vec<PublishTargetResult>, String> {
    let config = plugin_publisher::get_publisher_config();
    let publish_targets: Vec<PublisherTarget> = config
        .targets
        .iter()
        .filter(|t| req.publish_target_ids.contains(&t.id))
        .cloned()
        .collect();
    if publish_targets.is_empty() {
        return Err("请至少选择一个要合并发布的目标市场源".into());
    }

    let source_target = config
        .targets
        .iter()
        .find(|t| t.id == req.submission_target_id)
        .cloned();

    // Download & strictly verify SHA-256
    let dl = download_submission_for_review(
        &req.download_url,
        req.expected_sha256.as_deref(),
        &req.plugin_id,
        &req.version,
    )?;
    if !dl.sha256_matched {
        return Err(format!(
            "审核拦截：安装包 SHA-256 校验不匹配（实际 {}），已阻止合并发布",
            dl.sha256
        ));
    }

    let file_bytes = fs::read(&dl.file_path).map_err(|e| format!("读取审核包失败: {e}"))?;
    let plat_tag = if req.platform == "*" {
        "universal".to_string()
    } else {
        sanitize_filename_part(&req.platform)
    };
    let asset_name = format!(
        "{}-v{}-{plat_tag}.dtplugin",
        sanitize_filename_part(&req.plugin_id),
        sanitize_filename_part(&req.version)
    );

    let fake_record = PluginRecord {
        manifest_version: 2,
        id: req.plugin_id.clone(),
        name: req.plugin_name.clone(),
        version: req.version.clone(),
        description: req.description.clone(),
        author: req.author.clone(),
        kind: req.kind.clone(),
        category: req.category.clone(),
        builtin: false,
        enabled: true,
        icon: req.icon.clone(),
        order: 100,
        nav_label: None,
        ui: None,
        platforms: vec![req.platform.clone()],
        supported_on_current_os: true,
        current_os: current_os_name().into(),
        tags: vec![],
        permissions: vec![],
        entry_command: None,
        entry_commands: None,
        persistent: false,
        auto_start: false,
        actions: vec![],
        settings_schema: vec![],
        plugin_dir: None,
        open_source: Some(req.open_source),
        distribution: Some(req.distribution.clone()),
        homepage: None,
        repo_url: req.repo_url.clone(),
    };

    let pkg_meta = PluginPackageResult {
        output_path: dl.file_path,
        size_bytes: dl.size_bytes,
        plugin_id: req.plugin_id.clone(),
        version: req.version.clone(),
        sha256: Some(dl.sha256.clone()),
    };

    let client = plugin_publisher::build_http_client()?;
    let results: Vec<PublishTargetResult> = publish_targets
        .iter()
        .map(|target| {
            plugin_publisher::publish_to_single_target(
                &client,
                target,
                &fake_record,
                &pkg_meta,
                &asset_name,
                &file_bytes,
                &req.platform,
                &req.changelog,
                true,
            )
        })
        .collect();

    // If at least one publish target succeeded, comment and close the original Issue
    let ok_names: Vec<String> = results
        .iter()
        .filter(|r| r.ok)
        .map(|r| format!("{} ({})", r.target_name, r.provider))
        .collect();

    if !ok_names.is_empty() {
        if let Some(src) = source_target.as_ref() {
            let comment = format!(
                "✅ **审核通过并已合并发布！**\n\n- 插件：`{}` v`{}`\n- 已同步市场源：{}\n- SHA-256：`{}`",
                req.plugin_id,
                req.version,
                ok_names.join("、"),
                dl.sha256
            );
            comment_and_close_issue(&client, src, req.issue_number, &comment, "approved");
        }
    }

    Ok(results)
}

pub fn reject_submission(req: RejectSubmissionRequest) -> Result<(), String> {
    let config = plugin_publisher::get_publisher_config();
    let target = config
        .targets
        .into_iter()
        .find(|t| t.id == req.submission_target_id)
        .ok_or_else(|| "未找到对应的市场仓库配置".to_string())?;
    if target.token.trim().is_empty() {
        return Err("该仓库未配置管理员 Token，无法关闭 Issue".into());
    }
    let client = plugin_publisher::build_http_client()?;
    let reason = if req.reason.trim().is_empty() {
        "未通过安全或规范审核"
    } else {
        req.reason.trim()
    };
    let comment = format!("❌ **审核未通过，已关闭申请。**\n\n- 原因：{reason}");
    comment_and_close_issue(&client, &target, req.issue_number, &comment, "rejected");
    Ok(())
}

pub fn install_reviewed_package_locally(file_path: &str) -> Result<Vec<PluginRecord>, String> {
    let p = Path::new(file_path);
    if !p.is_file() {
        return Err(format!("审核包不存在: {}", p.display()));
    }
    plugin_market::install_plugin_from_local_package(file_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_plugin() -> PluginRecord {
        PluginRecord {
            manifest_version: 2,
            id: "com.community.demo".into(),
            name: "社区演示插件".into(),
            version: "1.0.0".into(),
            description: "Demo".into(),
            author: "Alice".into(),
            kind: "hybrid".into(),
            category: "效率工具".into(),
            builtin: false,
            enabled: true,
            icon: Some("puzzle".into()),
            order: 100,
            nav_label: None,
            ui: None,
            platforms: vec!["windows".into()],
            supported_on_current_os: true,
            current_os: "windows".into(),
            tags: vec![],
            permissions: vec![],
            entry_command: None,
            entry_commands: None,
            persistent: false,
            auto_start: false,
            actions: vec![],
            settings_schema: vec![],
            plugin_dir: None,
            open_source: Some(false),
            distribution: Some("precompiled".into()),
            homepage: None,
            repo_url: None,
        }
    }

    #[test]
    fn submission_markdown_roundtrips_json_block() {
        let md = format_submission_markdown(
            &demo_plugin(),
            "windows",
            "https://example.com/demo.dtplugin",
            "AABBCC",
            "Initial release",
        );
        let parsed = parse_submission_json_from_body(&md).expect("should parse json block");
        assert_eq!(parsed["pluginId"], "com.community.demo");
        assert_eq!(parsed["downloadUrl"], "https://example.com/demo.dtplugin");
        assert_eq!(parsed["sha256"], "aabbcc");
        assert_eq!(parsed["platform"], "windows");
    }

    #[test]
    fn prefilled_issue_url_supports_github_and_gitee() {
        let gh = build_prefilled_issue_url("github", "octo", "market", "hi", "body");
        assert!(gh.starts_with("https://github.com/octo/market/issues/new?labels=plugin-submission"));

        let gitee = build_prefilled_issue_url("gitee", "alice", "market", "hi", "body");
        assert!(gitee.starts_with("https://gitee.com/alice/market/issues/new?issue[title]="));
    }
}
