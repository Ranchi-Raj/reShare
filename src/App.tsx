import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { PairingCard, type Network } from "./features/pairing/PairingCard";
import { activeCount, TransferList, type Device, type TransferAction } from "./features/transfers/TransferList";
import { Icon } from "./shared/Icon";
import "./shared/theme.css";
import "./App.css";

interface Dashboard extends Network {
  folder: string;
  requests: { id: string; name: string; code: string }[];
  sessions: Device[];
}

// Renders the desktop workspace for pairing devices and managing transfers.
function App() {
  const [dashboard, setDashboard] = useState<Dashboard>();
  const [selected, setSelected] = useState<string>();
  const [error, setError] = useState("");
  const [dashboardError, setDashboardError] = useState(false);
  const [busy, setBusy] = useState(false);
  const [confirmation, setConfirmation] = useState<{ title: string; message: string; label: string; action: () => void }>();
  const dialog = useRef<HTMLDialogElement>(null);
  const version = useRef(0);

  const refresh = useCallback(async () => {
    const request = ++version.current;
    try {
      const result = await invoke<Dashboard>("dashboard");
      if (request === version.current) {
        setDashboard(result);
        setDashboardError(false);
      }
    } catch {
      if (request === version.current) setDashboardError(true);
    }
  }, []);

  useEffect(() => {
    let timer: number;
    let stopped = false;
    async function poll() {
      await refresh();
      if (!stopped) timer = window.setTimeout(() => void poll(), 750);
    }
    void poll();
    return () => { stopped = true; window.clearTimeout(timer); };
  }, [refresh]);

  useEffect(() => {
    if (confirmation && !dialog.current?.open) dialog.current?.showModal();
  }, [confirmation]);

  const device = dashboard?.sessions.find((item) => item.id === selected) ??
    dashboard?.sessions.find((item) => item.connected) ?? dashboard?.sessions[0];
  const connected = dashboard?.sessions.filter((item) => item.connected).length ?? 0;
  function run(command: string, args?: Record<string, unknown>) {
    setError("");
    void invoke(command, args).then(refresh, (error) => setError(String(error)));
  }

  async function pick(command: string, args?: Record<string, unknown>) {
    setBusy(true);
    setError("");
    try {
      await invoke(command, args);
      await refresh();
    } catch (error) {
      setError(String(error));
    } finally {
      setBusy(false);
    }
  }

  function disconnect(device: Device) {
    const action = () => run("disconnect_device", { id: device.id });
    if (activeCount(device.transfers)) setConfirmation({ title: "Disconnect this device?", message: "Unfinished transfers will stop. Completed files will stay on disk.", label: "Disconnect", action });
    else action();
  }

  function changeNetwork(address?: string) {
    const action = () => run("start_sharing", address ? { address } : undefined);
    if (dashboard?.sessions.some((item) => item.connected)) {
      setConfirmation({ title: "Switch networks?", message: "Switching networks will disconnect all devices and stop unfinished transfers.", label: "Switch network", action });
    } else action();
  }

  return <div className="desktop">
    <main className="workspace stack">
      <div className="setup">
        <div className="setup-local stack">
          <header>
            <h1 className="desktop-brand">
              <img className="brand-mark" src="/logo_reShare.png" alt="" width={64} height={64} />
              reShare
            </h1>
          </header>
          {dashboard && <section className="card folder stack" aria-labelledby="folder-heading">
            <div className="section-label"><span className="icon-tile"><Icon name="folder" /></span><h2 id="folder-heading">Save location</h2></div>
            <p className="meta mono folder-path" title={dashboard.folder}>{dashboard.folder}</p>
            <div className="actions">
              <button className="compact-action" disabled={busy} onClick={() => void pick("choose_folder")}>Change folder</button>
              <button className="compact-action" onClick={() => run("open_folder")}>Open folder</button>
            </div>
          </section>}
          <a className="card support-card" href="https://www.instagram.com/raj_adi3" target="_blank" rel="noreferrer">
            <span className="icon-tile"><Icon name="instagram" /></span>
            <span className="support-card-copy"><strong>Contact developer</strong>{" "}<span className="meta">@raj_adi3</span></span>
          </a>
        </div>
        {dashboard && <PairingCard network={dashboard} onStart={changeNetwork} onRefresh={() => run("refresh_invite")} />}
      </div>
      {error && <div className="notice error heading-row" role="alert"><p>{error}</p><button onClick={() => setError("")}>Dismiss</button></div>}
      {dashboardError && <div className="notice error heading-row" role="alert"><p>Couldn’t load device or transfer updates. reShare will try again.</p><button onClick={() => void refresh()}>Retry now</button></div>}
      {!dashboard && !dashboardError && <p className="glass empty" role="status">Starting reShare…</p>}
      {dashboard && <div className="activity card">
        <section className="devices stack" aria-labelledby="devices-heading">
          <div className="heading-row activity-heading">
            <div className="section-label"><span className="icon-tile"><Icon name="devices" /></span><h2 id="devices-heading">Devices</h2></div>
            <span className="badge" data-tone={connected ? "success" : undefined}>{connected} connected</span>
          </div>
          <div className="activity-scroll" role="region" aria-label="Device list" tabIndex={0}>
            {dashboard.requests.length > 0 && <ul className="request-list">
              {dashboard.requests.map((request) => <li key={request.id} className="notice stack">
                <div className="heading-row"><h3>{request.name}</h3><span className="badge" data-tone="warning">Pairing request</span></div>
                <div className="request-code"><p className="muted">Match the code on the other device.</p><strong className="pair-code">{request.code}</strong></div>
                <div className="actions">
                  <button className="primary" onClick={() => run("decide_pairing", { id: request.id, approve: true })}>Approve</button>
                  <button onClick={() => run("decide_pairing", { id: request.id, approve: false })}>Deny</button>
                </div>
              </li>)}
            </ul>}
            {!dashboard.sessions.length && !dashboard.requests.length && <div className="empty empty-state stack">
              <strong>No devices connected</strong>
              <p>{dashboard.joinUrl ? "Devices appear here after you approve them." : "Pair a device to send and receive files."}</p>
            </div>}
            {dashboard.sessions.length > 0 && <ul className="device-list">
              {dashboard.sessions.map((item) => <li className="device-card" key={item.id}>
                <button type="button" className="device-row" aria-pressed={selected === item.id} onClick={() => setSelected(item.id)}>
                  <span className="icon-tile"><Icon name="devices" /></span>
                  <span className="device-info"><strong title={item.name}>{item.name}</strong><span className="meta">{activeCount(item.transfers)} active transfers</span></span>
                  <span className="badge" data-tone={item.connected ? "success" : undefined}>{item.connected ? "Connected" : "Disconnected"}</span>
                </button>
                {item.connected && selected === item.id && <div className="actions device-actions">
                  <button type="button" className="danger compact-action" aria-label={`Disconnect from ${item.name}`} onClick={() => disconnect(item)}>Disconnect</button>
                  <button type="button" className="send compact-action" aria-label={`Send files to ${item.name}`} disabled={busy} onClick={() => void pick("send_files", { id: item.id })}><Icon name="send" /> Send files</button>
                </div>}
              </li>)}
            </ul>}
          </div>
        </section>
        <section className="session stack" aria-labelledby="session-heading">
          <div className="section-label activity-heading">
            <span className="icon-tile"><Icon name="tray" /></span>
            <div><h2 id="session-heading">Transfers</h2>{device && <p className="meta session-name" title={device.name}>{device.name}</p>}</div>
          </div>
          <div key={device?.id} className="activity-scroll" role="region" aria-label="Transfer list" tabIndex={0}>
            {device ? <TransferList device={device} onAction={(id: string, action: TransferAction) => run("control_transfer", { sessionId: device.id, id, action })} /> : <div className="empty empty-state stack">
              <strong>No transfers yet</strong><p>Pair a device to start sharing files.</p>
            </div>}
          </div>
        </section>
      </div>}
    </main>
    <dialog ref={dialog} className="confirmation glass stack" aria-labelledby="confirmation-heading" aria-describedby="confirmation-message" onClose={() => setConfirmation(undefined)}>
      <div className="section-label"><span className="icon-tile"><Icon name="alert" /></span><h2 id="confirmation-heading">{confirmation?.title}</h2></div>
      <p className="muted" id="confirmation-message">{confirmation?.message}</p>
      <div className="actions">
        <button autoFocus onClick={() => dialog.current?.close()}>Cancel</button>
        <button className="danger" onClick={() => { confirmation?.action(); dialog.current?.close(); }}>{confirmation?.label}</button>
      </div>
    </dialog>
  </div>;
}

export default App;
