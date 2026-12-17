# Liriko on Linux

[← User guide](README.md)

Liriko runs on 64-bit (x86_64) desktops with glibc 2.35 or newer: Ubuntu 22.04+, Debian 12+, Linux Mint 21+, Fedora, Arch and others from 2022 on.

## Install

**Ubuntu, Debian, Mint and relatives:** download the `.deb` and run

```sh
sudo apt install ./Liriko_*_amd64.deb
```

Then start **Liriko** from your app menu.

**Any other distribution:** download the `.AppImage`, then

```sh
chmod +x Liriko_*_amd64.AppImage
./Liriko_*_amd64.AppImage
```

If it complains about FUSE, install your distribution's `fuse2` / `libfuse2` package, or start it with `APPIMAGE_EXTRACT_AND_RUN=1` in front.

## Music players

Liriko sees every player that supports **MPRIS**, the standard Linux media interface: Spotify, Firefox, Chrome and other browsers, VLC, Rhythmbox, Strawberry, Elisa, and mpv with the `mpv-mpris` plugin. If your desktop's media controls show the song, Liriko can too.

A Spotify or browser installed as a Flatpak or Snap works the same way.

## The tray icon

KDE, Cinnamon, Xfce, MATE, and Ubuntu's GNOME show it right away. **Plain GNOME (Fedora, Debian, Arch) has no tray**: install the *AppIndicator and KStatusNotifierItem Support* extension, or simply **start Liriko again to open Settings**.

## Shortcuts on Wayland

On X11, all shortcuts work everywhere. Wayland (the default on current GNOME and KDE) doesn't let apps listen for keys, so set them up once in your system:

1. Open your system's keyboard settings and add a **custom shortcut**.
2. Give it one of these commands:

| Command | What it does |
|---|---|
| `liriko --toggle` | Show or hide the lyrics |
| `liriko --next` | Next lyrics match |
| `liriko --tap` | Tap sync |
| `liriko --unlock` | Unlock or lock the window |
| `liriko --earlier` / `--later` | Move the timing |
| `liriko --reset-offset` | Reset the timing |
| `liriko --stage` / `--mini` / `--align` | Karaoke stage / mini player / alignment |
| `liriko --settings` / `--quit` | Open Settings / quit |

With the AppImage, use its full path instead of `liriko`. Settings → **Shortcuts** shows the exact commands for your computer.

**Tap sync** is **Ctrl+Alt+Y** on Linux, because Ctrl+Alt+T usually opens a terminal.

## What is different from Windows

- **Wayland:** Liriko runs through XWayland, because Wayland itself doesn't let an app place its window or keep it on top. Fading under the mouse and the **Ctrl** toolbar work over Liriko and X11 apps, but not while the mouse is over a native Wayland app. *Hide during fullscreen apps* also only notices X11 apps.
- **Tiling window managers** (Sway, Hyprland, i3): add a rule that makes the window named `Liriko` floating.
- **No compositor** (some light X11 setups): the background is black instead of transparent. Turn on compositing in your desktop, or run `picom`.
- **Smart contrast** is Windows-only for now.

## Problems

- **Empty or black window:** start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1 liriko`. Liriko already does this with NVIDIA's own driver.
- **The AppImage says `libGLESv2.so.2` is missing** (minimal Fedora or Arch installs): install `libglvnd-gles` (Fedora) or `libglvnd` (Arch).
- **Japanese, Korean or Chinese shows as boxes:** install the Noto CJK fonts (`fonts-noto-cjk`, `google-noto-sans-cjk-fonts` or `noto-fonts-cjk`).
- **No lyrics at all:** check that your desktop's media controls show the song, and that the lyrics aren't hidden (`liriko --toggle`). Reports from Settings → Window → **Copy report** say which desktop you use, which helps a lot.

## Update and uninstall

Settings → Window → **Install update** works for both packages (the `.deb` asks for your password).

To remove it: `sudo apt remove liriko`, or delete the AppImage. Settings and saved lyrics stay in `~/.local/share/app.liriko/`.

---

[Getting started](getting-started.md) · [Back to the guide](README.md)
