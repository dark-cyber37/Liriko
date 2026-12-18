<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/liriko-logo-dark.svg">
    <img alt="Liriko" src="assets/brand/liriko-logo-light.svg" width="360">
  </picture>
</p>

<p align="center"><b>Lirik sinkron yang melayang di atas desktop kamu.</b><br>
Ikut bernyanyi, ikut membaca, dan pahami lagu dalam bahasa apa pun.</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Unduh" src="https://img.shields.io/github/v/release/dark-cyber37/Liriko?label=download&color=2ec4a6"></a>
  <img alt="Windows 10 dan 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-3a7bd5">
  <img alt="Linux: AppImage dan deb" src="https://img.shields.io/badge/Linux-AppImage%20%7C%20deb-e0a030">
  <a href="LICENSE"><img alt="Lisensi MIT" src="https://img.shields.io/github/license/dark-cyber37/Liriko?color=8a8f98"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Bahasa Indonesia</b></p>

> [!TIP]
> **Liriko 0.3.2 kini bisa dipakai di Linux**, dalam bentuk AppImage dan `.deb`. [Cara pasang di Linux →](guide/linux.md) (dalam bahasa Inggris)
> [Unduh](https://github.com/dark-cyber37/Liriko/releases/latest) · [Laporkan bug](https://github.com/dark-cyber37/Liriko/issues/new?template=bug_report.yml) (Settings → Window → **Copy report** sangat membantu)

<p align="center"><img alt="Lirik Jepang yang terisi kata per kata, dengan romaji dan terjemahan bahasa Inggris di bawahnya" src="assets/screenshots/hero.png"></p>

## Fitur

- **Selalu di atas, tapi tidak pernah menghalangi.** Klik langsung tembus ke jendela di belakangnya, dan lirik memudar saat mouse berada di atasnya.
- **Efek karaoke.** Setiap kata menyala tepat saat dinyanyikan.
- **Tiga tata letak.** Baris saat ini dan baris berikutnya, panggung karaoke yang bergulir, atau pemutar mini lengkap dengan sampul album.
- **Baca lirik bahasa apa pun.** Romanisasi dan terjemahan bahasa Inggris muncul di bawah setiap baris, atau jadikan huruf Latin sebagai baris utama. Kanji Jepang bisa dibaca secara offline.
- **Beres dengan satu tombol.** Geser timing lirik, ketuk mengikuti lagu untuk menyinkronkan, coba pilihan lirik lain, atau cari liriknya sendiri.
- **Tampil sesuai selera.** Atur font, warna, latar dan bingkai di belakang lirik, serta gaya tampilan yang bisa kamu simpan dan bagikan.
- **Akur dengan aplikasi lain.** Status "Listening to" di Discord, mode hemat baterai, dan pemberitahuan pembaruan.

| Karaoke stage | Mini player | Latin letters first |
|---|---|---|
| <img alt="Tampilan Karaoke stage" src="assets/screenshots/stage.png"> | <img alt="Tampilan Mini player" src="assets/screenshots/mini.png"> | <img alt="Romaji sebagai baris utama" src="assets/screenshots/latin.png"> |

## Cara memulai

1. Unduh `Liriko_x.y.z_x64-setup.exe` dari **[rilis terbaru](../../releases/latest)**, lalu jalankan.
   Kalau Windows SmartScreen muncul, pilih *More info → Run anyway*.
   Di **Linux**, ambil file `.deb` atau `.AppImage`, lalu ikuti panduan [Liriko di Linux](guide/linux.md).
2. Putar lagu di Spotify, Apple Music, YouTube Music, atau aplikasi apa pun yang muncul di kontrol media sistem kamu.
3. Liriknya langsung muncul. **Klik ikon Liriko di system tray** untuk menyembunyikan atau menampilkan lirik, dan **klik dua kali** untuk membuka Settings (Pengaturan).

**Pelajari lebih lanjut di [panduan pengguna](guide/README.md)**: cara menempatkan lirik, tema, romaji, memperbaiki timing, dan mengatasi masalah.

## Kontrol

- **Ikon tray:** klik untuk menyembunyikan atau menampilkan lirik, klik dua kali untuk membuka Settings, klik kanan untuk membuka menu.
- **Tahan Ctrl sambil mengarahkan kursor ke lirik:** muncul toolbar untuk timing, ukuran teks, pilihan lirik berikutnya, dan tata letak.
- **Pintasan keyboard** berfungsi di mana saja, bahkan saat main game: **Ctrl+Alt+L** menyembunyikan lirik, **Ctrl+Alt+N** mencoba pilihan lirik berikutnya. [Semua pintasan →](guide/using-liriko.md#shortcuts) Di Wayland, [atur pintasannya lewat pengaturan sistem kamu](guide/linux.md#shortcuts-on-wayland).

## Privasi

Liriko mengirim judul lagu dan nama artis ke [LRCLib](https://lrclib.net) dan Musixmatch untuk mencari lirik, serta mengirim baris lirik ke Google Translate untuk romanisasi dan terjemahan. Pengecekan pembaruan menanyakan versi terbaru ke GitHub; status Discord (nonaktif secara bawaan) dikirim ke aplikasi Discord di PC kamu. Selain itu, tidak ada data yang keluar dari komputer kamu. Pengaturan dan cache lirik tersimpan di `%APPDATA%\app.liriko\` (Linux: `~/.local/share/app.liriko/`).

Hak cipta lirik milik pemiliknya masing-masing.

## Kanal rilis

| Kanal | Lokasi | Untuk |
|---|---|---|
| **Stable** | [Rilis terbaru](../../releases/latest) | semua orang |
| **Beta** | pre-release bernama `vX.Y.Z-beta.N` | mencoba fitur baru lebih awal |
| **Dev** | pre-release [`dev-latest`](../../releases/tag/dev-latest) | pengujian; bisa saja tidak stabil |

## Bantu sebarkan

Kenal seseorang yang suka ikut bernyanyi lagu yang tulisannya tidak bisa dia baca? Kirimkan ini kepadanya:

```text
Liriko: lirik sinkron yang melayang di desktop untuk Windows dan Linux, dengan efek karaoke, romaji, dan terjemahan.
https://github.com/dark-cyber37/Liriko
```

## Kontribusi

Pengembangan dilakukan di branch [`dev`](../../tree/dev), lengkap dengan catatan setup dan [roadmap](../../blob/dev/docs/ROADMAP.md).

## Lisensi

[MIT](LICENSE)
