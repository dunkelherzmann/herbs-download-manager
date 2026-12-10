//! FTP downloads (SPECIFICATION.md §8.1): an `ftp://` link comes over one connection, in binary, signed in with the
//! link's user name and password, else this session's sign-in for its host, else as anonymous. It continues by REST
//! where it stopped (a pause, a quit, a dropped connection) and gets the server's date for it (MDTM, S12). The FTP
//! client is suppaftp's, on tokio (pure Rust, MIT or Apache-2.0).

use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use suppaftp::tokio::AsyncFtpStream;
use suppaftp::types::FileType;
use suppaftp::{FtpError, Status};
use tokio::io::AsyncReadExt;

use crate::language::{text, text_with};
use crate::segments::Segment;
use crate::transfer::{self, ConnInfo, Control, Outcome, Progress, Request, ResumeState, SourceInfo, SourceStatus, Tuning};

/// Whether a link is an FTP link, which this engine downloads.
pub fn is_ftp(url: &str) -> bool {
    reqwest::Url::parse(url.trim()).is_ok_and(|u| u.scheme() == "ftp")
}

/// Where a link points and who signs in.
struct Target {
    /// "host:port" to connect to.
    address: String,
    /// The host, as sign-ins are kept by.
    host: String,
    /// The file's path on the server, decoded.
    path: String,
    user: String,
    password: String,
}

impl Target {
    fn of(url: &reqwest::Url, vault: &crate::vault::Vault) -> Option<Target> {
        let host = url.host_str()?.trim_matches(['[', ']']).to_string();
        let port = url.port().unwrap_or(21);
        let address = if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
        let path = crate::http::percent_decode(url.path());
        let (user, password) = if !url.username().is_empty() {
            (crate::http::percent_decode(url.username()), crate::http::percent_decode(url.password().unwrap_or("")))
        } else if let crate::vault::Lookup::Found(s) = vault.for_host(&host)
            && !s.user.is_empty()
        {
            (s.user, s.password)
        } else {
            ("anonymous".to_string(), "anonymous@".to_string())
        };
        Some(Target { address, host, path, user, password })
    }
}

/// Why one try didn't finish.
enum Miss {
    Stopped,
    /// The server refused the login (530).
    Login,
    /// The server said no for good (a missing file): not tried again.
    Permanent(String),
    /// The network or a busy server: tried again after a wait.
    Transient(String),
}

/// What a server's answer says, as "550 No such file".
fn answer_text(e: &FtpError) -> String {
    match e {
        FtpError::UnexpectedResponse(r) => {
            let body = String::from_utf8_lossy(&r.body).trim().to_string();
            let code = r.status.code().to_string();
            if body.starts_with(&code) { body } else { format!("{code} {body}").trim().to_string() }
        }
        FtpError::ConnectionError(io) => io.to_string(),
        other => other.to_string(),
    }
}

/// A 4xx answer passes (busy, try later); a 5xx is the server's last word on this file.
fn miss_of(e: FtpError) -> Miss {
    match &e {
        FtpError::UnexpectedResponse(r) if r.status == Status::NotLoggedIn => Miss::Login,
        FtpError::UnexpectedResponse(r) if r.status.code() >= 500 => Miss::Permanent(answer_text(&e)),
        _ => Miss::Transient(answer_text(&e)),
    }
}

/// Connects and signs in within `wait`.
async fn open(target: &Target, wait: Duration) -> Result<AsyncFtpStream, Miss> {
    let connect = async {
        let tcp = tokio::net::TcpStream::connect(&target.address).await.map_err(FtpError::ConnectionError)?;
        let mut ftp = AsyncFtpStream::connect_with_stream(tcp).await?;
        // A server behind a router may announce its private address for the data connection: the control
        // connection's address is used instead.
        ftp.set_passive_nat_workaround(true);
        ftp.login(target.user.as_str(), target.password.as_str()).await?;
        ftp.transfer_type(FileType::Binary).await?;
        Ok::<_, FtpError>(ftp)
    };
    match tokio::time::timeout(wait, connect).await {
        Ok(Ok(ftp)) => Ok(ftp),
        Ok(Err(e)) => Err(miss_of(e)),
        Err(_) => Err(Miss::Transient(text("error.noAnswer"))),
    }
}

