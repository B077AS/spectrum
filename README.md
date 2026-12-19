<h1 align="center">
  <img src=".github/assets/icon.png" alt="Spectrum icon" width="96" height="96"><br>
  Spectrum
</h1>

<p align="center">
  <b>Color the folders in Windows Explorer.</b><br>
  Any color | Right-click menu | Saved in the folder | Nothing runs in the background
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-orange?logo=rust&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white">
  <img alt="Windows" src="https://img.shields.io/badge/Windows-0078D4">
  <img alt="License: MIT" src="https://img.shields.io/badge/License-MIT-blue">
</p>

---

<p align="center">
  <a href="https://github.com/B077AS/spectrum/releases/latest"><b>Download for Windows</b></a>
</p>

**Pick a color, and the folder changes.** Spectrum gives any folder a color: choose one of twelve, type a color code, or
fine-tune it with sliders. The change shows in Explorer and on the Desktop at once, stays after a restart, and needs no
program running in the background. No account, no icon packs to install, nothing sent anywhere.

## What you can do

### Color any folder

- Twelve ready colors, plus hue, saturation and lightness sliders for anything else
- **Paste a color code** and the preview follows: `#3B82F6`, `3b82f6`, `#38f`, `rgb(59, 130, 246)` or `hsl(217, 91%, 60%)`
- A live preview of the real icon, so what you see is what Explorer shows
- Add folders with a button or by dropping them on the window, and change or reset them any time
- Works on special folders such as Documents and Downloads: their own settings are kept, and the original icon comes back on reset

### From the right-click menu

- **Color with Spectrum** on any folder, with the colors as a submenu, **Custom color...** and **Reset to default**
- Several folders at once: select them all, right-click, pick a color
- On Windows 11 it sits under "Show more options"; turn it off in Settings if you do not want it

### Colors that stay

- The color is stored **in the folder itself**, as a hidden `desktop.ini`: it survives restarts, renames and moves, and works
  even when Spectrum is closed or uninstalled
- The icons are made on your computer from Windows' own folder icon, so they follow your version of Windows and no artwork is
  shipped or swapped
- Everything is reversible: Spectrum remembers what each folder looked like before, and can put them all back

### Simple and light

- Follows the system light or dark theme
- Small download, uses the web view Windows already has
- Checks for updates when it opens and every few hours while it stays open, or when you ask in Settings

## Get started

