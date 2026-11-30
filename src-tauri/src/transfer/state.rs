use super::files::{PartialFile, safe_filename};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs::File,
    net::{Shutdown, TcpStream},
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const INVITE_TIME: Duration = Duration::from_secs(600);
const SESSION_TIME: Duration = Duration::from_secs(90);
const REQUEST_TIME: Duration = Duration::from_secs(120);
const MAX_SESSIONS: usize = 16;
const MAX_FILES: usize = 500;
const MAX_SIZE: u64 = 9_007_199_254_740_991;

pub(super) type Outcome<T> = Result<T, Fault>;

pub(super) struct Fault(pub(super) u16, pub(super) String);

impl Fault {
    pub(super) fn disk(error: std::io::Error) -> Self {
        Self(500, format!("File operation failed: {error}"))
    }
}

fn fault(status: u16, message: &str) -> Fault {
    Fault(status, message.to_owned())
}

fn secret() -> Outcome<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|_| fault(500, "Could not create a secure session token"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Status {
    Queued,
    Offered,
    Transferring,
    Paused,
    Completed,
    Sent,
    Cancelled,
    Failed,
}

impl Status {
    fn unfinished(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Offered | Self::Transferring | Self::Paused
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Direction {
    Upload,
    Download,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TransferView {
    id: String,
    name: String,
    direction: Direction,
    size: u64,
    bytes: u64,
    status: Status,
    timestamp: u64,
    speed: u64,
    error: Option<String>,
}

struct Transfer {
    view: TransferView,
    location: PathBuf,
    partial: Option<PartialFile>,
    stream: Option<TcpStream>,
    sample: (Instant, u64),
    attempt: u64,
}

impl Transfer {
    fn new(name: String, direction: Direction, size: u64, location: PathBuf) -> Outcome<Self> {
        let status = if direction == Direction::Upload {
            Status::Queued
        } else {
            Status::Offered
        };
        Ok(Self {
            view: TransferView {
                id: secret()?,
                name,
                direction,
                size,
                bytes: 0,
                status,
                timestamp: timestamp(),
                speed: 0,
                error: None,
            },
            location,
            partial: None,
            stream: None,
            sample: (Instant::now(), 0),
            attempt: 0,
        })
    }

    fn status(&mut self, status: Status) {
        self.view.status = status;
        self.view.speed = 0;
        self.sample = (Instant::now(), self.view.bytes);
    }

    fn progress(&mut self, bytes: u64) {
        self.view.bytes = self.view.bytes.max(bytes);
        let elapsed = self.sample.0.elapsed();
        if elapsed >= Duration::from_millis(400) {
            self.view.speed =
                ((self.view.bytes - self.sample.1) as f64 / elapsed.as_secs_f64()) as u64;
            self.sample = (Instant::now(), self.view.bytes);
        }
    }

    fn fail(&mut self, error: &str) {
        self.status(Status::Failed);
        self.view.error = Some(error.to_owned());
    }

    fn cancel(&mut self) {
        self.status(Status::Cancelled);
        self.partial.take();
        if let Some(stream) = self.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SessionView {
    id: String,
    name: String,
    connected: bool,
    transfers: Vec<TransferView>,
}

struct Session {
    id: String,
    name: String,
    credential: Option<String>,
    connected: bool,
    seen: Instant,
    transfers: Vec<Transfer>,
}

impl Session {
    fn view(&self) -> SessionView {
        SessionView {
            id: self.id.clone(),
            name: self.name.clone(),
            connected: self.connected,
            transfers: self
                .transfers
                .iter()
                .map(|transfer| transfer.view.clone())
                .collect(),
        }
    }

    fn file(&mut self, id: &str) -> Outcome<&mut Transfer> {
        self.transfers
            .iter_mut()
            .find(|item| item.view.id == id)
            .ok_or_else(|| fault(404, "File not found"))
    }

    fn available(&self, direction: Direction, id: &str) -> Outcome<()> {
        if self.transfers.iter().any(|item| {
            item.view.id != id
                && item.view.direction == direction
                && item.view.status == Status::Transferring
        }) {
            Err(fault(409, "Another transfer is active in this direction"))
        } else {
            Ok(())
        }
    }

    fn disconnect(&mut self) {
        self.connected = false;
        self.credential = None;
        for transfer in self
            .transfers
            .iter_mut()
            .filter(|item| item.view.status.unfinished())
        {
            transfer.cancel();
        }
    }
}

#[derive(Clone, Serialize)]
pub(super) struct RequestView {
    id: String,
    name: String,
    code: String,
}

struct Request {
    view: RequestView,
    created: Instant,
    ticket: String,
    approved: bool,
    denied: bool,
}

#[derive(Serialize)]
pub(super) struct PeerState {
    state: &'static str,
    code: Option<String>,
    session: Option<SessionView>,
}

impl PeerState {
    pub(super) fn disconnected(&self) -> bool {
        self.state == "disconnected"
    }
}

pub(super) struct Download {
    pub(super) file: File,
    pub(super) name: String,
    pub(super) size: u64,
    pub(super) attempt: u64,
}

pub(super) struct ShareState {
    invite: Option<(String, Instant)>,
    requests: BTreeMap<String, Request>,
    sessions: Vec<Session>,
    pub(super) folder: PathBuf,
}

impl ShareState {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self {
            invite: None,
            requests: BTreeMap::new(),
            sessions: Vec::new(),
            folder,
        }
    }

    pub(super) fn refresh(&mut self) -> Outcome<()> {
        self.invite = Some((secret()?, Instant::now()));
        Ok(())
    }

    pub(super) fn invite(&self) -> Option<(&str, u64)> {
        self.invite.as_ref().and_then(|(token, since)| {
            INVITE_TIME
                .checked_sub(since.elapsed())
                .map(|remaining| (token.as_str(), remaining.as_secs()))
        })
    }

    pub(super) fn sweep(&mut self) {
        self.requests
            .retain(|_, request| request.created.elapsed() < REQUEST_TIME);
        for session in &mut self.sessions {
            if session.connected && session.seen.elapsed() >= SESSION_TIME {
                session.disconnect();
            }
        }
    }

    pub(super) fn disconnect_all(&mut self) {
        self.requests.clear();
        self.invite = None;
        for session in &mut self.sessions {
            session.disconnect();
        }
    }

    pub(super) fn desktop(&self) -> (Vec<RequestView>, Vec<SessionView>) {
        let pending = self
            .requests
            .values()
            .filter(|request| !request.approved && !request.denied)
            .map(|request| request.view.clone())
            .collect();
        let sessions = self.sessions.iter().rev().map(Session::view).collect();
        (pending, sessions)
    }

    pub(super) fn request(&mut self, token: &str, name: &str) -> Outcome<(RequestView, String)> {
        if self.invite().is_none_or(|(current, _)| current != token) {
            return Err(fault(403, "This link expired. Scan the current QR code."));
        }
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err(fault(400, "Enter a device name up to 60 characters"));
        }
        if self.requests.len() >= 24 {
            return Err(fault(429, "Too many pairing requests. Try again shortly."));
        }
        let id = secret()?;
        let ticket = secret()?;
        let digits = u32::from_str_radix(&id[..8], 16).unwrap_or_default();
        let view = RequestView {
            id: id.clone(),
            name: name.to_owned(),
            code: format!("{:06}", digits % 1_000_000),
        };
        self.requests.insert(
            id,
            Request {
                view: view.clone(),
                ticket: ticket.clone(),
                created: Instant::now(),
                approved: false,
                denied: false,
            },
        );
        Ok((view, ticket))
    }

    pub(super) fn decide(&mut self, id: &str, approve: bool) -> Outcome<()> {
        self.sweep();
        if approve
            && self
                .sessions
                .iter()
                .filter(|session| session.connected)
                .count()
                + self
                    .requests
                    .values()
                    .filter(|request| request.approved)
                    .count()
                >= MAX_SESSIONS
        {
            return Err(fault(409, "Disconnect a device before approving another"));
        }
        let request = self
            .requests
            .get_mut(id)
            .ok_or_else(|| fault(404, "The pairing request expired"))?;
        if request.approved || request.denied {
            return Err(fault(409, "This pairing request was already handled"));
        }
        request.approved = approve;
        request.denied = !approve;
        Ok(())
    }

    pub(super) fn peer(
        &mut self,
        credential: Option<&str>,
        ticket: Option<&str>,
    ) -> Outcome<(PeerState, Option<String>)> {
        self.sweep();
        if let Some(session) = self.sessions.iter_mut().find(|item| {
            item.connected
                && item
                    .credential
                    .as_deref()
                    .is_some_and(|key| Some(key) == credential)
        }) {
            session.seen = Instant::now();
            return Ok((
                PeerState {
                    state: "connected",
                    code: None,
                    session: Some(session.view()),
                },
                None,
            ));
        }
        if let Some(request) = self
            .requests
            .values()
            .find(|request| Some(request.ticket.as_str()) == ticket)
        {
            if request.approved {
                let credential = secret()?;
                let id = request.view.id.clone();
                let name = request.view.name.clone();
                let session = Session {
                    id: id.clone(),
                    name,
                    credential: Some(credential.clone()),
                    connected: true,
                    seen: Instant::now(),
                    transfers: Vec::new(),
                };
                let view = session.view();
                self.sessions.push(session);
                self.requests.remove(&id);
                return Ok((
                    PeerState {
                        state: "connected",
                        code: None,
                        session: Some(view),
                    },
                    Some(credential),
                ));
            }
            let state = if request.denied { "denied" } else { "pending" };
            return Ok((
                PeerState {
                    state,
                    code: Some(request.view.code.clone()),
                    session: None,
                },
                None,
            ));
        }
        let state = if ticket.is_some() || credential.is_some() {
            "disconnected"
        } else {
            "join"
        };
        Ok((
            PeerState {
                state,
                code: None,
                session: None,
            },
            None,
        ))
    }

    pub(super) fn authenticate(&mut self, credential: &str) -> Outcome<String> {
        self.sweep();
        let session = self
            .sessions
            .iter_mut()
            .find(|item| item.connected && item.credential.as_deref() == Some(credential))
            .ok_or_else(|| fault(401, "This device is disconnected"))?;
        session.seen = Instant::now();
        Ok(session.id.clone())
    }

    fn access(&mut self, id: &str) -> Outcome<&mut Session> {
        self.sessions
            .iter_mut()
            .find(|item| item.id == id && item.connected)
            .ok_or_else(|| fault(401, "This device is disconnected"))
    }

    pub(super) fn disconnect(&mut self, id: &str) -> Outcome<()> {
        let session = self
            .sessions
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or_else(|| fault(404, "Device not found"))?;
        session.disconnect();
        Ok(())
    }

    pub(super) fn offer(&mut self, session_id: &str, paths: Vec<PathBuf>) -> Outcome<()> {
        let session = self.access(session_id)?;
        check_capacity(session, paths.len())?;
        let mut offers = Vec::new();
        for path in paths {
            let file = File::open(&path).map_err(Fault::disk)?;
            let metadata = file.metadata().map_err(Fault::disk)?;
            if !metadata.is_file() || metadata.len() > MAX_SIZE {
                return Err(fault(400, "Select regular files within the supported size"));
            }
            let name = path
                .file_name()
                .map(|name| safe_filename(&name.to_string_lossy()))
                .unwrap_or_else(|| "file".to_owned());
            offers.push(Transfer::new(
                name,
                Direction::Download,
                metadata.len(),
                path,
            )?);
        }
        session.transfers.extend(offers);
        Ok(())
    }

    pub(super) fn create_upload(
        &mut self,
        session_id: &str,
        name: &str,
        size: u64,
        client_id: &str,
    ) -> Outcome<TransferView> {
        if size > MAX_SIZE
            || client_id.len() != 32
            || !client_id.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(fault(400, "Invalid upload size or identifier"));
        }
        let folder = self.folder.clone();
        let session = self.access(session_id)?;
        let name = safe_filename(name);
        if let Some(existing) = session
            .transfers
            .iter()
            .find(|item| item.view.id == client_id)
        {
            if existing.view.direction == Direction::Upload
                && existing.view.name == name
                && existing.view.size == size
            {
                return Ok(existing.view.clone());
            }
            return Err(fault(409, "This upload identifier is already in use"));
        }
        check_capacity(session, 1)?;
        let mut transfer = Transfer::new(name, Direction::Upload, size, folder)?;
        transfer.view.id = client_id.to_owned();
        let view = transfer.view.clone();
        session.transfers.push(transfer);
        Ok(view)
    }

    pub(super) fn upload_chunk(
        &mut self,
        session_id: &str,
        id: &str,
        offset: u64,
        bytes: &[u8],
    ) -> Outcome<TransferView> {
        let session = self.access(session_id)?;
        session.available(Direction::Upload, id)?;
        let transfer = session.file(id)?;
        if transfer.view.direction != Direction::Upload {
            return Err(fault(404, "Upload not found"));
        }
        if transfer.view.status == Status::Completed {
            return Ok(transfer.view.clone());
        }
        if !matches!(transfer.view.status, Status::Queued | Status::Transferring) {
            return Err(fault(409, "This upload is no longer running"));
        }
        let end = offset
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| fault(400, "Invalid byte range"))?;
        if offset < transfer.view.bytes && end <= transfer.view.bytes {
            return Ok(transfer.view.clone());
        }
        if offset != transfer.view.bytes
            || end > transfer.view.size
            || (bytes.is_empty() && end != transfer.view.size)
        {
            return Err(fault(
                409,
                "The uploaded bytes do not match the expected offset",
            ));
        }
        if transfer.view.status == Status::Queued {
            transfer.status(Status::Transferring);
        }
        let result: Outcome<TransferView> = (|| {
            if transfer.partial.is_none() {
                // The staging name is generated on the laptop, independently of the browser's upload ID.
                let staging_id = secret()?;
                transfer.partial = Some(
                    PartialFile::create(&transfer.location, &staging_id).map_err(Fault::disk)?,
                );
            }
            if let Some(partial) = &mut transfer.partial {
                partial.write(offset, bytes).map_err(Fault::disk)?;
            }
            transfer.progress(end);
            if end == transfer.view.size {
                let partial = transfer
                    .partial
                    .take()
                    .ok_or_else(|| fault(500, "Upload is closed"))?;
                transfer.view.name = partial
                    .finish(&transfer.location, &transfer.view.name, end)
                    .map_err(Fault::disk)?;
                transfer.status(Status::Completed);
            }
            Ok(transfer.view.clone())
        })();
        if let Err(error) = &result {
            transfer.partial.take();
            transfer.fail(&error.1);
        }
        result
    }

    pub(super) fn control(
        &mut self,
        session_id: &str,
        id: &str,
        action: &str,
        peer: bool,
    ) -> Outcome<()> {
        let transfer = self.access(session_id)?.file(id)?;
        if peer && transfer.view.direction == Direction::Download && action != "cancel" {
            return Err(fault(403, "Only the laptop can reoffer this file"));
        }
        match action {
            "cancel" if transfer.view.status.unfinished() => {
                transfer.cancel();
            }
            "pause"
                if transfer.view.direction == Direction::Upload
                    && matches!(transfer.view.status, Status::Queued | Status::Transferring) =>
            {
                transfer.status(Status::Paused)
            }
            "resume" if transfer.view.status == Status::Paused => transfer.status(Status::Queued),
            "retry"
                if matches!(transfer.view.status, Status::Failed | Status::Cancelled)
                    && (!peer || transfer.view.direction == Direction::Upload) =>
            {
                transfer.view.bytes = 0;
                transfer.view.error = None;
                transfer.status(if transfer.view.direction == Direction::Upload {
                    Status::Queued
                } else {
                    Status::Offered
                });
            }
            _ => return Err(fault(409, "This action is unavailable for the file")),
        }
        Ok(())
    }

    pub(super) fn download(
        &mut self,
        session_id: &str,
        id: &str,
        offset: u64,
        automatic: bool,
        stream: TcpStream,
    ) -> Outcome<Download> {
        let session = self.access(session_id)?;
        session.available(Direction::Download, id)?;
        let transfer = session.file(id)?;
        if transfer.view.direction != Direction::Download {
            return Err(fault(404, "Download not found"));
        }
        if !matches!(
            transfer.view.status,
            Status::Offered | Status::Failed | Status::Sent
        ) {
            return Err(fault(409, "This download is unavailable"));
        }
        // A retry of a browser prompt must not start a second copy of a sent file.
        if automatic && offset == 0 && transfer.view.status == Status::Sent {
            return Err(fault(409, "This file was already sent"));
        }
        if (offset > 0 && offset >= transfer.view.size) || offset > transfer.view.bytes {
            return Err(fault(416, "The requested byte range is unavailable"));
        }
        let result = (|| {
            let file = File::open(&transfer.location).map_err(Fault::disk)?;
            if file.metadata().map_err(Fault::disk)?.len() != transfer.view.size {
                return Err(fault(
                    409,
                    "The source file size changed. Send the file again.",
                ));
            }
            transfer.view.bytes = offset;
            transfer.view.error = None;
            transfer.status(Status::Transferring);
            transfer.stream = Some(stream);
            transfer.attempt += 1;
            Ok(Download {
                file,
                name: transfer.view.name.clone(),
                size: transfer.view.size,
                attempt: transfer.attempt,
            })
        })();
        if let Err(error) = &result {
            transfer.fail(&error.1);
        }
        result
    }

    pub(super) fn download_progress(
        &mut self,
        session_id: &str,
        id: &str,
        attempt: u64,
        bytes: u64,
    ) -> bool {
        let Ok(session) = self.access(session_id) else {
            return false;
        };
        let Ok(transfer) = session.file(id) else {
            return false;
        };
        if transfer.attempt != attempt || transfer.view.status != Status::Transferring {
            return false;
        }
        transfer.progress(bytes);
        session.seen = Instant::now();
        true
    }

    pub(super) fn finish_download(
        &mut self,
        session_id: &str,
        id: &str,
        attempt: u64,
        reached_end: bool,
        error: Option<&str>,
    ) {
        let Ok(transfer) = self.access(session_id).and_then(|session| session.file(id)) else {
            return;
        };
        if transfer.attempt != attempt || transfer.view.status != Status::Transferring {
            return;
        }
        transfer.stream.take();
        match error {
            Some(error) => transfer.fail(error),
            None if reached_end => transfer.status(Status::Sent),
            None => transfer.status(Status::Offered),
        }
    }
}

fn check_capacity(session: &Session, additional: usize) -> Outcome<()> {
    if session.transfers.len() + additional > MAX_FILES {
        return Err(fault(
            409,
            "This session is full. Pair again to transfer more files.",
        ));
    }
    Ok(())
}