/// The file's size, or None when the server doesn't say (SIZE isn't in every server). A missing file is a miss.
async fn size_of(ftp: &mut AsyncFtpStream, path: &str) -> Result<Option<u64>, Miss> {
    match ftp.size(path).await {
        Ok(n) => Ok(Some(n as u64)),
        Err(FtpError::UnexpectedResponse(r)) if r.status == Status::FileUnavailable => Err(miss_of(FtpError::UnexpectedResponse(r))),
        Err(FtpError::UnexpectedResponse(_)) => Ok(None),
        Err(e) => Err(miss_of(e)),
    }
}

/// The file's date on the server (seconds since 1970), when it gives one.
async fn date_of(ftp: &mut AsyncFtpStream, path: &str) -> Option<u64> {
    let d = ftp.mdtm(path).await.ok()?;
    let date = chrono::NaiveDate::from_ymd_opt(d.year().into(), d.month() as u32, d.day() as u32)?;
    let at = date.and_hms_opt(d.hour() as u32, d.minute() as u32, d.second() as u32)?;
    u64::try_from(at.and_utc().timestamp()).ok()
}

/// Asks the server about an FTP link (Add Links, New Download): its name, its size and whether it can resume.
pub async fn probe(url: &str, vault: &crate::vault::Vault) -> Result<crate::manager::Probe, String> {
    let parsed = reqwest::Url::parse(url.trim()).map_err(|_| text("links.notWebLink"))?;
    let target = Target::of(&parsed, vault).ok_or_else(|| text("links.notWebLink"))?;
    let told = |m: Miss| match m {
        Miss::Login => transfer::login_needed(),
        Miss::Permanent(t) | Miss::Transient(t) => t,
        Miss::Stopped => text("error.stopped"),
    };
    let mut ftp = open(&target, Duration::from_secs(20)).await.map_err(told)?;
    let size = tokio::time::timeout(Duration::from_secs(20), size_of(&mut ftp, &target.path))
        .await
        .map_err(|_| text("error.noAnswer"))?
        .map_err(told)?;
    let _ = tokio::time::timeout(Duration::from_secs(2), ftp.quit()).await;
    Ok(crate::manager::Probe { name: file_name(&parsed), size, resumable: size.is_some(), page: false })
}

/// The name a link's file gets: its path's last part, decoded and made safe.
fn file_name(url: &reqwest::Url) -> String {
    crate::http::file_name(&reqwest::header::HeaderMap::new(), url)
}

/// A command to the server after the login: it waits `wait` at most for the answer, and Pause or Quit stops it.
async fn ask<T>(wait: Duration, stop: &mut tokio::sync::watch::Receiver<u8>, command: impl std::future::Future<Output = Result<T, Miss>>) -> Result<T, Miss> {
    tokio::select! {
        r = tokio::time::timeout(wait, command) => r.unwrap_or_else(|_| Err(Miss::Transient(text("error.noAnswer")))),
        _ = transfer::stopped_ref(stop) => Err(Miss::Stopped),
    }
}

/// One download's state between tries.
struct Job<'a> {
    req: &'a Request,
    tuning: &'a Tuning,
    progress: &'a Progress,
    target: Target,
    /// The final name and its `.hdpart`, once claimed.
    dest: Option<(PathBuf, File)>,
    size: Option<u64>,
    /// Bytes in the `.hdpart`, from its start.
    have: u64,
    server_date: Option<u64>,
    /// Whether the `.hdpart` was made by this run (it goes if the file turns out missing).
    claimed_now: bool,
}