Grab the latest build from the [Releases page](https://github.com/B077AS/spectrum/releases/latest):

| Download | How to run it |
|---|---|
| **Windows:** `Spectrum-Setup.exe` | Run the installer (per user, no admin rights needed) |

The app **updates itself**. You can ignore the other files on the release page.

- Tested on Windows 11. Windows 10 should work but has not been tried.
- The installer is not code-signed, so SmartScreen may warn you on first run.
- Uninstalling asks whether to put your folders back to their default color. Choose No and the colors stay.

## Where your data lives

On your computer, in `%LOCALAPPDATA%\Spectrum`: `folders.json` (the folders you colored, and what each looked like before),
the generated `icons` folder, and a small log. Settings shows these locations with buttons to open them.

## FAQ

**Does it run in the background?** No. Explorer reads the color from the folder, so Spectrum only needs to be open while you
change something.

**Do my colors disappear if I delete Spectrum?** No. The colors live in the folders. Use **Reset all** in Settings first if you
want the default icons back, or answer Yes when the uninstaller asks.

**Why not Electron?** Spectrum uses the system's own web view, so there is no bundled browser: a smaller download and less
memory.

**Does it send data anywhere?** No. The only network request is the update check, which contacts GitHub.

**Why is the menu under "Show more options" on Windows 11?** A top-level entry needs a signed package with a shell extension.
That is planned, not done.

## For developers

Rust handles everything that touches Windows: recoloring the folder icon, writing `desktop.ini`, the shell notifications and
the right-click menu. The window is plain HTML, CSS and JavaScript with no build step, shown by [Tauri 2](https://tauri.app).

<details>
<summary><b>How it works</b></summary>

<br>

- **The icon.** Windows' folder icon is read at run time (`SHGetStockIconInfo` and `PrivateExtractIconsW`), recolored with an
  HSL shift that leaves white, gray and black pixels alone, and packed into a multi-size `.ico` in
  `%LOCALAPPDATA%\Spectrum\icons`. File names carry the color (`c212-78-58-v1.ico`), because Explorer caches icons by path.
- **The folder.** The color is set with Windows' own `SHGetSetFolderCustomSettings`, the call behind Explorer's
  Customize > Change Icon. It sets the attributes, writes `desktop.ini` and notifies the shell in the order Explorer expects,
  and the Desktop shows the result at once. Writing the file ourselves and notifying afterwards left the Desktop on a stale
  icon for up to a minute, so that path is only a fallback, used if Windows' call fails or writes something else than asked.
- **The menu.** Per-user registry keys that run `Spectrum.exe --set "<folder>" blue` without a window. No DLL in Explorer.

Command line, used by the menu and the uninstaller:

```
Spectrum.exe --set "C:\path" blue        a preset name, or h,s,l such as 212,78,58
Spectrum.exe --reset "C:\path"
Spectrum.exe --reset-all
Spectrum.exe --pick "C:\path"            open the app with this folder selected
```

</details>

<details>
<summary><b>Build, run and test</b></summary>

<br>

You need Rust with the **MSVC toolchain** (`rustup default stable-x86_64-pc-windows-msvc`), the Visual Studio **C++ Build
Tools** ("Desktop development with C++"), and Node.js 20 or newer. WebView2 is already part of Windows 11.

```bash
git clone https://github.com/B077AS/spectrum
cd spectrum
npm install

npm run dev                                          # run the app
cargo test --manifest-path src-tauri/Cargo.toml      # colors, desktop.ini editing, icon packing
npm run build                                        # installer in src-tauri/target/release/bundle/nsis
npm run icons                                        # regenerate the app icon set
```

Run `npm run dev` from PowerShell or a Developer Command Prompt: Git Bash's own `link` command hides the MSVC linker.
The right-click menu is not registered by development builds, so a debug exe never ends up in your Explorer menu.

</details>

<details>
<summary><b>Releases and updates</b></summary>

<br>

The installer is Tauri's NSIS bundle, per user, so Settings > Installed apps shows the name, version and publisher from
`src-tauri/tauri.conf.json`. Updates use `tauri-plugin-updater`: signed releases and a `latest.json` on the GitHub release.

One-time setup:

1. `npx tauri signer generate -w spectrum.key` (never commit the key)
2. put the public key in `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`
3. add the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
4. publish a GitHub release tagged `v0.1.0`: `.github/workflows/release.yml` sets the version from the tag, builds, signs and
   uploads the installer, `latest.json` and `Spectrum-Setup.exe`

</details>

<details>
<summary><b>Project layout</b></summary>

<br>

| Part | Responsibility |
|---|---|
| `ui/` | The window: HTML, CSS and JavaScript, no build step |
| `src-tauri/src/color.rs` | HSL recoloring of the folder icon |
| `src-tauri/src/icons.rs` | The base icon, `.ico` packing, cache and cleanup |
| `src-tauri/src/folder.rs` | Apply and reset a folder |
| `src-tauri/src/ini.rs` | Reading and editing `desktop.ini` without touching other keys |
| `src-tauri/src/store.rs` | The list of colored folders |
| `src-tauri/src/shellmenu.rs` | The right-click menu registry keys |
| `src-tauri/src/cli.rs` | `--set`, `--reset`, `--reset-all`, `--pick` |
| `src-tauri/src/ffi.rs` | The Win32 calls |
| `src-tauri/installer-hooks.nsh` | Uninstall: offer to reset folders, remove the menu |

</details>

## Contributing

Bug reports and pull requests are welcome. Fork the repository, create a branch and open a pull request.

## Acknowledgments

[Tauri](https://tauri.app) | [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)

## License

[MIT](LICENSE)
