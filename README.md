<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="96" alt="Keygloss">
</p>

<h1 align="center">Keygloss</h1>

<p align="center">Privacy-first modern Punto-Switcher alternative</p>

<p align="center">
  <b>English</b> ·
  <a href="docs/readme/README.ru.md">Русский</a>
</p>

<p align="center">
  <a href="https://github.com/xArchange1/keygloss/releases"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FxArchange1%2Fkeygloss%2Fbadges%2Fdownloads.json" alt="Downloads"></a>
</p>

<p align="center">
  <a href="https://keygloss.com"><img src="docs/media/banner-en.webp" alt="Keygloss banner: Wrong layout? Already fixed. The free layout switcher that fixes your text as you type."></a>
</p>

<p align="center"><a href="https://youtu.be/hCwC3H6UGZY"><img src="docs/media/video.webp" width="320" alt="Watch the Keygloss demo on YouTube"></a><br><a href="https://youtu.be/hCwC3H6UGZY">▶ Watch the demo on YouTube</a></p>

---

Type `ghbdtn`, get `привет`, and the layout switches to match. RU ↔ EN, as you type or with a hotkey.

## Features

- Light: about 25 MB of memory in the background on Windows.
- Typo fixes, snippets and per-app exceptions.
- History of recent automatic fixes, stored only on this computer.
- Updates from GitHub, stable or beta.
- Supported languages: English and Russian.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/media/layout-switching.webp" alt="Layout switching settings in the light theme"></td>
    <td width="50%"><img src="docs/media/snippets.webp" alt="Snippets page in the dark theme"></td>
  </tr>
  <tr>
    <td align="center"><sub>Layout switching: auto-correction, triggers and text fixes</sub></td>
    <td align="center"><sub>Snippets: shortcuts that expand into text</sub></td>
  </tr>
</table>

## Install

| Platform | Command |
| --- | --- |
| Windows | `winget install xArchange1.keygloss` |
| macOS | `brew install --cask xArchange1/tap/keygloss`<br><br>[Sponsor](https://github.com/xArchange1/keygloss#sponsor) to get me an Apple Developer ID.  |
| Linux | <code>curl -fsSL https://raw.githubusercontent.com/xArchange1/keygloss/main/packaging/linux/install.sh | sh</code> |

The Linux version is in beta. macOS is not supported for now: releases still include a build, but it is barely tested. The winget command doesn't work yet: download the installer from [Releases](https://github.com/xArchange1/keygloss/releases/latest), or the portable `.zip`, which runs without installing and reports new versions instead of installing them.

On macOS, allow Keygloss in System Settings > Privacy & Security > Accessibility on first launch. The app is self-signed: if you downloaded the `.dmg` instead of using Homebrew, macOS blocks its first launch until you click Open Anyway in System Settings > Privacy & Security.

### Verify a download

Each file on the [Releases](https://github.com/xArchange1/keygloss/releases) page lists its SHA-256 digest. Compare it with your download's:

- Windows (PowerShell): `Get-FileHash <file>`
- macOS: `shasum -a 256 <file>`
- Linux: `sha256sum <file>`

A mismatch means the file is damaged or altered: download it again and don't open it.

### Linux

The script installs the `.deb` (Debian, Ubuntu) or `.rpm` (Fedora, openSUSE) from the latest release, for x86_64. Run it again to update: Keygloss reports new versions but does not install them itself. You can also install a package from [Releases](https://github.com/xArchange1/keygloss/releases) by hand.

- Needs KDE Plasma 6 on Wayland: Keygloss reads and switches layouts through it. Other desktops and X11 sessions are not supported yet.
- Keygloss reads the keyboards directly (`/dev/input`) and types through a virtual keyboard (`uinput`). The package adds a udev rule that gives the user at the computer access to both. Any program you run can then read your keyboard input too.
- Selected text is read with Ctrl+C, and password fields are not detected. Text that no installed layout can type is pasted with Ctrl+V, which terminals ignore.

## Development

Requires Rust (MSVC on Windows, Xcode Command Line Tools on macOS), Node and pnpm. On Linux, also the [Tauri prerequisites](https://tauri.app/start/prerequisites/#linux) and `libxkbcommon-dev`.

```
pnpm install
pnpm tauri dev
```

## Privacy

Keygloss processes your typing only on this computer and collects no usage data or telemetry. It connects to the internet only:

- to check GitHub for a newer release on startup, and to download it. Turn this off in Settings → General ("Check for updates on startup").
- when you click a link, which opens your web browser.

The [privacy policy](https://keygloss.com/privacy/) lists what it reads, what it keeps and how to delete it.

## Sponsor

If Keygloss saves you some retyping, you can support its development:

- [Boosty](https://boosty.to/xarchange1/donate)
- [Перевод через Т-Банк (подойдёт карта любого банка)](https://t.tb.ru/pm_short/2Jf29Z7cIgW)

## Credits

Inspired by [Keyboop](https://keyboop.com) ([GitHub](https://github.com/iffuno/keyboop)). Its author doesn't plan Windows or Linux versions, so Keygloss fills the gap.

## License

MIT, see [LICENSE](LICENSE).
