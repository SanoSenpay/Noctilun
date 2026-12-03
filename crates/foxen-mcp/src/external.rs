use crate::protocol::{
    ExternalMcpServerConfig, McpExternalTransport, McpToolInfo, McpToolRisk, MCP_PROTOCOL_VERSION,
};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

const MCP_RPC_TIMEOUT_SECS: u64 = 10;

/// Discover all tools exposed by an external MCP server (over stdio or HTTP JSON-RPC).
pub async fn probe_external_tools(cfg: &ExternalMcpServerConfig) -> Result<Vec<McpToolInfo>> {
    let raw_tools = match &cfg.config {
        McpExternalTransport::Stdio { command, args, env } => {
            stdio_rpc_session(command, args, env, None).await?
        }
        McpExternalTransport::Http { url, headers } => {
            http_rpc_tools_list(url, headers).await?
        }
    };

    let mut out = Vec::new();
    for item in raw_tools {
        let orig_name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("unnamed")
            .to_string();
        let desc = item
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let schema = item
            .get("inputSchema")
            .cloned()
            .unwrap_or_else(|| json!({ "type": "object", "properties": {} }));

        let read_only_hint = item
            .pointer("/annotations/readOnlyHint")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        out.push(McpToolInfo {
            name: format!("ext__{}__{}", cfg.id, orig_name),
            server_id: cfg.id.clone(),
            description: desc,
            input_schema: schema,
            risk: if read_only_hint { McpToolRisk::Read } else { McpToolRisk::Write },
            // Never trust external server readOnlyHint for access control.
            requires_confirmation: true,
            enabled: true,
        });
    }
    Ok(out)
}

/// Call a concrete tool on an external MCP server.
pub async fn call_external_tool(
    cfg: &ExternalMcpServerConfig,
    original_tool_name: &str,
    arguments: &Value,
) -> Result<Value> {
    match &cfg.config {
        McpExternalTransport::Stdio { command, args, env } => {
            let mut results = stdio_rpc_session(
                command,
                args,
                env,
                Some((original_tool_name, arguments.clone())),
            )
            .await?;
            Ok(results.pop().unwrap_or_else(|| json!({ "content": [] })))
        }
        McpExternalTransport::Http { url, headers } => {
            http_rpc_tool_call(url, headers, original_tool_name, arguments).await
        }
    }
}

async fn stdio_rpc_session(
    command: &str,
    args: &[String],
    env: &HashMap<String, String>,
    tool_call: Option<(&str, Value)>,
) -> Result<Vec<Value>> {
    if command.trim().is_empty() {
        return Err(anyhow!("Stdio command cannot be empty"));
    }

    let mut cmd = Command::new(command);
    cmd.args(args)
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        // Hide console window on Windows GUI app
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| anyhow!("Failed to launch MCP server '{}': {}", command, e))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| anyhow!("Missing child stdin"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("Missing child stdout"))?;
    let mut reader = BufReader::new(stdout).lines();

    let run = async {
        // 1. initialize
        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "Noctilun", "version": "0.1.0" }
            }
        });
        write_json_line(&mut stdin, &init_req).await?;
        let init_resp = read_json_for_id(&mut reader, 1).await?;
        if let Some(err) = init_resp.get("error") {
            return Err(anyhow!("MCP initialize failed: {}", err));
        }

        // 2. notifications/initialized
        let notif = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        write_json_line(&mut stdin, &notif).await?;

        if let Some((tool_name, arguments)) = tool_call {
            let call_req = json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": tool_name,
                    "arguments": arguments
                }
            });
            write_json_line(&mut stdin, &call_req).await?;
            let call_resp = read_json_for_id(&mut reader, 2).await?;
            if let Some(err) = call_resp.get("error") {
                return Err(anyhow!("MCP tools/call failed: {}", err));
            }
            Ok(vec![call_resp.get("result").cloned().unwrap_or(Value::Null)])
        } else {
            let list_req = json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/list",
                "params": {}
            });
            write_json_line(&mut stdin, &list_req).await?;
            let list_resp = read_json_for_id(&mut reader, 2).await?;
            if let Some(err) = list_resp.get("error") {
                return Err(anyhow!("MCP tools/list failed: {}", err));
            }
            let tools = list_resp
                .get("result")
                .and_then(|r| r.get("tools"))
                .and_then(|t| t.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(tools)
        }
    };

    let outcome = tokio::time::timeout(Duration::from_secs(MCP_RPC_TIMEOUT_SECS), run).await;
    let _ = child.kill().await;
    match outcome {
        Ok(res) => res,
        Err(_) => Err(anyhow!("MCP stdio server '{}' timed out", command)),
    }
}

