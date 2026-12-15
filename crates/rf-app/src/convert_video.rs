//! The rustyfiles CLI runs one Media Foundation helper per video.
//!
//! The new file is made empty here first (`rf_convert::video::reserve_new`: a name that is taken gets a number, a file is never
//! replaced) and the helper fills it; it is removed again when the helper fails, crashes, hangs or is stopped.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use rf_convert::video::{VideoJob, VideoOptions, VideoTarget};

use crate::t;

/// A helper that says nothing for this long is stuck (a driver that hangs) and is ended. Progress comes with every few pictures, so a
/// healthy encoder never stays quiet near this long.
const SILENCE: Duration = Duration::from_secs(180);

/// A conversion that was stopped by the user (not a failure).
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// What the helper's output says.
#[derive(Debug, PartialEq)]
enum Line {
    Progress(u32),
    Note(String),
    Done,
    Failed(String),
}

fn parse_line(line: &str) -> Option<Line> {
    let line = line.trim_end();
    if line == "OK" {
        return Some(Line::Done);
    }
    let (kind, rest) = line.split_once(' ')?;
    match kind {
        "P" => Some(Line::Progress(rest.trim().parse::<u32>().ok()?.min(1000))),
        "N" => Some(Line::Note(rest.to_string())),
        "E" => Some(Line::Failed(rest.to_string())),
        _ => None,
    }
}

/// Converts one video: `source` into `target`, next to it. `progress(permille)` is told how far the file is. Gives the new file.
/// `cancel` set stops it at once (the helper is ended and the half file removed; the error is [`Cancelled`]).
pub fn convert_one(source: &Path, target: VideoTarget, options: &VideoOptions, cancel: &AtomicBool, progress: &dyn Fn(u32)) -> anyhow::Result<PathBuf> {
    let dir = source.parent().ok_or_else(|| anyhow::anyhow!("{} has no folder", source.display()))?;
    let dest = rf_convert::video::reserve_new(dir, &rf_convert::target_name(source, target.ext()))?;
    let result = run_helper(&VideoJob { source: source.to_path_buf(), dest: dest.clone(), target, options: *options }, cancel, progress);
    match result {
        Ok(()) => Ok(dest),
        Err(e) => {
            // (the half file is never left: the name was ours, so removing it takes nobody's file)
            let _ = std::fs::remove_file(&dest);
            Err(e)
        }
    }
}

fn run_helper(job: &VideoJob, cancel: &AtomicBool, progress: &dyn Fn(u32)) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe()?;
    let mut child = Command::new(exe)
        .arg(crate::convert_video_helper::ARG)
        .args(job.to_args())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    let stdout = child.stdout.take().ok_or_else(|| anyhow::anyhow!("no pipe to the converter"))?;
    let (tx, rx) = std::sync::mpsc::channel::<Line>();
    std::thread::Builder::new().name("rf-convert-video-reader".into()).spawn(move || {
        // ends with the helper: its output closes
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if let Some(l) = parse_line(&line) {
                if tx.send(l).is_err() {
                    break;
                }
            }
        }
    })?;
    let mut last_heard = Instant::now();
    let outcome: anyhow::Result<()> = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err(Cancelled.into());
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Line::Progress(p)) => {
                last_heard = Instant::now();
                progress(p);
            }
            Ok(Line::Note(n)) => {
                last_heard = Instant::now();
                log::warn!("convert {}: {n}", job.source.display());
            }
            Ok(Line::Done) => break Ok(()),
            Ok(Line::Failed(why)) => break Err(anyhow::anyhow!("{why}")),
            Err(RecvTimeoutError::Timeout) => {
                if last_heard.elapsed() > SILENCE {
                    break Err(anyhow::anyhow!("{}", t!("Dönüştürücü yanıt vermedi ve sonlandırıldı")));
                }
            }
            // the output closed with no word of the end: the helper crashed (a driver, a decoder)
            Err(RecvTimeoutError::Disconnected) => break Err(anyhow::anyhow!("{}", t!("Dönüştürücü beklenmedik biçimde kapandı"))),
        }
    };
    if outcome.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    outcome
}

/// Converts `sources` one after another. `progress(permille of the whole, name of the file)`. A cancel ends the loop at once: the
/// files not begun are not among the outcomes.
pub fn convert_all(
    sources: &[PathBuf],
    target: VideoTarget,
    options: &VideoOptions,
    cancel: &AtomicBool,
    progress: &dyn Fn(u32, &str),
) -> Vec<(PathBuf, anyhow::Result<PathBuf>)> {
    let n = sources.len().max(1) as u32;
    let mut out = Vec::new();
    for (i, source) in sources.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let name = rf_core::history::display_name(source);
        let i = i as u32;
        progress(i * 1000 / n, &name);
        let r = if rf_convert::is_video(&rf_convert::ext_of(source)) {
            convert_one(source, target, options, cancel, &|p| progress((i * 1000 + p) / n, &name))
        } else {
            Err(anyhow::anyhow!("not a video the converter takes"))
        };
        let stopped = r.as_ref().err().is_some_and(|e| e.downcast_ref::<Cancelled>().is_some());
        if stopped {
            break;
        }
        out.push((source.clone(), r));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helpers_lines_are_read() {
        assert_eq!(parse_line("P 250\r\n"), Some(Line::Progress(250)));
        assert_eq!(parse_line("P 99999"), Some(Line::Progress(1000)), "never past the end");
        assert_eq!(parse_line("OK\n"), Some(Line::Done));
        assert_eq!(parse_line("E the file is broken"), Some(Line::Failed("the file is broken".into())));
        assert_eq!(parse_line("N no sound"), Some(Line::Note("no sound".into())));
        assert_eq!(parse_line("hello"), None);
        assert_eq!(parse_line("P x"), None);
    }
}