impl Job<'_> {
    fn save(&self) {
        let (Some(path), Some((dest, _))) = (&self.req.state_file, &self.dest) else { return };
        let end = self.size.unwrap_or(u64::MAX);
        let state = ResumeState {
            url: self.req.url.clone(),
            dest: dest.clone(),
            size: self.size,
            resumable: self.size.is_some(),
            segments: vec![Segment { start: 0, end, pos: self.have, owner: None }],
            sources: vec![transfer::SavedSource { url: self.req.url.clone(), validator: None, enabled: true, status: SourceStatus::Working }],
            announced: None,
            server_date: self.server_date,
        };
        let _ = state.save(path);
    }

    fn publish(&self, state: &str, status: SourceStatus) {
        let p = self.progress;
        p.downloaded.store(self.have, Ordering::SeqCst);
        let end = self.size.unwrap_or(0);
        *p.connections.lock().unwrap() =
            vec![ConnInfo { id: 0, source: self.req.url.clone(), start: 0, end, pos: self.have, bytes: self.have, speed: 0, state: state.to_string() }];
        if let Some(size) = self.size {
            *p.segments.lock().unwrap() = vec![Segment { start: 0, end: size, pos: self.have, owner: Some(0) }];
        }
        *p.sources.lock().unwrap() =
            vec![SourceInfo { url: self.req.url.clone(), status, enabled: true, active: 1, speed: 0, bytes: self.have }];
    }

    /// One try: connect, sign in, ask for the rest of the file and read it to its end.
    async fn fetch(&mut self, stop: &mut tokio::sync::watch::Receiver<u8>) -> Result<(), Miss> {
        self.publish(&text("connection.connecting"), SourceStatus::Checking);
        let wait = self.tuning.first_answer_timeout;
        let mut ftp = tokio::select! {
            r = open(&self.target, wait) => r?,
            _ = transfer::stopped_ref(stop) => return Err(Miss::Stopped),
        };
        let path = self.target.path.clone();
        let size = ask(wait, stop, size_of(&mut ftp, &path)).await?;
        // Another size than before: the file changed on the server, so it starts over.
        if self.have > 0 && size != self.size {
            self.have = 0;
        }
        self.size = size;
        if self.req.keep_server_date && self.server_date.is_none() {
            self.server_date = ask(wait, stop, async { Ok(date_of(&mut ftp, &path).await) }).await?;
        }
        if self.dest.is_none() {
            if let Some(size) = size
                && let Some(problem) = crate::disk::space_problem(&self.req.folder, size)
            {
                return Err(Miss::Permanent(problem));
            }
            let parsed = reqwest::Url::parse(&self.req.url).map_err(|_| Miss::Permanent(text("error.notValidLink")))?;
            let name = self.req.name.clone().unwrap_or_else(|| file_name(&parsed));
            let claimed = transfer::claim_path(&self.req.folder, &name).map_err(|e| {
                Miss::Permanent(text_with("error.cantCreateFile", &[("folder", &self.req.folder.display().to_string()), ("error", &e.to_string())]))
            })?;
            self.dest = Some(claimed);
            self.claimed_now = true;
        }
        {
            let p = self.progress;
            *p.name.lock().unwrap() = self.dest.as_ref().and_then(|(d, _)| d.file_name()).map(|n| n.to_string_lossy().into_owned());
            p.size.store(size.unwrap_or(u64::MAX), Ordering::SeqCst);
            p.resumable.store(size.is_some(), Ordering::SeqCst);
        }
        // A server that won't REST sends the whole file again.
        let have = self.have;
        if have > 0 && !ask(wait, stop, async { Ok(ftp.resume_transfer(have as usize).await.is_ok()) }).await? {
            self.have = 0;
        }
        if let Some((_, file)) = &self.dest {
            let _ = file.set_len(self.have);
        }
        self.save();
        let mut data = ask(wait, stop, async { ftp.retr_as_stream(&path).await.map_err(miss_of) }).await?;
        self.publish(&text("connection.downloading"), SourceStatus::Working);
        let mut buf = vec![0u8; 64 * 1024];
        let mut saved_at = Instant::now();
        loop {
            let read = tokio::select! {
                r = tokio::time::timeout(self.tuning.stall_timeout, data.read(&mut buf)) => r,
                _ = transfer::stopped_ref(stop) => {
                    drop(data);
                    self.save();
                    return Err(Miss::Stopped);
                }
            };
            let n = match read {
                Ok(Ok(n)) => n,
                Ok(Err(e)) => return Err(Miss::Transient(e.to_string())),
                Err(_) => return Err(Miss::Transient(text("error.noAnswer"))),
            };
            if n == 0 {
                break;
            }
            let Some((_, file)) = &self.dest else { break };
            transfer::write_at(file, &buf[..n], self.have).map_err(|e| Miss::Permanent(text_with("error.cantWrite", &[("error", &e.to_string())])))?;
            self.have += n as u64;
            self.publish(&text("connection.downloading"), SourceStatus::Working);
            if !self.req.limits.is_empty() {
                tokio::select! {
                    _ = crate::limit::pay(&self.req.limits, n) => {}
                    _ = transfer::stopped_ref(stop) => {
                        drop(data);
                        self.save();
                        return Err(Miss::Stopped);
                    }
                }
            }
            if saved_at.elapsed() >= self.tuning.save_interval {
                self.save();
                saved_at = Instant::now();
            }
        }
        // The server's word on the transfer (226) after the data connection closes.
        let done = tokio::time::timeout(self.tuning.stall_timeout, data.finish()).await;
        let whole = self.size.is_none_or(|s| s == self.have);
        match done {
            Ok(Ok(())) if whole => {}
            // Every byte of a known size is in: a 226 that comes late doesn't make it ask again.
            Err(_) if whole && self.size.is_some() => {}
            Ok(Ok(())) | Err(_) => return Err(Miss::Transient(text("error.incomplete"))),
            Ok(Err(e)) if !whole || self.size.is_none() => return Err(miss_of(e)),
            Ok(Err(_)) => {}
        }
        let _ = tokio::time::timeout(Duration::from_secs(2), ftp.quit()).await;
        Ok(())
    }
}

