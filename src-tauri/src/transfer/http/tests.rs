use super::*;
use crate::transfer::state::ShareState;
use serde_json::{Value, json};
use std::{fs, io::BufRead, path::PathBuf, sync::Mutex};

struct TestFolder(PathBuf);
impl TestFolder {
    fn new() -> Self {
        let bytes = getrandom::u64().unwrap();
        let path = std::env::temp_dir().join(format!("reshare-test-{bytes:x}"));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Reply {
    status: u16,
    cookies: Vec<String>,
    body: Vec<u8>,
}
impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

fn connect(
    server: &Server,
    method: &str,
    path: &str,
    cookie: &str,
    headers: &str,
    body: &[u8],
) -> BufReader<TcpStream> {
    let host = format!("{}:{}", server.address, server.port);
    let mut stream = TcpStream::connect(&host).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    let header = if cookie.is_empty() {
        String::new()
    } else {
        format!("Cookie: {cookie}\r\n")
    };
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nContent-Length: {}\r\n{header}{headers}\r\n", body.len()).unwrap();
    stream.write_all(body).unwrap();
    BufReader::new(stream)
}

fn request(
    server: &Server,
    method: &str,
    path: &str,
    cookie: &str,
    headers: &str,
    body: &[u8],
) -> Reply {
    let mut input = connect(server, method, path, cookie, headers, body);
    let mut line = String::new();
    input.read_line(&mut line).unwrap();
    let status = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    let mut cookies = Vec::new();
    loop {
        line.clear();
        assert!(input.read_line(&mut line).unwrap() > 0);
        if line == "\r\n" {
            break;
        }
        if let Some(cookie) = line.strip_prefix("Set-Cookie: ") {
            cookies.push(cookie.split(';').next().unwrap().to_owned());
        }
    }
    let mut body = Vec::new();
    input.read_to_end(&mut body).unwrap();
    Reply {
        status,
        cookies,
        body,
    }
}

fn post_json(server: &Server, path: &str, cookie: &str, body: Value) -> Reply {
    request(
        server,
        "POST",
        path,
        cookie,
        "",
        body.to_string().as_bytes(),
    )
}

fn pair(server: &Server, state: &Shared, invite: &str, name: &str) -> (String, String) {
    let response = post_json(
        server,
        "/api/pair",
        "",
        json!({"invite": invite, "name": name}),
    );
    assert_eq!(response.status, 200);
    let ticket = &response.cookies[0];
    let request = response.json();
    let id = request["id"].as_str().unwrap();
    let pending = request_state(server, ticket);
    assert_eq!(pending["state"], "pending");
    assert_eq!(pending["code"], request["code"]);
    assert_eq!(
        post_json(server, "/api/uploads", ticket, json!({})).status,
        401
    );
    state
        .lock()
        .unwrap()
        .decide(id, true)
        .unwrap_or_else(|failure| panic!("{}", failure.1));
    let granted = post_json(server, "/api/state", ticket, json!({}));
    assert_eq!(granted.json()["state"], "connected");
    assert_eq!(granted.json()["session"]["id"], id);
    (granted.cookies[0].clone(), id.to_owned())
}

fn request_state(server: &Server, credential: &str) -> Value {
    post_json(server, "/api/state", credential, json!({})).json()
}

fn create_upload(server: &Server, credential: &str, id: &str, name: &str, size: u64) {
    assert_eq!(
        post_json(
            server,
            "/api/uploads",
            credential,
            json!({"id": id, "name": name, "size": size})
        )
        .status,
        200
    );
}

fn upload(server: &Server, credential: &str, id: &str, offset: u64, data: &[u8]) -> Reply {
    request(
        server,
        "POST",
        &format!("/api/uploads/{id}"),
        credential,
        &format!("X-reshare-offset: {offset}\r\n"),
        data,
    )
}

#[test]
fn qr_link_previews_leave_pairing_to_the_browser() {
    let folder = TestFolder::new();
    let state = Arc::new(Mutex::new(ShareState::new(folder.0.join("received"))));
    let server = Server::start_on(Ipv4Addr::LOCALHOST, 0, state.clone()).unwrap();
    let invite = {
        let mut state = state.lock().unwrap();
        state
            .refresh()
            .unwrap_or_else(|failure| panic!("{}", failure.1));
        state.invite().unwrap().0.to_owned()
    };

    let mut unused = TcpStream::connect((server.address, server.port)).unwrap();
    unused
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    unused.shutdown(Shutdown::Write).unwrap();
    assert_eq!(unused.read(&mut [0]).unwrap(), 0);

    let preview = request(&server, "HEAD", "/", "", "", b"");
    assert_eq!(preview.status, 200);
    assert!(preview.body.is_empty());
    assert!(preview.cookies.is_empty());
    let folder_script = request(&server, "GET", "/save-folder.js", "", "", b"");
    assert_eq!(folder_script.status, 200);
    assert_eq!(folder_script.body, SAVE_FOLDER_JS.as_bytes());
    let logo = request(&server, "GET", "/logo_reShare.png", "", "", b"");
    assert_eq!(logo.status, 200);
    assert_eq!(logo.body, LOGO);

    let host = (server.address, server.port);
    let mut browser = TcpStream::connect(host).unwrap();
    browser
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    browser.write_all(b"GET / HTTP/1.1\r\n").unwrap();
    thread::sleep(Duration::from_millis(100));
    write!(browser, "Host: {}:{}\r\n\r\n", host.0, host.1).unwrap();
    let mut page = String::new();
    browser.read_to_string(&mut page).unwrap();
    assert!(page.starts_with("HTTP/1.1 200 OK\r\n"));
    assert_eq!(page.split_once("\r\n\r\n").unwrap().1, PEER_HTML);
    assert!(state.lock().unwrap().desktop().0.is_empty());

    pair(&server, &state, &invite, "Phone");
}

#[test]
fn transfer_round_trip_and_disconnect_from_both_sides() {
    let folder = TestFolder::new();
    let destination = folder.0.join("received");
    let state = Arc::new(Mutex::new(ShareState::new(destination.clone())));
    let server = Server::start_on(Ipv4Addr::LOCALHOST, 0, state.clone()).unwrap();
    let old_invite = {
        let mut state = state.lock().unwrap();
        state
            .refresh()
            .unwrap_or_else(|failure| panic!("{}", failure.1));
        state.invite().unwrap().0.to_owned()
    };
    let invite = {
        let mut state = state.lock().unwrap();
        state
            .refresh()
            .unwrap_or_else(|failure| panic!("{}", failure.1));
        state.invite().unwrap().0.to_owned()
    };
    assert_eq!(
        post_json(
            &server,
            "/api/pair",
            "",
            json!({"invite": old_invite, "name": "old"})
        )
        .status,
        403
    );
    let (credential, session) = pair(&server, &state, &invite, "Phone");
    let (other, other_id) = pair(&server, &state, &invite, "Tablet");
    let offer = folder.0.join("résumé.txt");
    fs::write(&offer, b"desktop file").unwrap();
    state
        .lock()
        .unwrap()
        .offer(&session, vec![offer])
        .unwrap_or_else(|failure| panic!("{}", failure.1));
    let view = request_state(&server, &credential);
    let id = view["session"]["transfers"][0]["id"].as_str().unwrap();
    let url = format!("/api/downloads/{id}");
    let automatic_url = format!("{url}?auto=1");
    assert_eq!(request(&server, "GET", &url, &other, "", b"").status, 404);
    assert_eq!(request(&server, "GET", &url, "", "", b"").status, 401);
    let first_bytes = request(
        &server,
        "GET",
        &automatic_url,
        &credential,
        "Range: bytes=0-3\r\n",
        b"",
    );
    assert_eq!(first_bytes.status, 206);
    assert_eq!(first_bytes.body, b"desk");
    let rest = request(
        &server,
        "GET",
        &automatic_url,
        &credential,
        "Range: bytes=4-\r\n",
        b"",
    );
    assert_eq!(rest.status, 206);
    assert_eq!(rest.body, b"top file");
    assert_eq!(
        request_state(&server, &credential)["session"]["transfers"][0]["status"],
        "sent"
    );
    assert_eq!(
        request(&server, "GET", &automatic_url, &credential, "", b"").status,
        409
    );
    assert_eq!(
        request(&server, "GET", &url, &credential, "", b"").body,
        b"desktop file"
    );

    let large = folder.0.join("large.bin");
    fs::File::create(&large)
        .unwrap()
        .set_len(16 * 1024 * 1024)
        .unwrap();
    state
        .lock()
        .unwrap()
        .offer(&session, vec![large])
        .unwrap_or_else(|failure| panic!("{}", failure.1));
    let view = request_state(&server, &credential);
    let large_id = view["session"]["transfers"][1]["id"].as_str().unwrap();
    let mut active_download = connect(
        &server,
        "GET",
        &format!("/api/downloads/{large_id}"),
        &credential,
        "",
        b"",
    );
    let mut line = String::new();
    active_download.read_line(&mut line).unwrap();
    assert!(line.contains("200"));

    let upload_id = "00000000000000000000000000000001";
    create_upload(&server, &credential, upload_id, "peer.txt", 6);
    assert_eq!(
        upload(&server, &credential, upload_id, 0, b"abc").json()["bytes"],
        3
    );
    assert_eq!(
        request_state(&server, &credential)["session"]["transfers"][1]["status"],
        "transferring"
    );
    let control = format!("/api/transfers/{upload_id}");
    assert_eq!(
        post_json(&server, &control, &credential, json!({"action":"pause"})).status,
        200
    );
    assert_eq!(
        upload(&server, &credential, upload_id, 3, b"def").status,
        409
    );
    assert_eq!(
        post_json(&server, &control, &credential, json!({"action":"resume"})).status,
        200
    );
    assert_eq!(
        upload(&server, &credential, upload_id, 0, b"abc").json()["bytes"],
        3
    );
    assert_eq!(
        upload(&server, &credential, upload_id, 3, b"def").json()["status"],
        "completed"
    );
    assert_eq!(fs::read(destination.join("peer.txt")).unwrap(), b"abcdef");

    let duplicate = "00000000000000000000000000000002";
    create_upload(&server, &credential, duplicate, "peer.txt", 0);
    assert_eq!(
        upload(&server, &credential, duplicate, 0, b"").json()["name"],
        "peer (1).txt"
    );
    let partial = "00000000000000000000000000000003";
    create_upload(&server, &credential, partial, "unfinished.txt", 100);
    upload(&server, &credential, partial, 0, b"partial");

    assert_eq!(
        post_json(&server, "/api/disconnect", &credential, json!({})).status,
        200
    );
    drop(active_download);
    assert_eq!(request_state(&server, &credential)["state"], "disconnected");
    assert_eq!(
        upload(&server, &credential, partial, 7, b"more").status,
        401
    );
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 2);
    assert_eq!(request_state(&server, &other)["state"], "connected");
    state
        .lock()
        .unwrap()
        .disconnect(&other_id)
        .unwrap_or_else(|failure| panic!("{}", failure.1));
    assert_eq!(request_state(&server, &other)["state"], "disconnected");
    assert_eq!(state.lock().unwrap().desktop().1.len(), 2);
}
