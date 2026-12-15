//! Filee portable is the only user-facing converter in Atlas. Never invoke a shell.
use std::{fs, io::{self, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, os::windows::process::CommandExt};
use serde_json::{Value, json};

fn program(name: &str) -> io::Result<Command> {
    let exe = std::env::current_exe()?.with_file_name("Filee").join(name);
    if !exe.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("Missing Filee/{name}. Reinstall Atlas with Filee.")));
    }
    let mut cmd = Command::new(exe);
    cmd.creation_flags(0x08000000);
    Ok(cmd)
}

pub fn cli() -> io::Result<Command> { program("filee-cli.exe") }

pub fn wheel(paths: Vec<PathBuf>) -> io::Result<()> {
    if paths.is_empty() || paths.iter().any(|p| !p.is_absolute() || !p.is_file()) {
        return Err(io::Error::other("Select one or more local files first."));
    }
    let mut cmd = program("Filee.exe")?;
    if paths.iter().map(|p| p.as_os_str().len() + 3).sum::<usize>() < 24_000 {
        cmd.arg("--convert").args(paths).spawn()?;
    } else {
        // The Filee Explorer protocol consumes the UTF-8 list and removes it after reading.
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let list = std::env::temp_dir().join(format!("Filee-convert-{}-{stamp}.txt", std::process::id()));
        let mut f = fs::File::create_new(&list)?;
        let result = (|| {
            for p in paths {
                let path = p.to_str().ok_or_else(|| io::Error::other("Invalid Unicode in path"))?;
                if path.contains(['\n','\r']) { return Err(io::Error::other("Invalid path")); }
                writeln!(f, "{path}")?;
            }
            drop(f);
            cmd.arg("--convert-list").arg(&list).spawn()
        })();
        if let Err(e) = result { let _ = fs::remove_file(list); return Err(e); }
    }
    Ok(())
}

fn run(args: &[&str]) -> Result<Value,String> {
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
fn local(path: &Path) -> Result<&str,String> {
    let full = path.to_str().ok_or("Invalid Unicode path")?;
    let dos = full.strip_prefix(r"\\?\").unwrap_or(full);
    if dos.as_bytes().get(1..3) != Some(b":\\") || dos.contains(['*','?']) {
        return Err("Only local files are supported".into());
    }
    Ok(dos)
}

pub fn agent(root: &Path, args: &Value, convert: bool) -> Result<Value,String> {
    use std::path::Component;
    let obj = args.as_object().ok_or("Expected arguments")?;
    let relative = args["path"].as_str().ok_or("Expected path")?;
    if obj.len() != if convert { 2 } else { 1 } || relative.is_empty() || relative.contains([':', '\0','*','?'])
        || Path::new(relative).components().any(|c| !matches!(c,Component::Normal(_) | Component::CurDir)) {
        return Err("Use one relative file path inside the configured root".into());
    }
    let source = root.join(relative).canonicalize().map_err(|_| "File unavailable")?;
    if !source.starts_with(root) || !source.is_file() { return Err("Not a file within the configured root".into()); }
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
        if path == source || !path.starts_with(root) || !path.is_file() { return Err("Unexpected Filee output".into()); }
        outputs.push(json!({"path":path.strip_prefix(root).unwrap(),"bytes":path.metadata().map_err(|e| e.to_string())?.len()}));
    }
    if outputs.is_empty() { return Err("Filee created no output".into()); }
    Ok(json!({"source":relative,"target":to,"outputs":outputs}))
}
