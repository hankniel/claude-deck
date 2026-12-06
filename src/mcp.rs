//! `claude-deck mcp`: a small MCP server (JSON-RPC over stdio) that lets an agent ask the Code
//! Atlas about the code's structure — where a name is defined, who calls it, what it calls, how
//! the modules depend on each other — instead of reading whole files to find out.

use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn tools() -> Value {
    let name_tool = |n: &str, d: &str| {
        json!({
            "name": n,
            "description": d,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "Function, method, type or dbt model name"},
                    "dir": {"type": "string", "description": "Folder to index (default: the session's working folder)"}
                },
                "required": ["name"]
            }
        })
    };
    json!([
        {
            "name": "atlas_summary",
            "description": "Modules of the code base with their file and symbol counts, and how many calls go between modules. Read from the code, no LLM.",
            "inputSchema": {"type": "object", "properties": {"dir": {"type": "string"}}}
        },
        name_tool("atlas_find", "Where a name is defined: file:line and its declaration."),
        name_tool("atlas_callers", "Functions that call this name (file:line each), found in the code by name."),
        name_tool("atlas_callees", "Functions this name calls (file:line each), found in the code by name.")
    ])
}

fn call(name: &str, args: &Value) -> String {
    let dir = args
        .get("dir")
        .and_then(|d| d.as_str())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let target = args.get("name").and_then(|n| n.as_str()).unwrap_or("");
    let what = match name {
        "atlas_find" => "find",
        "atlas_callers" => "callers",
        "atlas_callees" => "callees",
        _ => "summary",
    };
    crate::atlas::report(&dir, what, target)
}

/// Answer one JSON-RPC message; None for notifications.
pub fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let result = match method {
        "initialize" => json!({
            "protocolVersion": msg.pointer("/params/protocolVersion").and_then(|v| v.as_str()).unwrap_or("2024-11-05"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "claude-deck-atlas", "version": env!("CARGO_PKG_VERSION")}
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = msg.pointer("/params/name").and_then(|v| v.as_str()).unwrap_or("");
            let args = msg.pointer("/params/arguments").cloned().unwrap_or(json!({}));
            json!({ "content": [{ "type": "text", "text": call(name, &args) }] })
        }
        _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("unknown method {method}")}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

pub fn serve() -> anyhow::Result<()> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(reply) = handle(&msg) {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol() {
        let init = handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}})).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert!(handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
        let list = handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 4);
        let dir = std::env::temp_dir().join(format!("ccd-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.py"), "def a():\n    return b()\n\ndef b():\n    return 1\n").unwrap();
        let r = handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": {"name": "atlas_callers", "arguments": {"name": "b", "dir": dir.to_string_lossy()}}}))
        .unwrap();
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("a  a.py:1"), "{text}");
        let bad = handle(&json!({"jsonrpc": "2.0", "id": 4, "method": "nope"})).unwrap();
        assert_eq!(bad["error"]["code"], -32601);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
