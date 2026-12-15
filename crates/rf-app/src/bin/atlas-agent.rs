//! Local read-only MCP server. No GUI startup, network listener or shell execution.
use std::io::{self, BufRead, Write};
use std::path::{Component, Path};
use rf_app::cleanup::{self, Kind};
use rf_win::containers::{self, Engine};
use serde_json::{Value, json};

fn tools() -> Value {
    let tool = |name: &str, description: &str, key: &str, schema: Value| json!({
        "name":name, "description":description,
        "inputSchema":{"type":"object","properties":{(key):schema},"required":[key],"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}
    });
    let mut list = vec![
        tool("files_list","List up to 200 names and sizes under the configured root. Use . for the root.", "path",json!({"type":"string"})),
        tool("containers_list","List running and stopped local containers, status, images and port mappings. Never starts an engine.", "engine",json!({"type":"string","enum":["kiri","desktop"]})),
        tool("cleanup_preview","Count eligible files and logical bytes, without paths or deletion. Age thresholds: temp 7 days, browser cache 1 day, downloads 30 days.", "category",json!({"type":"string","enum":["temp","cache","downloads"]}))
    ];
    if rf_app::codegraph::enabled() {
        list.push(tool("codegraph_query", "Find symbols in the configured project index. Returns file and line locations.", "symbol", json!({"type":"string","minLength":1,"maxLength":512})));
    }
    json!({"tools":list})
}

fn folder(root: &Path, relative: &str) -> Result<Value, String> {
    let path = Path::new(relative);
    if relative.is_empty() || relative.contains([':', '\0']) ||
        path.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err("Use a relative path inside the configured root".into());
    }
    let dir = root.join(path).canonicalize().map_err(|_| "Folder unavailable")?;
    if !dir.starts_with(root) { return Err("Outside configured root".into()); }
    let mut entries = vec![];
    let total = rf_win::listing::list_dir(&dir, 256, &|| false, &mut |batch| {
        for e in batch.into_iter().take(200 - entries.len()) {
            entries.push(json!({"name":e.name.as_ref(),"directory":e.is_dir(),"bytes":e.size}));
        }
    }).map_err(|e| format!("{e:?}"))?;
    Ok(json!({"entries":entries,"total":total,"truncated":total > entries.len()}))
}

fn call(root: &Path, name: &str, a: &Value) -> Result<Value, String> {
    if !a.as_object().is_some_and(|o| o.len() == 1) { return Err("Expected one argument".into()); }
    match name {
        "codegraph_query" => rf_app::codegraph::query(root, a["symbol"].as_str().ok_or("Expected symbol")?),
        "files_list" => folder(root, a["path"].as_str().ok_or("Expected path")?),
        "containers_list" => {
            let engine = match a["engine"].as_str() {
                Some("kiri") => Engine::Kiri, Some("desktop") => Engine::Desktop,
                _ => return Err("Expected kiri or desktop".into()),
            };
            let rows = containers::list(engine).map_err(|e| e.to_string())?;
            let data: Vec<_> = rows.iter().map(|c| {
                let ports: Vec<_> = c.ports.iter().flatten().filter_map(|p| p.public_port.map(|host|
                    json!({"host":host,"container":p.private_port}))).collect();
                json!({"names":c.names,"image":c.image,"state":c.state,"status":c.status,"ports":ports})
            }).collect();
            Ok(json!({"engine":a["engine"],"total":data.len(),"containers":data}))
        }
        "cleanup_preview" => {
            let kind = match a["category"].as_str() {
                Some("temp") => Kind::Temp, Some("cache") => Kind::Cache, Some("downloads") => Kind::Downloads,
                _ => return Err("Expected temp, cache or downloads".into()),
            };
            let report = cleanup::scan(kind, &Default::default());
            Ok(json!({"category":a["category"],"files":report.items.len(),"skipped":report.skipped,
                "bytes":report.items.iter().map(|i| i.bytes).sum::<u64>()}))
        }
        _ => Err("Unknown tool".into()),
    }
}

fn handle(root: &Path, req: Value) -> Option<Value> {
    let id = req.get("id")?;
    let params = &req["params"];
    let error = |code: i32, message: &str| Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}));
    if req["jsonrpc"] != "2.0" { return error(-32600, "Invalid request"); }
    let result = match req["method"].as_str() {
        Some("initialize") => {
            let version = match params["protocolVersion"].as_str() {
                Some(v @ ("2024-11-05" | "2025-03-26" | "2025-06-18")) => v,
                _ => "2025-11-25",
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{}},
                "serverInfo":{"name":"atlas","version":env!("CARGO_PKG_VERSION")}})
        }
        Some("ping") => json!({}),
        Some("tools/list") => tools(),
        Some("tools/call") => {
            let Some(name) = params["name"].as_str() else { return error(-32602, "Missing tool name") };
            if !tools()["tools"].as_array().unwrap().iter().any(|t| t["name"] == name) { return error(-32602, "Unknown tool"); }
            match call(root, name, &params["arguments"]) {
                Ok(data) => json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data}),
                Err(msg) => json!({"isError":true,"content":[{"type":"text","text":msg}]}),
            }
        }
        _ => return error(-32601, "Method not found"),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn main() -> io::Result<()> {
    let root = std::env::args_os().nth(1).ok_or_else(|| io::Error::other("Usage: atlas-agent.exe <folder>"))?;
    let root = Path::new(&root).canonicalize()?;
    if !root.is_dir() { return Err(io::Error::other("Root must be a folder")); }
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let response = match serde_json::from_str(&line?) {
            Ok(req) => handle(&root, req),
            Err(_) => Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})),
        };
        if let Some(value) = response {
            writeln!(out, "{value}")?;
            out.flush()?;
        }
    }
    Ok(())
}
