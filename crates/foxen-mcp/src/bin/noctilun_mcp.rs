use foxen_core::Storage;
use foxen_mcp::{JsonRpcRequest, McpHostBridge, NoctilunMcpHub, StandaloneMcpBridge};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

fn arg_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let db_path = arg_value(&args, "--db")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("noctilun_data.db"));
    let plugins_dir = arg_value(&args, "--plugins")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("plugins"));

    let storage = Storage::open(&db_path).unwrap_or_else(|_| {
        Storage::open_in_memory().expect("Failed to open Noctilun SQLite storage")
    });
    let bridge: Arc<dyn McpHostBridge> = Arc::new(StandaloneMcpBridge::new(storage, plugins_dir));
    let hub = NoctilunMcpHub::new(bridge);

    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<JsonRpcRequest>(trimmed) else {
            let err_json = r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#;
            stdout.write_all(err_json.as_bytes()).await?;
            stdout.write_all(b"\n").await?;
            stdout.flush().await?;
            continue;
        };

        if let Some(resp) = hub.handle_json_rpc(req).await {
            let mut out = serde_json::to_string(&resp)?;
            out.push('\n');
            stdout.write_all(out.as_bytes()).await?;
            stdout.flush().await?;
        }
    }

    Ok(())
}
