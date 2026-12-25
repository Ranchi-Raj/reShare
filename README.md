# reShare

reShare sends files between a Windows laptop and a browser on the same Wi-Fi network.

## Run on Windows

- Run `npm run tauri dev` to open the desktop app during development.
- Run `npm run tauri build` for a release. The executable is `src-tauri/target/release/tauri-app.exe`.
- Scan the desktop QR code with another device on the same trusted Wi-Fi network. Match the pairing code and approve the request on the laptop. If Windows Firewall prompts, allow reShare on private networks.
- Select the connected device to send files or see its transfer history. Use **Disconnect** on either device to end the session.
- Incoming files save automatically to `reShare` in your Downloads folder by default. Use **Change folder** to pick a different location. Browser peers use their browser’s download settings and can point them at a reShare folder.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

## Future updates
We will be rolling out the desktop app in Microsoft store in due time now
