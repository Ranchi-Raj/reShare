use super::{
    Shared,
    files::{CHUNK_SIZE, attachment},
    state::{Fault, Outcome},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    net::{Ipv4Addr, Shutdown, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const PEER_HTML: &str = include_str!("../../peer/index.html");
const PEER_JS: &str = include_str!("../../peer/peer.js");
const SAVE_FOLDER_JS: &str = include_str!("../../peer/save-folder.js");
const PEER_CSS: &str = include_str!("../../peer/peer.css");
const THEME: &str = include_str!("../../../src/shared/theme.css");
const LOGO: &[u8] = include_bytes!("../../../public/logo_reShare.png");
const PORT: u16 = 41235;
const MAX_HEADER: usize = 8192;
const MAX_CLIENTS: usize = 64;
const DEADLINE: Duration = Duration::from_secs(8);

pub(super) struct Server {
    pub(super) address: Ipv4Addr,
    pub(super) port: u16,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub(super) fn start(address: Ipv4Addr, state: Shared) -> io::Result<Self> {
        Self::start_on(address, PORT, state)
    }

    fn start_on(address: Ipv4Addr, port: u16, state: Shared) -> io::Result<Self> {
        let listener = TcpListener::bind((address, port))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        thread::Builder::new()
            .name("reshare-listener".to_owned())
            .spawn(move || listen(listener, state, signal))?;
        Ok(Self {
            address,
            port,
            stop,
        })
    }
}

#[cfg(test)]
mod tests;

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn listen(listener: TcpListener, state: Shared, stop: Arc<AtomicBool>) {
    let clients = Arc::new(AtomicUsize::new(0));
    let mut last_sweep = Instant::now();
    while !stop.load(Ordering::Acquire) {
        if last_sweep.elapsed() >= Duration::from_secs(1) {
            state.lock().unwrap().sweep();
            last_sweep = Instant::now();
        }
        match listener.accept() {
            Ok((stream, _)) if clients.load(Ordering::Relaxed) < MAX_CLIENTS => {
                let state = state.clone();
                let slot = Slot(clients.clone());
                clients.fetch_add(1, Ordering::Relaxed);
                let _ = thread::Builder::new()
                    .name("reshare-http".to_owned())
                    .spawn(move || {
                        let _slot = slot;
                        let _ = handle(stream, &state);
                    });
            }
            Ok((stream, _)) => drop(stream),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(15))
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::ConnectionReset
                        | io::ErrorKind::ConnectionAborted
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(_) => break,
        }
    }
}

struct Slot(Arc<AtomicUsize>);
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

struct Request {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
    length: usize,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    fn cookie(&self, name: &str) -> Option<&str> {
        self.header("cookie")?.split(';').find_map(|entry| {
            let (key, value) = entry.trim().split_once('=')?;
            (key == name && value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
                .then_some(value)
        })
    }
}

// Serve a single bounded HTTP/1.x request per connection. The browser can open
// separate connections for upload, download, and control traffic.
fn handle(mut stream: TcpStream, state: &Shared) -> io::Result<()> {
    // Accepted sockets can inherit the listener's nonblocking mode on Windows.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(DEADLINE))?;
    stream.set_write_timeout(Some(DEADLINE))?;
    let host = stream.local_addr()?.to_string();
    let mut input = BufReader::new(stream.try_clone()?);
    let request = match read_request(&mut input, &host) {
        Ok(Some(request)) => request,
        Ok(None) => return Ok(()),
        Err(error) => return json_error(&mut stream, error),
    };
    if matches!(request.method.as_str(), "GET" | "HEAD") {
        return get(&mut stream, state, &request);
    }
    let mut body = vec![0; request.length];
    let deadline = Instant::now() + DEADLINE;
    let mut read = 0;
    while read < body.len() {
        if Instant::now() >= deadline {
            return json_error(&mut stream, Fault(408, "Request took too long".to_owned()));
        }
        input.get_ref().set_read_timeout(Some(
            deadline
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(1)),
        ))?;
        let length = input.read(&mut body[read..])?;
        if length == 0 {
            return json_error(
                &mut stream,
                Fault(400, "Incomplete request body".to_owned()),
            );
        }
        read += length;
    }
    match post(state, &request, &body) {
        Ok((json, cookies)) => respond(
            &mut stream,
            200,
            "application/json; charset=utf-8",
            json.as_bytes(),
            &cookies,
        ),
        Err(error) => json_error(&mut stream, error),
    }
}

fn read_request(input: &mut BufReader<TcpStream>, host: &str) -> Outcome<Option<Request>> {
    let mut data = Vec::with_capacity(1024);
    let deadline = Instant::now() + DEADLINE;
    while !data.ends_with(b"\r\n\r\n") {
        if data.len() == MAX_HEADER {
            return Err(Fault(431, "Request headers are too large".to_owned()));
        }
        if Instant::now() >= deadline {
            return Err(Fault(408, "Request took too long".to_owned()));
        }
        let mut byte = [0u8];
        match input.read(&mut byte) {
            Ok(0) if data.is_empty() => return Ok(None),
            Err(error)
                if data.is_empty()
                    && matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut
                            | io::ErrorKind::WouldBlock
                            | io::ErrorKind::ConnectionReset
                    ) =>
            {
                return Ok(None);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Ok(1) => {}
            _ => return Err(Fault(400, "Incomplete HTTP request".to_owned())),
        }
        data.push(byte[0]);
    }
    let head = std::str::from_utf8(&data)
        .map_err(|_| Fault(400, "Malformed request headers".to_owned()))?;
    let mut lines = head.trim_end_matches("\r\n\r\n").split("\r\n");
    let mut request = lines.next().unwrap_or_default().split(' ');
    let method = request.next().unwrap_or_default();
    let path = request.next().unwrap_or_default();
    if !matches!(method, "GET" | "HEAD" | "POST") {
        return Err(Fault(405, "Request method is unavailable".to_owned()));
    }
    if !path.starts_with('/')
        || path.bytes().any(|byte| byte <= 32 || byte >= 127)
        || !matches!(request.next(), Some("HTTP/1.0" | "HTTP/1.1"))
        || request.next().is_some()
    {
        return Err(Fault(400, "Malformed request line".to_owned()));
    }
    let mut headers = BTreeMap::new();
    for line in lines {
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| Fault(400, "Malformed header".to_owned()))?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            || value
                .bytes()
                .any(|byte| byte < 32 && byte != b'\t' || byte == 127)
        {
            return Err(Fault(400, "Malformed header".to_owned()));
        }
        if headers
            .insert(name.to_ascii_lowercase(), value.trim().to_owned())
            .is_some()
        {
            return Err(Fault(400, "Duplicate request header".to_owned()));
        }
    }
    if headers.get("host").map(String::as_str) != Some(host) {
        return Err(Fault(403, "Open the address shown by reShare".to_owned()));
    }
    let origin = format!("http://{host}");
    if method == "POST" && headers.get("origin").map(String::as_str) != Some(origin.as_str()) {
        return Err(Fault(
            403,
            "Open the browser page served by reShare".to_owned(),
        ));
    }
    if headers.contains_key("transfer-encoding") || headers.contains_key("expect") {
        return Err(Fault(400, "Unsupported request encoding".to_owned()));
    }
    let length = headers
        .get("content-length")
        .map(|value| value.parse::<usize>())
        .transpose()
        .map_err(|_| Fault(400, "Invalid request length".to_owned()))?
        .unwrap_or(0);
    if length > CHUNK_SIZE || (method != "POST" && length > 0) {
        return Err(Fault(413, "Request is too large".to_owned()));
    }
    Ok(Some(Request {
        method: method.to_owned(),
        path: path.to_owned(),
        headers,
        length,
    }))
}

