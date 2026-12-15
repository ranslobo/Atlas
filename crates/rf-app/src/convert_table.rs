//! Legacy --table-helper command. Prints one OK line per output or an ERR line.

use std::path::Path;
use rf_convert::{TableFormat, TableOptions};

pub const ARG: &str = "--table-helper";

pub fn is_arg(first: Option<&str>) -> bool {
    first == Some(ARG)
}

/// Runs the helper (`args` are the words after `--table-helper`); the exit code of the process.
pub fn run(args: &[String]) -> i32 {
    let out = |s: String| {
        use std::io::Write;
        let mut so = std::io::stdout().lock();
        let _ = writeln!(so, "{s}");
        let _ = so.flush();
    };
    let (Some(file), Some(format)) = (args.first(), args.get(1).and_then(|e| TableFormat::of_target_name(e))) else {
        out("ERR the helper was started wrongly".into());
        return 2;
    };
    let options = TableOptions { semicolon: args.iter().any(|a| a == "--semicolon"), compact_json: args.iter().any(|a| a == "--compact") };
    match rf_convert::convert_table_file(Path::new(file), format, &options) {
        Ok(made) => {
            for p in made {
                out(format!("OK {}", p.display()));
            }
            0
        }
        Err(e) => {
            out(format!("ERR {}", format!("{e:#}").replace(['\r', '\n'], " ")));
            1
        }
    }
}