/// Downloads an `ftp://` link (`transfer::download` hands it here).
pub async fn download(req: Request, tuning: Tuning, progress: Arc<Progress>, control: Control) -> Outcome {
    let mut stop = control.begin();
    if let Some(outcome) = transfer::stop_outcome(&stop) {
        return outcome;
    }
    let Ok(parsed) = reqwest::Url::parse(&req.url) else { return Outcome::Failed(text("error.notValidLink")) };
    let Some(target) = Target::of(&parsed, &req.vault) else { return Outcome::Failed(text("error.notValidLink")) };
    if target.path.is_empty() || target.path.ends_with('/') {
        return Outcome::Failed(text("error.ftpFolder"));
    }
    let mut job = Job { req: &req, tuning: &tuning, progress: &progress, target, dest: None, size: None, have: 0, server_date: None, claimed_now: false };

    // A paused or interrupted download goes on from what its `.hdpart` holds.
    if let Some(state) = req.state_file.as_deref().and_then(|p| ResumeState::load(p).ok()).filter(|s| transfer::same_link(&s.url, &req.url))
        && let Ok(file) = std::fs::OpenOptions::new().read(true).write(true).open(transfer::part_path(&state.dest))
    {
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let saved = state.segments.first().map_or(0, |s| s.pos);
        job.have = len.min(saved);
        job.size = state.size;
        job.server_date = state.server_date;
        job.dest = Some((state.dest.clone(), file));
    }

    let mut attempt = 0usize;
    loop {
        let before = job.have;
        match job.fetch(&mut stop).await {
            Ok(()) => break,
            Err(Miss::Stopped) => return transfer::outcome_for_stop(&stop),
            Err(Miss::Login) => {
                *progress.needs_login.lock().unwrap() = Some(job.target.host.clone());
                job.forget_fresh_part();
                job.publish(&text("connection.idle"), SourceStatus::Failed(transfer::login_needed()));
                return Outcome::Failed(transfer::login_needed());
            }
            Err(Miss::Permanent(msg)) => {
                job.forget_fresh_part();
                job.publish(&text("connection.idle"), SourceStatus::Failed(msg.clone()));
                return Outcome::Failed(msg);
            }
            Err(Miss::Transient(msg)) => {
                job.save();
                // Failures count while nothing comes in; a try that brought bytes starts the count again.
                if job.have > before {
                    attempt = 0;
                }
                if attempt >= req.retries as usize {
                    progress.may_pass.store(true, Ordering::SeqCst);
                    job.publish(&text("connection.idle"), SourceStatus::Failed(msg.clone()));
                    return Outcome::Failed(msg);
                }
                let wait = transfer::retry_delay(&tuning, attempt);
                job.publish(&text_with("connection.retrying", &[("s", &wait.as_secs().max(1).to_string())]), SourceStatus::Working);
                if !transfer::sleep_unless_stopped(wait, &stop).await {
                    return transfer::outcome_for_stop(&stop);
                }
                attempt += 1;
            }
        }
    }

    progress.finishing.store(true, Ordering::SeqCst);
    job.publish(&text("connection.idle"), SourceStatus::Working);
    let Some((dest, file)) = &job.dest else { return Outcome::Failed(text("error.incomplete")) };
    let _ = file.set_len(job.have);
    let finish = transfer::Finish {
        progress: &progress,
        file,
        dest: dest.clone(),
        look: None,
        server_date: if req.keep_server_date { job.server_date } else { None },
        state_file: req.state_file.as_deref(),
    };
    transfer::finish_file(finish, || job.save()).await
}

impl Job<'_> {
    /// A `.hdpart` this run made, with nothing in it, goes when the download fails for good.
    fn forget_fresh_part(&mut self) {
        if self.claimed_now
            && self.have == 0
            && let Some((dest, file)) = self.dest.take()
        {
            drop(file);
            let _ = std::fs::remove_file(transfer::part_path(&dest));
            if let Some(path) = &self.req.state_file {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}