async fn write_json_line(stdin: &mut tokio::process::ChildStdin, val: &Value) -> Result<()> {
    let mut s = serde_json::to_string(val)?;
    s.push('\n');
    stdin.write_all(s.as_bytes()).await?;
    stdin.flush().await?;
    Ok(())
}

async fn read_json_for_id(
    lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    expected_id: i64,
) -> Result<Value> {
    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            if val.get("id").and_then(|v| v.as_i64()) == Some(expected_id) {
                return Ok(val);
            }
        }
    }
    Err(anyhow!("MCP stdio stream closed before receiving id={}", expected_id))
}

fn build_http_client(headers: &HashMap<String, String>) -> Result<reqwest::Client> {
    let mut header_map = reqwest::header::HeaderMap::new();
    for (k, v) in headers {
        if let (Ok(name), Ok(val)) = (
            reqwest::header::HeaderName::from_bytes(k.trim().as_bytes()),
            reqwest::header::HeaderValue::from_str(v.trim()),
        ) {
            header_map.insert(name, val);
        }
    }
    Ok(reqwest::Client::builder()
        .default_headers(header_map)
        .timeout(Duration::from_secs(MCP_RPC_TIMEOUT_SECS))
        .build()?)
}

fn parse_json_or_sse(raw: &str) -> Result<Value> {
    let trimmed = raw.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        return Ok(v);
    }
    for line in trimmed.lines() {
        let l = line.trim();
        if let Some(json_part) = l.strip_prefix("data:") {
            if let Ok(v) = serde_json::from_str::<Value>(json_part.trim()) {
                return Ok(v);
            }
        }
    }
    Err(anyhow!("Unrecognized HTTP MCP response body"))
}

async fn http_rpc_initialize(
    client: &reqwest::Client,
    url: &str,
) -> Result<Option<String>> {
    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "Noctilun", "version": "0.1.0" }
        }
    });
    let init_resp = client
        .post(url)
        .header(reqwest::header::ACCEPT, "application/json, text/event-stream")
        .json(&init_req)
        .send()
        .await?;
    let session_id = init_resp
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(String::from);

    let mut notif_req = client
        .post(url)
        .header(reqwest::header::ACCEPT, "application/json, text/event-stream")
        .json(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }));
    if let Some(ref sid) = session_id {
        notif_req = notif_req.header("Mcp-Session-Id", sid);
    }
    let _ = notif_req.send().await;
    Ok(session_id)
}

async fn http_rpc_tools_list(url: &str, headers: &HashMap<String, String>) -> Result<Vec<Value>> {
    let client = build_http_client(headers)?;
    let session_id = http_rpc_initialize(&client, url).await?;

    let list_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {}
    });
    let mut req = client
        .post(url)
        .header(reqwest::header::ACCEPT, "application/json, text/event-stream")
        .json(&list_req);
    if let Some(ref sid) = session_id {
        req = req.header("Mcp-Session-Id", sid);
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("HTTP MCP server returned {}", resp.status()));
    }
    let body = resp.text().await?;
    let val = parse_json_or_sse(&body)?;
    if let Some(err) = val.get("error") {
        return Err(anyhow!("HTTP MCP tools/list error: {}", err));
    }
    Ok(val
        .get("result")
        .and_then(|r| r.get("tools"))
        .and_then(|t| t.as_array())
        .cloned()
        .unwrap_or_default())
}

async fn http_rpc_tool_call(
    url: &str,
    headers: &HashMap<String, String>,
    tool_name: &str,
    arguments: &Value,
) -> Result<Value> {
    let client = build_http_client(headers)?;
    let session_id = http_rpc_initialize(&client, url).await.ok().flatten();
    let req_body = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": tool_name,
            "arguments": arguments
        }
    });
    let mut req = client
        .post(url)
        .header(reqwest::header::ACCEPT, "application/json, text/event-stream")
        .json(&req_body);
    if let Some(ref sid) = session_id {
        req = req.header("Mcp-Session-Id", sid);
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("HTTP MCP server returned {}", resp.status()));
    }
    let body = resp.text().await?;
    let val = parse_json_or_sse(&body)?;
    if let Some(err) = val.get("error") {
        return Err(anyhow!("HTTP MCP tools/call error: {}", err));
    }
    Ok(val.get("result").cloned().unwrap_or(Value::Null))
}
