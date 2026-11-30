import { Icon } from "../../shared/Icon";

export type FileStatus = "queued" | "offered" | "transferring" | "paused" | "completed" | "sent" | "cancelled" | "failed";

export interface Transfer {
  id: string;
  name: string;
  direction: "upload" | "download";
  size: number;
  bytes: number;
  status: FileStatus;
  timestamp: number;
  speed: number;
  error: string | null;
}

export interface Device {
  id: string;
  name: string;
  connected: boolean;
  transfers: Transfer[];
}

export type TransferAction = "pause" | "resume" | "cancel" | "retry";

const labels: Record<FileStatus, string> = {
  queued: "Queued", offered: "Ready to download", transferring: "Transferring", paused: "Paused",
  completed: "Saved", sent: "Sent", cancelled: "Cancelled", failed: "Failed",
};

const tones: Partial<Record<FileStatus, string>> = {
  offered: "active", transferring: "active", paused: "warning", completed: "success", sent: "success", failed: "error",
};

const actionLabels: Record<TransferAction, string> = {
  pause: "Pause", resume: "Resume", cancel: "Cancel", retry: "Retry",
};

const activeStatuses: ReadonlySet<FileStatus> = new Set(["queued", "offered", "transferring", "paused"]);

// Counts files that are still offered, queued, active, or paused.
export function activeCount(files: Transfer[]) {
  return files.filter(({ status }) => activeStatuses.has(status)).length;
}

function bytes(number: number) {
  let value = number;
  for (const unit of ["B", "KB", "MB", "GB", "TB", "PB"]) {
    if (value < 1024 || unit === "PB") return value.toLocaleString(undefined, { maximumFractionDigits: value < 10 && unit !== "B" ? 1 : 0 }) + " " + unit;
    value /= 1024;
  }
  return "";
}

function filenameParts(name: string) {
  const dot = name.lastIndexOf(".");
  return dot > 0 && name.length - dot <= 12 ? [name.slice(0, dot), name.slice(dot)] : [name, ""];
}

function controls(file: Transfer): TransferAction[] {
  if (file.status === "paused") return ["resume", "cancel"];
  if (file.status === "offered") return ["cancel"];
  if (file.status === "queued" || file.status === "transferring") return file.direction === "upload" ? ["pause", "cancel"] : ["cancel"];
  if (["cancelled", "failed"].includes(file.status)) return ["retry"];
  return [];
}

// Renders the selected device's files and the actions available for each transfer.
export function TransferList({ device, onAction }: {
  device: Device;
  onAction: (id: string, action: TransferAction) => void;
}) {
  const files = [...device.transfers].reverse().sort((left, right) => Number(activeStatuses.has(right.status)) - Number(activeStatuses.has(left.status)));
  if (!files.length) return <div className="empty empty-state stack"><strong>No transfers yet</strong><p>Files sent or received in this session will appear here.</p></div>;
  return <ul className="transfer-list">{files.map((file) => {
    const [stem, extension] = filenameParts(file.name);
    const percent = file.size ? Math.min(100, Math.round(file.bytes / file.size * 100)) : 0;
    const eta = file.status === "transferring" && file.speed > 0 ? Math.ceil(Math.max(0, file.size - file.bytes) / file.speed) : null;
    return <li className="transfer-item" key={file.id}>
      <div className="heading-row file-heading">
        <div className="transfer-name" title={file.name}><Icon name="file" /><span>{stem}</span><span>{extension}</span></div>
        <span className="badge" data-tone={tones[file.status]}>{labels[file.status]}</span>
      </div>
      <p className="meta">{file.direction === "upload" ? "Incoming" : "Outgoing"} · <span className="mono">{bytes(file.size)}</span> · {new Date(file.timestamp * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}</p>
      {["transferring", "paused"].includes(file.status) && <>
        <progress value={percent} max={100} aria-label={"Progress for " + file.name} />
        <p className="meta mono transfer-metrics">{percent}% · {bytes(file.bytes)}{eta !== null && " · " + bytes(file.speed) + "/s · " + (eta < 60 ? eta + "s" : Math.ceil(eta / 60) + "m") + " left"}</p>
      </>}
      {file.error && <p className="meta file-error">{file.error}</p>}
      {device.connected && controls(file).length > 0 && <div className="actions file-actions">
        {controls(file).map((action) => <button key={action} type="button" aria-label={actionLabels[action] + " " + file.name} onClick={() => onAction(file.id, action)}>{actionLabels[action]}</button>)}
      </div>}
    </li>;
  })}</ul>;
}

