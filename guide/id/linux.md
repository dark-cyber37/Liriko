# Liriko di Linux

*[English](../linux.md)*

[← Panduan pengguna](README.md)

Liriko berjalan di desktop 64-bit (x86_64) dengan glibc 2.35 atau yang lebih baru: Ubuntu 22.04+, Debian 12+, Linux Mint 21+, Fedora, Arch, dan distro lain keluaran 2022 ke atas.

## Memasang

**Ubuntu, Debian, Mint, dan turunannya:** unduh berkas `.deb`, lalu jalankan

```sh
sudo apt install ./Liriko_*_amd64.deb
```

Setelah itu, buka **Liriko** dari menu aplikasimu.

**Distro lainnya:** unduh berkas `.AppImage`, lalu

```sh
chmod +x Liriko_*_amd64.AppImage
./Liriko_*_amd64.AppImage
```

Jika muncul keluhan soal FUSE, pasang paket `fuse2` / `libfuse2` dari distromu, atau jalankan dengan menambahkan `APPIMAGE_EXTRACT_AND_RUN=1` di depannya.

## Pemutar musik

Liriko bisa membaca semua pemutar yang mendukung **MPRIS**, antarmuka media standar di Linux: Spotify, Firefox, Chrome dan browser lainnya, VLC, Rhythmbox, Strawberry, Elisa, serta mpv dengan plugin `mpv-mpris`. Jika kontrol media di desktopmu menampilkan lagu yang sedang diputar, Liriko juga bisa membacanya.

Spotify atau browser yang dipasang sebagai Flatpak atau Snap juga berfungsi dengan cara yang sama.

## Ikon tray

KDE, Cinnamon, Xfce, MATE, dan GNOME versi Ubuntu langsung menampilkan ikon Liriko di system tray. **GNOME standar (Fedora, Debian, Arch) tidak punya tray**: pasang ekstensi *AppIndicator and KStatusNotifierItem Support*, atau cukup **jalankan Liriko sekali lagi untuk membuka Settings (Pengaturan)**.

<a id="shortcuts-on-wayland"></a>
## Pintasan di Wayland

Di X11, semua pintasan keyboard berfungsi di mana saja. Wayland (bawaan GNOME dan KDE versi terbaru) tidak mengizinkan aplikasi memantau tombol yang ditekan, jadi atur pintasannya sekali saja lewat pengaturan sistemmu:

1. Buka pengaturan keyboard sistemmu, lalu tambahkan **pintasan khusus**.
2. Isi dengan salah satu perintah berikut:

| Perintah | Fungsinya |
|---|---|
| `liriko --toggle` | Menampilkan atau menyembunyikan lirik |
| `liriko --next` | Pilihan lirik berikutnya |
| `liriko --tap` | Tap sync |
| `liriko --unlock` | Membuka kunci atau mengunci jendela |
| `liriko --earlier` / `--later` | Menggeser timing |
| `liriko --reset-offset` | Mengatur ulang timing |
| `liriko --stage` / `--mini` / `--align` | Karaoke stage / Mini player / perataan |
| `liriko --settings` / `--quit` | Membuka Settings / keluar |

Jika kamu memakai AppImage, ganti `liriko` dengan path lengkap berkas AppImage-nya. Settings → **Shortcuts** menampilkan perintah yang tepat untuk komputermu.

**Tap sync** memakai **Ctrl+Alt+Y** di Linux, karena Ctrl+Alt+T biasanya membuka terminal.

## Perbedaan dengan Windows

- **Wayland:** Liriko berjalan lewat XWayland, karena Wayland sendiri tidak mengizinkan aplikasi mengatur posisi jendelanya atau membuatnya selalu di atas. Efek memudar saat kursor lewat dan toolbar **Ctrl** berfungsi di atas Liriko dan aplikasi X11, tetapi tidak saat kursor berada di atas aplikasi Wayland asli. *Hide during fullscreen apps* juga hanya mendeteksi aplikasi X11.
- **Tiling window manager** (Sway, Hyprland, i3): tambahkan aturan agar jendela bernama `Liriko` dibuat mengambang (floating).
- **Tanpa compositor** (beberapa setup X11 yang ringan): latar belakangnya menjadi hitam, bukan transparan. Aktifkan compositing di desktopmu, atau jalankan `picom`.
- **Smart contrast** untuk saat ini hanya tersedia di Windows.

## Masalah

- **Jendela kosong atau hitam:** jalankan dengan `WEBKIT_DISABLE_DMABUF_RENDERER=1 liriko`. Liriko sudah melakukan ini secara otomatis jika kamu memakai driver proprietary milik NVIDIA sendiri.
- **AppImage menyebut `libGLESv2.so.2` tidak ditemukan** (instalasi minimal Fedora atau Arch): pasang `libglvnd-gles` (Fedora) atau `libglvnd` (Arch).
- **Huruf Jepang, Korea, atau Mandarin tampil sebagai kotak-kotak:** pasang font Noto CJK (`fonts-noto-cjk`, `google-noto-sans-cjk-fonts`, atau `noto-fonts-cjk`).
- **Lirik tidak muncul sama sekali:** lihat [Pemecahan masalah](troubleshooting.md). Laporan dari Settings → Window → **Copy report** mencantumkan desktop yang kamu pakai, dan itu sangat membantu.

## Pembaruan dan menghapus aplikasi

Settings → Window → **Install update** berfungsi untuk kedua jenis paket (paket `.deb` akan meminta kata sandimu).

Untuk menghapusnya: `sudo apt remove liriko`, atau hapus berkas AppImage-nya. Pengaturan dan lirik yang tersimpan tetap ada di `~/.local/share/app.liriko/`.

---

[Memulai](getting-started.md) · [Kembali ke panduan](README.md)
