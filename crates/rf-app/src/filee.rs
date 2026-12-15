//! Filee portable is the only user-facing converter in Atlas. Never invoke a shell.
use std::{fs, io::{self, Write}, path::PathBuf, process::Command, os::windows::process::CommandExt};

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
