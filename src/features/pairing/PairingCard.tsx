import { useMemo, useState } from "react";
import { Icon } from "../../shared/Icon";
import { qrPath } from "./qr";

export interface Network {
  adapters: { address: string; name: string }[];
  address: string | null;
  joinUrl: string | null;
  expiresIn: number;
  networkError: string | null;
}

function copy(text: string) {
  if (navigator.clipboard) {
    return navigator.clipboard.writeText(text);
  }
  return Promise.reject(new Error("Clipboard is unavailable. Select and copy the link."));
}

// Displays the join QR code, link, and network selection controls.
export function PairingCard({ network, onStart, onRefresh }: {
  network: Network;
  onStart: (address?: string) => void;
  onRefresh: () => void;
}) {
  const [copied, setCopied] = useState<string>();
  const [copyError, setCopyError] = useState<string>();
  const path = useMemo(() => network.joinUrl ? qrPath(network.joinUrl) : null, [network.joinUrl]);
  const expires = Math.floor(network.expiresIn / 60) + ":" + String(network.expiresIn % 60).padStart(2, "0");
  const activeAdapter = network.adapters.find((adapter) => adapter.address === network.address);

  async function copyLink() {
    if (!network.joinUrl) return;
    try {
      await copy(network.joinUrl);
      setCopied(network.joinUrl);
      setCopyError(undefined);
    } catch {
      setCopyError(network.joinUrl);
    }
  }

  return <section className="glass pairing stack" aria-labelledby="pair-heading">
    <div className="pairing-heading stack">
      <h2 id="pair-heading">Connect a device</h2>
      {network.joinUrl && <p className="muted">Scan the QR code or open the link on the same Wi-Fi.</p>}
    </div>
    <div className="pairing-body">
      {network.joinUrl ? <div className="pairing-scan stack">
        {path && <div className="qr">
          <svg role="img" aria-label="QR code for connecting to reShare" viewBox="0 0 41 41" shapeRendering="crispEdges">
            <rect width="41" height="41" className="qr-paper" />
            <path d={path} className="qr-ink" />
          </svg>
        </div>}
        <button className="compact-action" onClick={onRefresh}><Icon name="refresh" /> Refresh link</button>
      </div> : <div className="stack pairing-unavailable">
        <span className="badge" data-tone="warning">{network.address ? "Link expired" : "Offline"}</span>
        <p className="muted">{network.address ? "Generate a new QR code to pair a device." : "Connect this computer to a Wi-Fi network to pair a device."}</p>
        <button className="primary" onClick={network.address ? onRefresh : () => onStart()}><Icon name="refresh" />{network.address ? "Generate QR" : "Try again"}</button>
      </div>}
      {(network.joinUrl || network.adapters.length > 0) && <div className="pairing-controls stack">
        {network.joinUrl && <div className="pairing-link-group stack">
          <label className="meta" htmlFor="join-link">Join link</label>
          <div className="pairing-link">
            <input id="join-link" className="join-link mono" readOnly value={network.joinUrl} onFocus={(event) => event.currentTarget.select()} />
            <button className="primary compact-action" onClick={() => void copyLink()}><Icon name={copied === network.joinUrl ? "check" : "link"} /><span aria-live="polite">{copied === network.joinUrl ? "Copied" : "Copy link"}</span></button>
          </div>
          <p className="meta">Link expires in <span className="mono">{expires}</span></p>
          {copyError && copyError === network.joinUrl && <p className="meta" role="status">Select the join link to copy it manually.</p>}
        </div>}
        {network.adapters.length > 0 && (network.adapters.length === 1 && activeAdapter ?
          <div className="adapter-control stack">
            <p className="meta">Network adapter</p>
            <p className="adapter-name"><span>{activeAdapter.name}</span> <span className="meta mono">{activeAdapter.address}</span></p>
          </div> : <label className="adapter-control stack meta">
            Network adapter
            <select className="mono" value={network.address ?? ""} onChange={(event) => onStart(event.currentTarget.value)}>
              {!network.address && <option value="" disabled>Select an adapter</option>}
              {network.adapters.map((adapter) => <option key={adapter.address} value={adapter.address}>{adapter.name} · {adapter.address}</option>)}
            </select>
          </label>)}
      </div>}
    </div>
    {network.networkError && <p className="notice error meta" role="alert">{network.networkError}</p>}
  </section>;
}
