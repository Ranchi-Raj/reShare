import { chooseSaveFolder, saveDownload } from "./save-folder.js";

const $ = (id) => document.getElementById(id);
const pairing = $("pairing");
const send = $("send");
const connectionBadge = $("connection-badge");
const list = $("transfer-list");
const fileInput = $("files");
const dropZone = $("drop-zone");
const downloadMode = $("download-mode");
const downloadWait = $("download-wait");
const retryDownload = $("retry-download");
const setupFolder = $("setup-folder");
const chooseFolder = $("choose-save-folder");
const useBrowserFolder = $("use-browser-folder");
const folderStatus = $("folder-status");
const supportsFolderPicker = window.isSecureContext && typeof window.showDirectoryPicker === "function" &&
  typeof window.FileSystemFileHandle?.prototype.createWritable === "function";
const downloadPreference = "reshare-download-mode";
const downloadStartTimeout = 4000;
let invite = location.hash.slice(1);
const files = new Map();
const rows = new Map();
const labels = {
  queued: "Queued", offered: "Ready to download", transferring: "Transferring", paused: "Paused",
  completed: "Saved on laptop", sent: "Sent", cancelled: "Cancelled", failed: "Failed",
};
const tones = {
  offered: "active", transferring: "active", paused: "warning", completed: "success", sent: "success", failed: "error",
};
const unfinished = new Set(["queued", "offered", "transferring", "paused"]);
const chunkSize = 1024 * 1024;
let session = null;
let sendInProgress = false;
let polling = false;
let explicitlyDisconnected = false;
let revision = 0;
let networkInterrupted = false;
let wasConnected = false;
let pendingDownload;
let saveFolder;
let folderDownload;
let choosingFolder = false;
const folderResults = new Map();

if (invite) history.replaceState(null, "", location.pathname);

try {
  if (localStorage.getItem(downloadPreference) === "manual") downloadMode.value = "manual";
} catch {
  // The mode selector also works for the current page when storage is blocked.
}
$("pair-download-help").hidden = downloadMode.value === "manual";
$("folder-setup").hidden = !supportsFolderPicker;
$("browser-folder-help").hidden = supportsFolderPicker;

async function selectSaveFolder(useReshareSubfolder) {
  choosingFolder = true;
  setupFolder.disabled = chooseFolder.disabled = useBrowserFolder.disabled = true;
  try {
    saveFolder = await chooseSaveFolder(useReshareSubfolder);
    folderStatus.textContent = `Saving to ${saveFolder.name} for this tab.`;
    useBrowserFolder.hidden = false;
  } catch (error) {
    if (error.name !== "AbortError") {
      folderStatus.textContent = "Could not use that folder. Choose Downloads or another writable folder.";
    }
  } finally {
    choosingFolder = false;
    setupFolder.disabled = chooseFolder.disabled = useBrowserFolder.disabled = false;
    if (session) downloadNext();
  }
}

setupFolder.addEventListener("click", () => void selectSaveFolder(true));
chooseFolder.addEventListener("click", () => void selectSaveFolder(false));
useBrowserFolder.addEventListener("click", () => {
  saveFolder = undefined;
  folderStatus.textContent = "Using your browser’s download location.";
  useBrowserFolder.hidden = true;
  if (session) downloadNext();
});

downloadMode.addEventListener("change", () => {
  try {
    localStorage.setItem(downloadPreference, downloadMode.value);
  } catch {
    // Keep using the selected mode until the page reloads.
  }
  $("pair-download-help").hidden = downloadMode.value === "manual";
  if (session) {
    render();
    downloadNext();
  }
});

async function api(path, data, headers = {}) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 20_000);
  try {
    const body = data instanceof Blob ? data : data === undefined ? undefined : JSON.stringify(data);
    if (body && !(body instanceof Blob)) headers["Content-Type"] = "application/json";
    const response = await fetch(path, { method: "POST", body, headers, signal: controller.signal, cache: "no-store" });
    const result = await response.json();
    if (!response.ok) {
      const error = new Error(result.error || "Request failed");
      error.status = response.status;
      throw error;
    }
    return result;
  } finally {
    clearTimeout(timeout);
  }
}

function announce(error) {
  const message = $("message");
  message.textContent = error instanceof Error ? error.message : error || "";
  message.hidden = !error;
}

