//! File listing and Filee are scoped to the canonical root passed to atlas-agent.
use std::{path::{Component, Path, PathBuf}, process::Stdio};

use rf_app::filee::cli;
use serde_json::{Value, json};

pub(super) fn resolve(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    if relative.is_empty() || relative.contains([':', '\0', '*', '?']) ||
        path.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err("Use a relative path inside the configured root".into());
    }
    // Reject links to another directory even when the input contains no '..'.
    let resolved = root.join(path).canonicalize().map_err(|_| "Path unavailable")?;
    if !resolved.starts_with(root) { return Err("Outside configured root".into()); }
    Ok(resolved)
}

pub(super) fn folder(root: &Path, relative: &str) -> Result<Value, String> {
    let dir = resolve(root, relative)?;
    let mut entries = vec![];
    let total = rf_win::listing::list_dir(&dir, 256, &|| false, &mut |batch| {
        for e in batch.into_iter().take(200 - entries.len()) {
            entries.push(json!({"name":e.name.as_ref(),"directory":e.is_dir(),"bytes":e.size}));
        }
    }).map_err(|e| format!("{e:?}"))?;
    Ok(json!({"entries":entries,"total":total,"truncated":total > entries.len()}))
}

fn run(args: &[&str]) -> Result<Value, String> {
    let result = cli().and_then(|mut cmd| cmd.args(args).arg("--json")
        .stdin(Stdio::null()).stderr(Stdio::null()).output()).map_err(|e| e.to_string())?;
    let data: Value = serde_json::from_slice(&result.stdout).map_err(|_| format!("Filee returned no usable result ({})", result.status))?;
    if !result.status.success() {
        return Err(data["error"].as_str().or_else(|| data["files"][0]["error"].as_str())
            .unwrap_or("Filee conversion failed. Check the source format and required engines.").to_owned());
    }
    Ok(data)
}

// Windows canonicalization adds a verbatim prefix whose question mark Filee interprets as a glob.
fn local(path: &Path) -> Result<&str, String> {
    let full = path.to_str().ok_or("Invalid Unicode path")?;
    let dos = full.strip_prefix(r"\\?\").unwrap_or(full);
    if dos.as_bytes().get(1..3) != Some(b":\\") || dos.contains(['*','?']) {
        return Err("Only local files are supported".into());
    }
    Ok(dos)
}

pub(super) fn filee(root: &Path, args: &Value, convert: bool) -> Result<Value, String> {
    let expected = if convert { 2 } else { 1 };
    if !args.as_object().is_some_and(|o| o.len() == expected) { return Err("Unexpected Filee arguments".into()); }
    let relative = args["path"].as_str().ok_or("Expected path")?;
    let source = resolve(root, relative)?;
    if !source.is_file() { return Err("Expected a file".into()); }
    let input = local(&source)?;
    let ext = source.extension().and_then(|e| e.to_str()).ok_or("No file extension")?;
    if ext.starts_with('-') { return Err("Unsupported extension".into()); }
    let info = run(&["formats",ext])?;
    if !convert { return Ok(info); }
    let to = args["to"].as_str().ok_or("Expected target format")?.to_ascii_lowercase();
    let to = match to.as_str() { "jpeg" => "jpg", "tif" => "tiff", _ => to.as_str() };
    if !info["targets"].as_array().is_some_and(|a| a.iter().any(|t| t == to)) {
        if let Some(needs) = info["needsEngines"].get(to) { return Err(format!("Filee needs additional engines: {needs}")); }
        return Err("Target not available. Check filee_formats first.".into());
    }
    let parent = source.parent().ok_or("Missing output folder")?;
    let result = run(&["convert",input,"--to",to,"--output",local(parent)?,"--quiet"])?;
    if result["converted"] != 1 || result["failed"] != 0 || result["skipped"] != 0 {
        return Err("Filee did not convert the requested file".into());
    }
    let mut outputs = Vec::new();
    for raw in result["files"][0]["outputs"].as_array().ok_or("No output reported")? {
        let path = Path::new(raw.as_str().ok_or("Invalid Filee result")?).canonicalize().map_err(|_| "Filee output missing")?;
        let relative = path.strip_prefix(root).map_err(|_| "Unexpected Filee output")?;
        let metadata = path.metadata().map_err(|e| e.to_string())?;
        if path == source || !metadata.is_file() { return Err("Unexpected Filee output".into()); }
        outputs.push(json!({"path":relative,"bytes":metadata.len()}));
    }
    if outputs.is_empty() { return Err("Filee created no output".into()); }
    Ok(json!({"source":relative,"target":to,"outputs":outputs}))
}