fn encode<T: Serialize>(value: &T) -> Outcome<String> {
    serde_json::to_string(value).map_err(|_| Fault(500, "Could not encode response".to_owned()))
}

fn parse<T: DeserializeOwned>(body: &[u8]) -> Outcome<T> {
    if body.len() > 8192 {
        return Err(Fault(413, "Request metadata is too large".to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| Fault(400, "Invalid request data".to_owned()))
}

fn cookie(name: &str, value: &str, clear: bool) -> (String, String) {
    let age = if clear { "; Max-Age=0" } else { "" };
    (
        "Set-Cookie".to_owned(),
        format!("{name}={value}; Path=/; HttpOnly; SameSite=Strict{age}"),
    )
}

fn get(stream: &mut TcpStream, state: &Shared, request: &Request) -> io::Result<()> {
    let (mime, data) = match request.path.as_str() {
        "/" => ("text/html; charset=utf-8", PEER_HTML.as_bytes()),
        "/peer.js" => ("text/javascript; charset=utf-8", PEER_JS.as_bytes()),
        "/save-folder.js" => ("text/javascript; charset=utf-8", SAVE_FOLDER_JS.as_bytes()),
        "/peer.css" => ("text/css; charset=utf-8", PEER_CSS.as_bytes()),
        "/theme.css" => ("text/css; charset=utf-8", THEME.as_bytes()),
        "/logo_reShare.png" => ("image/png", LOGO),
        path if request.method == "GET" && path.starts_with("/api/downloads/") => {
            if request
                .header("sec-fetch-site")
                .is_some_and(|site| !matches!(site, "same-origin" | "none"))
            {
                return json_error(
                    stream,
                    Fault(403, "Open reShare to download this file".to_owned()),
                );
            }
            return download(stream, state, request, &path["/api/downloads/".len()..]);
        }
        _ if request.method == "HEAD" => {
            return respond_head(stream, 404, "application/json; charset=utf-8", 0, &[]);
        }
        _ => return json_error(stream, Fault(404, "Page not found".to_owned())),
    };
    if request.method == "HEAD" {
        return respond_head(stream, 200, mime, data.len() as u64, &[]);
    }
    respond(stream, 200, mime, data, &[])
}

fn peer_id(state: &mut super::state::ShareState, request: &Request) -> Outcome<String> {
    state.authenticate(request.cookie("reshare_session").unwrap_or_default())
}

fn post(
    state: &Shared,
    request: &Request,
    body: &[u8],
) -> Outcome<(String, Vec<(String, String)>)> {
    let mut state = state.lock().unwrap();
    let mut cookies = Vec::new();
    let json = match request.path.as_str() {
        "/api/pair" => {
            #[derive(Deserialize)]
            struct Pair {
                name: String,
                invite: String,
            }
            let input: Pair = parse(body)?;
            if peer_id(&mut state, request).is_ok() {
                return Err(Fault(
                    409,
                    "Disconnect this device before pairing again".to_owned(),
                ));
            }
            state.sweep();
            let (view, ticket) = state.request(&input.invite, &input.name)?;
            cookies.push(cookie("reshare_ticket", &ticket, false));
            encode(&view)?
        }
        "/api/state" => {
            let credential = request.cookie("reshare_session");
            let ticket = request.cookie("reshare_ticket");
            let (view, session_cookie) = state.peer(credential, ticket)?;
            if let Some(value) = session_cookie {
                cookies.push(cookie("reshare_session", &value, false));
                cookies.push(cookie("reshare_ticket", "", true));
            } else if view.disconnected() {
                cookies.push(cookie("reshare_session", "", true));
                cookies.push(cookie("reshare_ticket", "", true));
            }
            encode(&view)?
        }
        "/api/disconnect" => {
            if let Ok(id) = peer_id(&mut state, request) {
                state.disconnect(&id)?;
            }
            cookies.push(cookie("reshare_session", "", true));
            cookies.push(cookie("reshare_ticket", "", true));
            "{}".to_owned()
        }
        "/api/uploads" => {
            #[derive(Deserialize)]
            struct Upload {
                id: String,
                name: String,
                size: u64,
            }
            let session = peer_id(&mut state, request)?;
            let upload: Upload = parse(body)?;
            encode(&state.create_upload(&session, &upload.name, upload.size, &upload.id)?)?
        }
        path if path.starts_with("/api/uploads/") => {
            let session = peer_id(&mut state, request)?;
            let id = &path["/api/uploads/".len()..];
            let offset = request
                .header("x-reshare-offset")
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| Fault(400, "Missing upload offset".to_owned()))?;
            encode(&state.upload_chunk(&session, id, offset, body)?)?
        }
        path if path.starts_with("/api/transfers/") => {
            #[derive(Deserialize)]
            struct Control {
                action: String,
            }
            let session = peer_id(&mut state, request)?;
            let action: Control = parse(body)?;
            state.control(
                &session,
                &path["/api/transfers/".len()..],
                &action.action,
                true,
            )?;
            "{}".to_owned()
        }
        _ => return Err(Fault(404, "Page not found".to_owned())),
    };
    Ok((json, cookies))
}

fn download(
    stream: &mut TcpStream,
    state: &Shared,
    request: &Request,
    target: &str,
) -> io::Result<()> {
    let automatic = target.ends_with("?auto=1");
    let id = target.strip_suffix("?auto=1").unwrap_or(target);
    let requested = request.header("range").map(parse_range).transpose();
    let range = match requested {
        Ok(range) => range,
        Err(error) => return json_error(stream, error),
    };
    let start = range.as_ref().map_or(0, |value| value.0);
    let cancellation_socket = stream.try_clone()?;
    let result = {
        let mut state = state.lock().unwrap();
        peer_id(&mut state, request).and_then(|session| {
            state
                .download(&session, id, start, automatic, cancellation_socket)
                .map(|download| (session, download))
        })
    };
    let (session, mut data) = match result {
        Ok(value) => value,
        Err(error) => return json_error(stream, error),
    };
    let mut headers = vec![
        ("Content-Disposition".to_owned(), attachment(&data.name)),
        ("Accept-Ranges".to_owned(), "bytes".to_owned()),
    ];
    let end = range
        .and_then(|(_, end)| end)
        .map_or(data.size, |end| end.saturating_add(1).min(data.size));
    if range.is_some() && data.size == 0 {
        state
            .lock()
            .unwrap()
            .finish_download(&session, id, data.attempt, false, None);
        return respond(
            stream,
            416,
            "application/octet-stream",
            &[],
            &[("Content-Range".to_owned(), "bytes */0".to_owned())],
        );
    }
    if range.is_some() {
        headers.push((
            "Content-Range".to_owned(),
            format!("bytes {start}-{}/{}", end - 1, data.size),
        ));
    }
    let copied: io::Result<()> = (|| {
        data.file.seek(SeekFrom::Start(start))?;
        respond_head(
            stream,
            if range.is_some() { 206 } else { 200 },
            "application/octet-stream",
            end - start,
            &headers,
        )?;
        let mut buffer = vec![0; 64 * 1024];
        let mut cursor = start;
        while cursor < end {
            if !state
                .lock()
                .unwrap()
                .download_progress(&session, id, data.attempt, cursor)
            {
                let _ = stream.shutdown(Shutdown::Both);
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "Download cancelled",
                ));
            }
            let length = buffer
                .len()
                .min((end - cursor).min(usize::MAX as u64) as usize);
            data.file.read_exact(&mut buffer[..length])?;
            stream.write_all(&buffer[..length])?;
            cursor += length as u64;
            state
                .lock()
                .unwrap()
                .download_progress(&session, id, data.attempt, cursor);
        }
        Ok(())
    })();
    let error = copied
        .as_ref()
        .err()
        .map(|_| "Download interrupted. Try downloading again.");
    state
        .lock()
        .unwrap()
        .finish_download(&session, id, data.attempt, end == data.size, error);
    copied
}