function stateView(state, code) {
  const connected = state === "connected";
  const wasShowingTransfers = !$("send-panel").hidden;
  const statusCard = $("status-card");
  const statusTitle = $("status-title");
  const active = document.activeElement;
  const titles = {
    join: "Connect to the laptop", pending: "Waiting for approval",
    denied: "Connection declined", disconnected: "Disconnected",
  };
  const hints = {
    join: invite ? "Enter a name so the laptop can recognize this device." : "Scan the QR code on the laptop to connect.",
    pending: "Match this code on the laptop, then approve the request there.",
    denied: "Ask the laptop owner to approve a new request.",
    disconnected: "Scan the laptop’s QR code again to start a new session.",
  };
  $("disconnect").hidden = !connected;
  connectionBadge.hidden = !connected;
  $("send-panel").hidden = !connected;
  $("transfer-panel").hidden = !connected;
  statusCard.hidden = connected;
  statusCard.removeAttribute("aria-busy");
  if (connected) {
    if (!wasShowingTransfers && (active === document.body || statusCard.contains(active))) $("send-title").focus();
    return;
  }
  if (statusTitle.textContent !== titles[state]) {
    statusTitle.textContent = titles[state];
    $("status-text").textContent = hints[state];
  }
  $("pair-code-panel").hidden = state !== "pending";
  if ($("pair-code").textContent !== (code || "")) $("pair-code").textContent = code || "";
  pairing.hidden = !(invite && (state === "join" || state === "denied"));
  const leftWorkspace = wasShowingTransfers &&
    ($("send-panel").contains(active) || $("transfer-panel").contains(active) || active === $("disconnect"));
  if ((pairing.hidden && pairing.contains(active)) || leftWorkspace) statusTitle.focus();
}

async function poll() {
  if (polling || explicitlyDisconnected) return;
  polling = true;
  const current = revision;
  try {
    const result = await api("/api/state");
    if (current !== revision || explicitlyDisconnected) return;
    if (networkInterrupted) {
      networkInterrupted = false;
      announce("");
    }
    if (connectionBadge.dataset.tone !== "success") {
      connectionBadge.textContent = "Connected";
      connectionBadge.dataset.tone = "success";
    }
    send.disabled = false;
    if (session && session.id !== result.session?.id) {
      files.clear();
      resetFolderDownloads();
      pendingDownload = undefined;
      downloadWait.hidden = true;
      announce("");
    }
    session = result.session;
    if (session) {
      wasConnected = true;
      invite = "";
    }
    const display = !session && wasConnected ? "disconnected" :
      result.state === "disconnected" && invite ? "join" : result.state;
    stateView(display, result.code);
    if (session) {
      render();
      downloadNext();
      void pump();
    }
  } catch {
    if (current !== revision || explicitlyDisconnected) return;
    networkInterrupted = true;
    retryDownload.disabled = true;
    send.disabled = true;
    if (connectionBadge.dataset.tone !== "warning") {
      connectionBadge.textContent = "Reconnecting";
      connectionBadge.dataset.tone = "warning";
      announce("The laptop is unreachable. Check your Wi-Fi connection. reShare will try again.");
    }
    if (!$("status-card").hidden && $("status-card").hasAttribute("aria-busy")) {
      $("status-card").removeAttribute("aria-busy");
      $("status-title").textContent = "Reconnecting…";
      $("status-text").textContent = "Keep this page open while reShare retries.";
    }
  } finally {
    polling = false;
  }
}

function byteLabel(number) {
  let value = number;
  for (const unit of ["B", "KB", "MB", "GB", "TB", "PB"]) {
    if (value < 1024 || unit === "PB") return value.toLocaleString(undefined, { maximumFractionDigits: value < 10 && unit !== "B" ? 1 : 0 }) + " " + unit;
    value /= 1024;
  }
}

function randomId() {
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function element(tag, className) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  return node;
}

