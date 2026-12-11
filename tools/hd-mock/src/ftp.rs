//! A small FTP server for the tests and the feature runs (core/tests/ftp.rs, tests/features.scenario): files from
//! memory, an optional login, a rate, and a data connection cut once to test resuming. Plain std threads.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One file the server serves: its bytes and its MDTM date.
#[derive(Clone)]
pub struct FtpFile {
    pub data: Arc<Vec<u8>>,
    /// What MDTM answers ("20240102030405"), or None for "550".
    pub mdtm: Option<&'static str>,
}

/// What an `FtpServer` serves and how.
#[derive(Default)]
pub struct Config {
    pub files: HashMap<String, FtpFile>,
    /// A user name and password the server wants; None takes anonymous.
    pub login: Option<(String, String)>,
    /// Bytes per second each transfer is sent at.
    pub rate: Option<u64>,
    /// The first RETR's data connection is cut after this many bytes.
    pub drop_after: Option<u64>,
    /// After the login and TYPE, it reads commands and answers none.
    pub silent_after_login: bool,
    /// A finished RETR's "226" never comes.
    pub no_226: bool,
    /// The ports PASV and EPSV offer for data, the first free one; empty for any. A phone reaches the Mac's servers
    /// only on ports `adb reverse` forwards, so the feature runs name theirs.
    pub passive_ports: Vec<u16>,
}

/// A small FTP server on 127.0.0.1 (USER, PASS, TYPE, SIZE, MDTM, REST, PASV, EPSV, RETR, QUIT), one thread per
/// connection; it runs until the process ends.
pub struct FtpServer {
    pub port: u16,
    pub config: Arc<Mutex<Config>>,
    /// Every command received, as sent (PASS included: they're test passwords).
    log: Arc<Mutex<Vec<String>>>,
    /// How many RETRs it has answered.
    pub retrs: Arc<AtomicU64>,
}

impl FtpServer {
    pub fn start(config: Config) -> FtpServer {
        Self::bind("127.0.0.1:0", config).expect("a free port")
    }

    pub fn bind(address: &str, config: Config) -> std::io::Result<FtpServer> {
        let listener = TcpListener::bind(address)?;
        let port = listener.local_addr()?.port();
        let config = Arc::new(Mutex::new(config));
        let log = Arc::new(Mutex::new(Vec::new()));
        let retrs = Arc::new(AtomicU64::new(0));
        let (c, l, r) = (config.clone(), log.clone(), retrs.clone());
        std::thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                let (c, l, r) = (c.clone(), l.clone(), r.clone());
                std::thread::spawn(move || serve(conn, c, l, r));
            }
        });
        Ok(FtpServer { port, config, log, retrs })
    }

    pub fn url(&self, path: &str) -> String {
        format!("ftp://127.0.0.1:{}{path}", self.port)
    }

    /// Every command received with this verb, as sent.
    pub fn commands(&self, verb: &str) -> Vec<String> {
        self.log.lock().unwrap().iter().filter(|c| c.split(' ').next() == Some(verb)).cloned().collect()
    }
}

fn serve(conn: TcpStream, config: Arc<Mutex<Config>>, log: Arc<Mutex<Vec<String>>>, retrs: Arc<AtomicU64>) {
    let mut out = conn.try_clone().unwrap();
    let mut reader = BufReader::new(conn);
    let say = |out: &mut TcpStream, line: &str| out.write_all(format!("{line}\r\n").as_bytes());
    if say(&mut out, "220 hd test ftp").is_err() {
        return;
    }
    let (mut user, mut logged_in, mut rest) = (String::new(), false, 0u64);
    let mut data: Option<TcpListener> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let line = line.trim_end().to_string();
        log.lock().unwrap().push(line.clone());
        let (verb, arg) = line.split_once(' ').map(|(v, a)| (v.to_ascii_uppercase(), a.to_string())).unwrap_or((line.to_ascii_uppercase(), String::new()));
        let wanted = config.lock().unwrap().login.clone();
        let file = |path: &str| config.lock().unwrap().files.get(path).cloned();
        let reply = match verb.as_str() {
            "USER" => {
                user = arg;
                "331 password please".to_string()
            }
            "PASS" => match &wanted {
                Some((u, p)) if *u != user || *p != arg => "530 Login incorrect.".to_string(),
                _ => {
                    logged_in = true;
                    "230 logged in".to_string()
                }
            },
            _ if !logged_in => "530 Please login with USER and PASS.".to_string(),
            _ if verb != "TYPE" && config.lock().unwrap().silent_after_login => continue,
            "TYPE" => "200 type set".to_string(),
            "PWD" => "257 \"/\"".to_string(),
            "SIZE" => match file(&arg) {
                Some(f) => format!("213 {}", f.data.len()),
                None => "550 No such file.".to_string(),
            },
            "MDTM" => match file(&arg).and_then(|f| f.mdtm) {
                Some(d) => format!("213 {d}"),
                None => "550 No date.".to_string(),
            },
            "REST" => {
                rest = arg.parse().unwrap_or(0);
                format!("350 Restarting at {rest}")
            }
            "PASV" | "EPSV" => {
                let ports = config.lock().unwrap().passive_ports.clone();
                let l = ports.iter().find_map(|p| TcpListener::bind(("127.0.0.1", *p)).ok()).unwrap_or_else(|| TcpListener::bind("127.0.0.1:0").unwrap());
                let p = l.local_addr().unwrap().port();
                data = Some(l);
                if verb == "EPSV" { format!("229 Entering Extended Passive Mode (|||{p}|)") } else { format!("227 Entering Passive Mode (127,0,0,1,{},{})", p / 256, p % 256) }
            }
            "RETR" => {
                let Some(f) = file(&arg) else {
                    let _ = say(&mut out, "550 No such file or directory.");
                    continue;
                };
                let Some(l) = data.take() else {
                    let _ = say(&mut out, "425 Use PASV first.");
                    continue;
                };
                let n = retrs.fetch_add(1, Ordering::SeqCst);
                let (rate, drop_after) = {
                    let c = config.lock().unwrap();
                    (c.rate, if n == 0 { c.drop_after } else { None })
                };
                let _ = say(&mut out, "150 Opening BINARY mode data connection");
                let (mut d, _) = l.accept().unwrap();
                let from = (rest as usize).min(f.data.len());
                rest = 0;
                let mut sent = 0u64;
                let mut cut = false;
                for chunk in f.data[from..].chunks(16 * 1024) {
                    if drop_after.is_some_and(|a| sent + chunk.len() as u64 > a) {
                        cut = true;
                        break;
                    }
                    if d.write_all(chunk).is_err() {
                        cut = true;
                        break;
                    }
                    sent += chunk.len() as u64;
                    if let Some(rate) = rate {
                        std::thread::sleep(Duration::from_secs_f64(chunk.len() as f64 / rate as f64));
                    }
                }
                drop(d);
                if !cut && config.lock().unwrap().no_226 {
                    continue;
                }
                if cut { "426 Connection closed; transfer aborted.".to_string() } else { "226 Transfer complete".to_string() }
            }
            "QUIT" => {
                let _ = say(&mut out, "221 bye");
                return;
            }
            _ => "502 Command not implemented.".to_string(),
        };
        if say(&mut out, &reply).is_err() {
            return;
        }
    }
}