fn parse_range(value: &str) -> Outcome<(u64, Option<u64>)> {
    let bad_range = || Fault(416, "Unsupported byte range".to_owned());
    let (start, end) = value
        .strip_prefix("bytes=")
        .and_then(|range| range.split_once('-'))
        .ok_or_else(bad_range)?;
    let start = start.parse::<u64>().map_err(|_| bad_range())?;
    let end = if end.is_empty() {
        None
    } else {
        Some(end.parse::<u64>().map_err(|_| bad_range())?)
    };
    if end.is_some_and(|end| end < start) {
        return Err(bad_range());
    }
    Ok((start, end))
}

fn json_error(stream: &mut TcpStream, fault: Fault) -> io::Result<()> {
    let body = serde_json::json!({ "error": fault.1 });
    respond(
        stream,
        fault.0,
        "application/json; charset=utf-8",
        body.to_string().as_bytes(),
        &[],
    )
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    mime: &str,
    body: &[u8],
    headers: &[(String, String)],
) -> io::Result<()> {
    respond_head(stream, status, mime, body.len() as u64, headers)?;
    stream.write_all(body)
}

fn respond_head(
    stream: &mut TcpStream,
    status: u16,
    mime: &str,
    length: u64,
    headers: &[(String, String)],
) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        206 => "Partial Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Content Too Large",
        416 => "Range Not Satisfiable",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        _ => "Internal Server Error",
    };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {mime}\r\nContent-Length: {length}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'\r\n"
    );
    for (key, value) in headers {
        head.push_str(&format!("{key}: {value}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())
}