function createRow() {
  const row = element("li", "transfer-item");
  const header = element("div", "heading-row file-heading");
  const filename = element("div", "transfer-name");
  const icon = $("file-icon").content.cloneNode(true);
  const stem = element("span");
  const extension = element("span");
  filename.append(icon, stem, extension);
  const status = element("span", "badge");
  header.append(filename, status);
  const description = element("p", "meta");
  const progress = element("progress");
  progress.max = 100;
  const metrics = element("p", "meta mono transfer-metrics");
  const details = element("p", "meta");
  const controls = element("div", "actions");
  controls.hidden = true;
  row.append(header, description, progress, metrics, details, controls);
  return { row, filename, stem, extension, status, description, progress, metrics, details, controls, actions: "" };
}

function render() {
  if (!session) return;
  const visible = session.transfers;
  $("empty").hidden = visible.length > 0;
  $("send").disabled = networkInterrupted;
  let previous = null;
  const ordered = [...visible].reverse().sort((left, right) => Number(unfinished.has(right.status)) - Number(unfinished.has(left.status)));
  for (const file of ordered) {
    let row = rows.get(file.id);
    if (!row) {
      row = createRow();
      rows.set(file.id, row);
    }
    const next = previous ? previous.nextElementSibling : list.firstElementChild;
    if (row.row !== next) list.insertBefore(row.row, next);
    updateRow(row, file);
    previous = row.row;
  }
  const ids = new Set(visible.map((file) => file.id));
  for (const [id, row] of rows) {
    if (!ids.has(id)) {
      row.row.remove();
      rows.delete(id);
    }
  }
}

function downloadLink(file, automatic = false) {
  const link = element("a", "button primary");
  link.textContent = "Download";
  link.href = "/api/downloads/" + file.id + (automatic ? "?auto=1" : "");
  link.download = file.name;
  if (!automatic) link.addEventListener("click", (event) => {
    if (folderResults.get(file.id)?.error) {
      folderResults.delete(file.id);
      if (file.status === "offered") pendingDownload = { id: file.id, retryAt: Date.now() + downloadStartTimeout };
      return;
    }
    if (!saveFolder) return;
    event.preventDefault();
    if (session && !folderDownload && !networkInterrupted) void downloadToFolder(file, false);
  });
  return link;
}

function resetFolderDownloads() {
  folderDownload?.controller.abort();
  folderDownload = undefined;
  folderResults.clear();
}

async function downloadToFolder(file, automatic) {
  const folder = saveFolder;
  const controller = new AbortController();
  const active = { id: file.id, controller };
  folderDownload = active;
  render();
  try {
    const url = "/api/downloads/" + file.id + (automatic ? "?auto=1" : "");
    const name = await saveDownload(folder, file.name, url, controller.signal);
    if (folderDownload === active) folderResults.set(file.id, { name });
  } catch (error) {
    if (folderDownload === active && !controller.signal.aborted) {
      folderResults.set(file.id, { error: "Could not save to the chosen folder. Use Download to save through your browser." });
      if (error.name === "NotAllowedError" && saveFolder === folder) {
        saveFolder = undefined;
        useBrowserFolder.hidden = true;
        folderStatus.textContent = "Folder access expired. Using your browser’s download location.";
      }
    }
  } finally {
    if (folderDownload === active) {
      folderDownload = undefined;
      if (session) render();
      void poll();
    }
  }
}

function startDownload(file) {
  pendingDownload = { id: file.id, retryAt: Date.now() + downloadStartTimeout };
  downloadWait.hidden = true;
  const link = downloadLink(file, true);
  link.hidden = true;
  document.body.append(link);
  link.click();
  link.remove();
}

function downloadNext() {
  const incoming = session.transfers.filter((file) => file.direction === "download");
  const pending = incoming.find((file) => file.id === pendingDownload?.id);
  if (pending?.status === "transferring") pendingDownload.retryAt = Date.now() + downloadStartTimeout;
  else if (pending?.status !== "offered") pendingDownload = undefined;
  const waiting = downloadMode.value === "manual" || choosingFolder || folderDownload ||
    incoming.some((file) => file.status === "transferring");
  downloadWait.hidden = waiting || !pendingDownload || Date.now() < pendingDownload.retryAt;
  retryDownload.disabled = networkInterrupted;
  // Keep one request pending while the browser may be showing its download prompt.
  if (waiting || networkInterrupted || pendingDownload) return;
  const next = incoming.find((file) => file.status === "offered" && !folderResults.has(file.id));
  if (!next) return;
  if (saveFolder) void downloadToFolder(next, true);
  else startDownload(next);
}

