mod destination;
mod dialog;
mod files;
mod http;
mod network;
mod state;

use http::Server;
use network::Adapter;
use serde::Serialize;
use state::{Fault, RequestView, SessionView, ShareState};
use std::{
    net::Ipv4Addr,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

type Shared = Arc<Mutex<ShareState>>;

pub(crate) struct TransferService {
    state: Shared,
    folder_preference: PathBuf,
    server: Mutex<Option<Server>>,
    network_error: Mutex<Option<String>>,
}

impl TransferService {
    // Loads the saved destination or uses the default for incoming files.
    pub(crate) fn new(default_folder: PathBuf, folder_preference: PathBuf) -> Self {
        let folder = destination::load(&folder_preference).unwrap_or(default_folder);
        Self {
            state: Arc::new(Mutex::new(ShareState::new(folder))),
            folder_preference,
            server: Mutex::new(None),
            network_error: Mutex::new(None),
        }
    }

    pub(crate) fn start(&self, address: Option<Ipv4Addr>) -> Result<(), String> {
        let result = self.start_inner(address);
        *self.network_error.lock().unwrap() = result.as_ref().err().cloned();
        result
    }

    fn start_inner(&self, address: Option<Ipv4Addr>) -> Result<(), String> {
        let adapters = network::adapters()
            .map_err(|error| format!("Could not list network adapters: {error}"))?;
        let mut current = self.server.lock().unwrap();
        let adapter = address
            .or_else(|| {
                current
                    .as_ref()
                    .filter(|server| adapters.iter().any(|item| item.address == server.address))
                    .map(|server| server.address)
            })
            .or_else(|| adapters.first().map(|adapter| adapter.address))
            .filter(|address| adapters.iter().any(|adapter| adapter.address == *address))
            .ok_or_else(|| {
                "No usable IPv4 network was found. Connect to Wi-Fi and try again.".to_owned()
            })?;
        if current
            .as_ref()
            .is_some_and(|server| server.address == adapter)
        {
            return Ok(());
        }
        let server = Server::start(adapter, self.state.clone()).map_err(|error| format!(
            "Could not listen on {adapter}:41235. Close any other reShare instance and try again. {error}"
        ))?;
        let mut state = self.state.lock().unwrap();
        state.disconnect_all();
        state.refresh().map_err(message)?;
        *current = Some(server);
        Ok(())
    }

    pub(crate) fn stop(&self) {
        self.server.lock().unwrap().take();
        self.state.lock().unwrap().disconnect_all();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Dashboard {
    adapters: Vec<Adapter>,
    address: Option<Ipv4Addr>,
    join_url: Option<String>,
    expires_in: u64,
    network_error: Option<String>,
    folder: PathBuf,
    requests: Vec<RequestView>,
    sessions: Vec<SessionView>,
}

fn message(error: Fault) -> String {
    error.1
}

// Reads the network status, pairing requests, and device sessions.
#[tauri::command]
pub(crate) fn dashboard(service: State<'_, TransferService>) -> Dashboard {
    let mut network_error = service.network_error.lock().unwrap().clone();
    let adapters = network::adapters().unwrap_or_else(|error| {
        network_error = Some(format!("Could not list network adapters: {error}"));
        Vec::new()
    });
    let mut server = service.server.lock().unwrap();
    let mut state = service.state.lock().unwrap();
    if server.as_ref().is_some_and(|server| {
        !adapters
            .iter()
            .any(|adapter| adapter.address == server.address)
    }) {
        server.take();
        state.disconnect_all();
        network_error = Some(
            "The selected network is unavailable. Reconnect to Wi-Fi and try again.".to_owned(),
        );
        *service.network_error.lock().unwrap() = network_error.clone();
    }
    state.sweep();
    let (requests, sessions) = state.desktop();
    let invite = state.invite();
    let join_url = server.as_ref().zip(invite).map(|(server, (token, _))| {
        format!("http://{}:{}/#{}", server.address, server.port, token)
    });
    Dashboard {
        adapters,
        address: server.as_ref().map(|server| server.address),
        join_url,
        expires_in: invite.map_or(0, |(_, remaining)| remaining),
        network_error,
        folder: state.folder.clone(),
        requests,
        sessions,
    }
}

// Starts sharing on the selected network interface.
#[tauri::command]
pub(crate) fn start_sharing(
    service: State<'_, TransferService>,
    address: Option<Ipv4Addr>,
) -> Result<(), String> {
    service.start(address)
}

// Replaces the current pairing link.
#[tauri::command]
pub(crate) fn refresh_invite(service: State<'_, TransferService>) -> Result<(), String> {
    if service.server.lock().unwrap().is_none() {
        return Err("Connect to a local network first".to_owned());
    }
    service.state.lock().unwrap().refresh().map_err(message)
}

// Approves or denies a pending browser pairing request.
#[tauri::command]
pub(crate) fn decide_pairing(
    service: State<'_, TransferService>,
    id: String,
    approve: bool,
) -> Result<(), String> {
    service
        .state
        .lock()
        .unwrap()
        .decide(&id, approve)
        .map_err(message)
}

// Ends a device session and cancels its unfinished transfers.
#[tauri::command]
pub(crate) fn disconnect_device(
    service: State<'_, TransferService>,
    id: String,
) -> Result<(), String> {
    service
        .state
        .lock()
        .unwrap()
        .disconnect(&id)
        .map_err(message)
}

// Opens the file picker and offers the chosen files to the selected device.
#[tauri::command]
pub(crate) async fn send_files(
    window: WebviewWindow,
    service: State<'_, TransferService>,
    id: String,
) -> Result<(), String> {
    let paths = tauri::async_runtime::spawn_blocking(move || dialog::pick(&window, false))
        .await
        .map_err(|error| error.to_string())??;
    if paths.is_empty() {
        return Ok(());
    }
    service
        .state
        .lock()
        .unwrap()
        .offer(&id, paths)
        .map_err(message)
}

// Changes the destination for future uploads.
#[tauri::command]
pub(crate) async fn choose_folder(
    window: WebviewWindow,
    service: State<'_, TransferService>,
) -> Result<(), String> {
    let paths = tauri::async_runtime::spawn_blocking(move || dialog::pick(&window, true))
        .await
        .map_err(|error| error.to_string())??;
    if let Some(path) = paths.first() {
        let mut state = service.state.lock().unwrap();
        destination::save(&service.folder_preference, path)
            .map_err(|error| format!("Could not change the save location: {error}"))?;
        state.folder = path.clone();
    }
    Ok(())
}

// Opens the current receive folder in the file manager.
#[tauri::command]
pub(crate) fn open_folder(
    app: AppHandle,
    service: State<'_, TransferService>,
) -> Result<(), String> {
    let folder = service.state.lock().unwrap().folder.clone();
    std::fs::create_dir_all(&folder)
        .map_err(Fault::disk)
        .map_err(message)?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| error.to_string())
}

// Applies a control to one transfer in the selected device session.
#[tauri::command]
pub(crate) fn control_transfer(
    service: State<'_, TransferService>,
    session_id: String,
    id: String,
    action: String,
) -> Result<(), String> {
    service
        .state
        .lock()
        .unwrap()
        .control(&session_id, &id, &action, false)
        .map_err(message)
}
