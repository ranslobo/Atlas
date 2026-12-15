#![windows_subsystem = "windows"]

// Atlas windows run independently. Keep just the existing Win+E handler alive
// between windows, without registering folder verbs or replacing the shell.
use rf_win::{single_instance as instance, winkey::{Combo, KeyService, Posted, HEARTBEAT_EVERY_MS}};
use std::{process::Command, sync::Arc, thread, time::Duration};

const ACTIVE: &str = "atlas-win-e";
const STOP: &str = "atlas-win-e-stop";

fn main() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let atlas = exe.with_file_name("Atlas.exe");
    match std::env::args().nth(1).as_deref() {
        Some("--status") => anyhow::ensure!(instance::is_announced(ACTIVE), "Win+E is off"),
        Some("--stop") => {
            let _signal = instance::announce(STOP).ok_or_else(|| anyhow::anyhow!("already stopping"))?;
            instance::wait_until_gone(ACTIVE);
        }
        Some("--run") => {
            anyhow::ensure!(atlas.is_file(), "Missing Atlas.exe");
            if instance::is_announced(ACTIVE) { return Ok(()); }
            let target = atlas.clone();
            let mut keys = KeyService::system(Arc::new(move |event| {
                if matches!(event, Posted::WinCombo(Combo::Explorer)) {
                    let _ = Command::new(&target).arg("--win-e").spawn();
                }
            }), false);
            keys.set_win_e(true);
            keys.set_wanted(false, false)?;
            let Some(_owner) = instance::announce(ACTIVE) else { return Ok(()) };
            while !instance::is_announced(STOP) && atlas.is_file() {
                keys.heartbeat(false);
                thread::sleep(Duration::from_millis(HEARTBEAT_EVERY_MS));
            }
            keys.stop();
        }
        _ => anyhow::bail!("Expected --run, --stop or --status"),
    }
    Ok(())
}