retryDownload.addEventListener("click", () => {
  if (downloadWait.hidden || networkInterrupted) return;
  const file = session?.transfers.find((file) => file.id === pendingDownload?.id && file.status === "offered");
  if (!file) return;
  if (saveFolder) {
    pendingDownload = undefined;
    downloadWait.hidden = true;
    void downloadToFolder(file, true);
  } else startDownload(file);
});

function updateRow(row, file) {
  const saving = folderDownload?.id === file.id;
  const folderResult = folderResults.get(file.id);
  const split = file.name.lastIndexOf(".");
  const showExtension = split > 0 && file.name.length - split <= 12;
  row.filename.title = file.name;
  row.stem.textContent = showExtension ? file.name.slice(0, split) : file.name;
  row.extension.textContent = showExtension ? file.name.slice(split) : "";
  row.status.textContent = saving && file.status !== "transferring" ? "Saving" :
    folderResult?.name ? "Saved on this device" : folderResult?.error ? "Save failed" : labels[file.status];
  row.status.dataset.tone = saving ? "active" : folderResult?.error ? "error" : tones[file.status] || "";
  const direction = file.direction === "upload" ? "Outgoing" : "Incoming";
  row.description.textContent = direction + " · " + byteLabel(file.size) + " · " +
    new Date(file.timestamp * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const running = file.status === "transferring" || file.status === "paused";
  row.progress.hidden = !running;
  row.metrics.hidden = !running;
  if (running) {
    const percent = file.size ? Math.min(100, Math.round(file.bytes / file.size * 100)) : 0;
    row.progress.value = percent;
    row.progress.setAttribute("aria-label", "Progress for " + file.name);
    const eta = file.status === "transferring" && file.speed > 0 ? Math.ceil(Math.max(0, file.size - file.bytes) / file.speed) : null;
    row.metrics.textContent = percent + "% · " + byteLabel(file.bytes) + (eta !== null ? " · " + byteLabel(file.speed) + "/s" : "") +
      (eta !== null ? " · " + (eta < 60 ? eta + "s" : Math.ceil(eta / 60) + "m") + " left" : "");
  }
  const local = files.get(file.id);
  const missing = file.direction === "upload" && unfinished.has(file.status) && !local;
  const details = folderResult?.error || file.error || (missing ? "The source file is unavailable. Cancel this upload and select it again." :
    local?.blocked ? "The upload was interrupted. Continue from the last confirmed byte." : "");
  row.details.textContent = details;
  row.details.classList.toggle("file-error", file.status === "failed" || Boolean(folderResult?.error));
  row.details.hidden = !details;
  const actions = [];
  if (file.direction === "download") {
    const otherDownload = session.transfers.some((item) => item.id !== file.id && item.direction === "download" && item.status === "transferring");
    const manual = downloadMode.value === "manual";
    const downloadable = file.status === "failed" ||
      ((manual || folderResult?.error) && ["offered", "sent"].includes(file.status));
    if (!folderDownload && !otherDownload && downloadable) {
      actions.push("Download");
    }
    if (file.status === "transferring") actions.push("Cancel");
  } else {
    if (local && unfinished.has(file.status)) {
      if (file.status === "paused") actions.push("Resume");
      if (local.blocked && file.status !== "paused") actions.push("Continue");
      if (!local.blocked && ["transferring", "queued"].includes(file.status)) actions.push("Pause");
    }
    if (unfinished.has(file.status)) actions.push("Cancel");
    if (local && ["failed", "cancelled"].includes(file.status)) actions.push("Retry");
  }
  const key = actions.join(",");
  if (row.actions === key) return;
  row.actions = key;
  row.controls.replaceChildren(...actions.map((action) => {
    if (action === "Download") return downloadLink(file);
    const button = element("button");
    button.type = "button";
    button.textContent = action;
    button.setAttribute("aria-label", action + " " + file.name);
    button.onclick = () => void control(file.id, action.toLowerCase());
    return button;
  }));
  row.controls.hidden = !actions.length;
}

async function control(id, action) {
  announce("");
  const local = files.get(id);
  try {
    if (action !== "continue") await api("/api/transfers/" + id, { action });
    if (action === "cancel" && folderDownload?.id === id) folderDownload.controller.abort();
    if (local && ["continue", "retry", "resume"].includes(action)) local.blocked = false;
    revision++;
  } catch (error) {
    announce(error);
  }
  await poll();
}

async function pump() {
  if (sendInProgress || !session || explicitlyDisconnected || networkInterrupted) return;
  const uploading = session.transfers.find((file) => file.direction === "upload" && file.status === "transferring");
  const queued = session.transfers.find((file) => file.direction === "upload" && file.status === "queued" && files.has(file.id) && !files.get(file.id).blocked);
  const transfer = uploading || queued;
  const local = transfer && files.get(transfer.id);
  if (!local || local.blocked) return;
  const sessionId = session.id;
  let offset = transfer.bytes;
  sendInProgress = true;
  try {
    while (session?.id === sessionId && !explicitlyDisconnected) {
      const status = session.transfers.find((file) => file.id === transfer.id)?.status;
      if (!["queued", "transferring"].includes(status)) break;
      const result = await api("/api/uploads/" + transfer.id, local.file.slice(offset, offset + chunkSize), {
        "Content-Type": "application/octet-stream",
        "X-reShare-Offset": String(offset),
      });
      offset = result.bytes;
      if (result.status === "completed") {
        files.delete(transfer.id);
        break;
      }
    }
  } catch (error) {
    if (!error.status) {
      local.blocked = true;
      announce("Upload interrupted. Choose Continue to resume.");
    }
  } finally {
    sendInProgress = false;
    revision++;
    if (!polling) await poll();
  }
}

pairing.addEventListener("submit", async (event) => {
  event.preventDefault();
  const button = pairing.querySelector("button");
  button.disabled = true;
  button.textContent = "Requesting connection…";
  announce("");
  try {
    const result = await api("/api/pair", { invite, name: $("device-name").value });
    revision++;
    stateView("pending", result.code);
    if (document.activeElement === document.body) $("status-title").focus();
  } catch (error) {
    announce(error);
  } finally {
    button.disabled = false;
    button.textContent = "Request connection";
  }
});

$("disconnect").addEventListener("click", async () => {
  if (session?.transfers.some((file) => unfinished.has(file.status)) &&
      !confirm("Disconnect from the laptop? Unfinished transfers will stop. Completed files will stay on disk.")) return;
  const button = $("disconnect");
  button.disabled = true;
  try {
    await api("/api/disconnect");
    explicitlyDisconnected = true;
    revision++;
    session = null;
    files.clear();
    resetFolderDownloads();
    pendingDownload = undefined;
    downloadWait.hidden = true;
    announce("");
    stateView("disconnected");
  } catch (error) {
    announce(error);
  } finally {
    button.disabled = false;
  }
});

send.onclick = () => fileInput.click();

async function queueFiles(selection) {
  if (!selection.length || !session || networkInterrupted) return;
  announce("");
  const sessionId = session.id;
  for (const file of selection) {
    if (session?.id !== sessionId || explicitlyDisconnected) break;
    const id = randomId();
    files.set(id, { file, blocked: false });
    try {
      await api("/api/uploads", { id, name: file.name, size: file.size });
    } catch (error) {
      files.delete(id);
      announce(error);
      break;
    }
  }
  revision++;
  await poll();
}

fileInput.addEventListener("change", () => {
  const selection = Array.from(fileInput.files);
  fileInput.value = "";
  void queueFiles(selection);
});

dropZone.addEventListener("dragover", (event) => {
  if (!event.dataTransfer.types.includes("Files")) return;
  event.preventDefault();
  const ready = Boolean(session) && !networkInterrupted;
  event.dataTransfer.dropEffect = ready ? "copy" : "none";
  dropZone.classList.toggle("drag-over", ready);
});

dropZone.addEventListener("dragleave", (event) => {
  if (!dropZone.contains(event.relatedTarget)) dropZone.classList.remove("drag-over");
});

dropZone.addEventListener("drop", (event) => {
  event.preventDefault();
  dropZone.classList.remove("drag-over");
  if (!networkInterrupted) void queueFiles(Array.from(event.dataTransfer.files));
});

document.addEventListener("visibilitychange", () => { if (!document.hidden) void poll(); });
setInterval(() => void poll(), 800);
void poll();
