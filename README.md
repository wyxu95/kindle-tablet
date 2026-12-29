# Kindle Tablet

Use a Kindle Scribe 3 as a pressure-sensitive pen tablet for macOS and Windows. Draw on the Kindle with native WetInk feedback, hover to position the pointer, and use the back of the pen to erase.

[中文使用说明](kindle/README.md) · [Feature and test matrix](kindle/WACOM-PARITY.md) · [GPL-3.0-or-later](LICENSE)

## On the Kindle Scribe 3

![Kindle Scribe 3 · 100%](docs/screenshots/kindle-100.png)

Rendered offscreen on a Kindle Scribe 3 using sample pen strokes.

## macOS · Pen settings and test canvas

The desktop app follows your system language by default. Choose English or Simplified Chinese in the top-right menu to save a preference.

![macOS · Pen settings and test canvas](docs/screenshots/macos.png)

## Before you install

This is an experimental, device-specific project. Development hardware runs Scribe 3 firmware **5.20.1.0.2** with kernel **6.6.77-lab126**, existing administrator access, KMC and KOReader LuaJIT. The installer uses a configured SSH host and registers a separate library entry. The app manages a temporary stylus driver and USB gadget configuration. Save your work and back up your device before testing. An earlier USB configuration experiment caused a kernel panic and a reboot. The current implementation checks for the original single gadget and retains the serial connection while the cable is attached. See the [device notes](kindle/README.md) for lifecycle and recovery details.

## Build and use

Build the device component from the repository root with Rust and an ARM hard-float target. Substitute your configured SSH alias for `kindle`.

```sh
rustup target add armv7-unknown-linux-musleabihf
CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld cargo build --locked --release --manifest-path kindle/link/Cargo.toml --target armv7-unknown-linux-musleabihf
sh kindle/install.sh kindle
```

Build the desktop client on macOS or Windows with `cargo build --locked --release --bin kindle-tablet`. On macOS, `sh kindle/package.sh` uses a local code-signing identity named `Kindle Tablet Local Signing`. Keep that identity across updates and allow Accessibility access for system pen input.

1. Open **Kindle Tablet** from the Kindle library and start the desktop client.
2. Pair by USB with a trusted computer. Paired computers can also connect over the local network using encrypted TCP. Use **Switch PC** to choose the receiver.
3. Choose **Test pad** for local ink or **Control computer** for desktop input. While controlling the computer, the Kindle hides ink and keeps the toolbar visible. Returning to Test pad restores the session’s earlier strokes and view. Pinch around the point you want to zoom, drag with two fingers to pan, and tap the percentage to reset. External applications handle their own zoom shortcuts.

The desktop controls support per-application pressure curves, display mapping, screen regions and shortcuts. The device and test canvas store strokes in memory. Each stroke keeps its pressure samples when zoomed or redrawn.

## Credits

The desktop client builds on [Zen-Ink/ratablet-open-desktop](https://github.com/Zen-Ink/ratablet-open-desktop) v0.1.1 and shares its platform input backends. The original reMarkable client remains available as `ratablet`.

---

# ratablet

[简体中文][zh]

[zh]: README.zh-CN.md

Use a reMarkable device as a pen tablet on Linux, Windows, or macOS.

ratablet runs in the system tray by default. Select the tray icon to open the control panel. The panel shows the device model, connection state, rotation, pen mapping, and settings. Its language follows the system locale and can also be selected manually.

The settings page accepts a device IP address or SSH target. The initial target is `root@10.11.99.1`. Authentication starts with SSH keys. Saved passwords use Linux Secret Service, Windows Credential Manager, or macOS Keychain. An authentication failure pauses reconnection and opens the password dialog.

SSH only authenticates the device and starts the remote reader. Pen events return over a temporary TCP connection authenticated by a one-time session token. The tablet stays awake while connected. Reconnection continues after a disconnect until the process receives Ctrl+C. The event stream is not encrypted, so please use USB or a trusted network.

## Performance

In an RM2 USB test, transport intervals averaged 1.85 ms with no pauses of 10 ms or longer. End-to-end results still depend on the host and drawing application.

## Supported devices

- reMarkable 1 and 2
- reMarkable Paper Pro — Ferrari
- reMarkable Paper Pro Move — Chiappa
- reMarkable Paper Pro Pure — Tatsu

Input devices are discovered by name. Explicit calibration values support additional models. RM1 and RM2 use landscape coordinates. The Paper Pro family uses a 90-degree rotation. `--rotate` selects a fixed orientation and `--auto-rotate` follows the Paper Pro rotation sensor.

## Run

Short Version: Download → Connect Remarkable Tablet → Input Password → Done

Long Version:

Enable SSH on the reMarkable and install an OpenSSH client on the host.

SSH uses an isolated known-hosts configuration and automatically accepts the device host key. This favors easy reconnection after a device reset over protection from a machine-in-the-middle attack.

- Linux requires write access to `/dev/uinput`, commonly granted through a distribution uinput group or udev rule. The tray uses StatusNotifierItem. Desktops without tray support open the control panel directly. KDE Plasma Wayland uses its native applet popup behavior.

- Windows uses the Synthetic Pen API included with Windows 10 version 1809 and later. It supplies position, pressure, tilt, hover, and eraser data to Windows Ink applications.

- macOS uses CoreGraphics event injection. Grant ratablet access under System Settings → Privacy & Security → Accessibility. Pen input maps to the primary display.

Run `ratablet --help` for every option.

## Build

```sh
cargo build --release
```

Cross-compile for Windows with the Rust GNU target and MinGW-w64:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

Cross-compile for macOS with osxcross and its `target/bin` directory on `PATH`:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./package-macos.sh
```

The script uses the standard osxcross aliases `oa64-clang`, `o64-clang`, and `lipo`. Linker environment variables can override the first two. The output is `dist/ratablet.app`, a universal ARM64 and x86_64 application bundle.

## License

GPL-3.0-or-later. Commercial use is allowed. Distributors must provide the corresponding source under the same license. Private use does not trigger a source distribution requirement.
