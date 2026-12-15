//! Read only. A specific local engine, never a global Docker context or TCP host.
use std::io::{self, Read, Write, BufRead, BufReader};
use std::os::windows::{io::AsRawHandle, fs::OpenOptionsExt};
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::HANDLE, System::Pipes::PeekNamedPipe};
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine { Kiri, Desktop }

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Container {
    pub names: Vec<String>,
    pub image: String,
    pub state: String,
    pub status: String,
    #[serde(default)]
    pub ports: Option<Vec<Port>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Port {
    pub public_port: Option<u16>,
    pub private_port: u16,
}

impl Container {
    pub fn published_ports(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        self.ports.iter().flatten().filter_map(|p| Some((p.public_port?, p.private_port)))
    }
}

struct Pipe(std::fs::File, Instant);

impl Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if Instant::now() > self.1 { return Err(io::ErrorKind::TimedOut.into()); }
            let mut ready = 0;
            // Only reader on this handle. Do not block a pool thread on a hung daemon.
            unsafe { PeekNamedPipe(HANDLE(self.0.as_raw_handle()), None, 0, None, Some(&mut ready), None) }?;
            if ready > 0 { return self.0.read(buf); }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

pub fn list(engine: Engine) -> io::Result<Vec<Container>> {
    let name = match engine {
        Engine::Kiri => r"\\.\pipe\kiri",
        Engine::Desktop => r"\\.\pipe\dockerDesktopLinuxEngine",
    };
    let mut pipe = std::fs::OpenOptions::new().read(true).write(true)
        .security_qos_flags(0x10000) // SECURITY_IDENTIFICATION
        .open(name)?;
    pipe.write_all(b"GET /containers/json?all=1 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    response(Pipe(pipe, Instant::now() + Duration::from_secs(8)))
}

fn response(reader: impl Read) -> io::Result<Vec<Container>> {
    let mut r = BufReader::new(reader.take(32 * 1024 * 1024));
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let mut line = String::new();
    r.read_line(&mut line)?;
    if line.split_whitespace().nth(1) != Some("200") { return Err(bad()); }
    let mut chunked = false;
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 { return Err(bad()); }
        if line.trim().is_empty() { break; }
        if let Some((name, value)) = line.split_once(':') {
            chunked |= name.eq_ignore_ascii_case("transfer-encoding") && value.trim().eq_ignore_ascii_case("chunked");
        }
    }
    let mut rows: Vec<Container> = if chunked {
        let mut data = Vec::new();
        loop {
            line.clear();
            r.read_line(&mut line)?;
            let n = u64::from_str_radix(line.split(';').next().unwrap().trim(), 16).map_err(|_| bad())?;
            if n == 0 { break; }
            if r.by_ref().take(n).read_to_end(&mut data)? as u64 != n { return Err(bad()); }
            let mut end = [0; 2];
            r.read_exact(&mut end)?;
            if end != *b"\r\n" { return Err(bad()); }
        }
        serde_json::from_slice(&data)?
    } else {
        // Stop at the closing bracket: message-mode pipes can keep the handle open.
        Deserialize::deserialize(&mut serde_json::Deserializer::from_reader(r))?
    };
    rows.sort_by(|a,b| (a.state != "running", &a.names).cmp(&(b.state != "running", &b.names)));
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn containers_framing() {
        assert!(response(&b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\n[\r\n1\r\n]\r\n0\r\n\r\n"[..]).unwrap().is_empty());
        assert!(response(&b"HTTP/1.1 500 Error\r\n\r\n[]"[..]).is_err());
        let data = r#"[{"Names":["/b"],"State":"exited","Status":"Stopped","Image":"db","Ports":null},{"Names":["/a"],"State":"running","Status":"Up","Image":"web","Ports":[{"PrivatePort":80,"PublicPort":8080},{"PrivatePort":443}]}]"#;
        let rows = response(format!("HTTP/1.1 200 OK\r\n\r\n{data}").as_bytes()).unwrap();
        assert_eq!(rows[0].names[0], "/a");
        assert_eq!(rows[0].published_ports().collect::<Vec<_>>(), [(8080, 80)]);
        assert_eq!(rows[1].published_ports().next(), None);
    }
    #[test]
    #[ignore = "requires Docker Desktop"]
    fn containers_live() {
        let rows = list(Engine::Desktop).unwrap();
        println!("{} total, {} running", rows.len(), rows.iter().filter(|r| r.state == "running").count());
    }
}
