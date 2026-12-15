#![windows_subsystem = "windows"]

use std::{env, fs, io::Write, path::PathBuf};

fn main() -> std::io::Result<()> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("convert")) {
        let status = rf_app::filee::cli()?.args(std::env::args_os().skip(1)).status()?;
        std::process::exit(status.code().unwrap_or(1));
    }
    let profile = env::var_os("RUSTYFILES_CONFIG_DIR").map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|d| d.join("Atlas")))
        .ok_or_else(|| std::io::Error::other("Atlas profile directory unavailable"))?;
    fs::create_dir_all(&profile)?;
    match fs::File::create_new(profile.join("settings.toml")) {
        Ok(mut f) => f.write_all(include_bytes!("../../../../atlas-settings.toml"))?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e),
    }
    // Set the upstream compatibility variables before GPUI or worker threads start.
    unsafe {
        env::set_var("RUSTYFILES_CONFIG_DIR", profile);
        env::set_var("RUSTYFILES_MULTI_INSTANCE", "1");
        env::set_var("RUSTYFILES_NO_DOCK", "1");
    }
    rf_app::main();
    Ok(())
}
