<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/liriko-logo-dark.svg">
    <img alt="Liriko" src="assets/brand/liriko-logo-light.svg" width="360">
  </picture>
</p>

<p align="center">
  <b>Lirik sinkron yang melayang di atas desktop kamu — tembus klik, bisa diatur sesukamu, dan praktis.</b><br>
  Bekerja otomatis dengan Spotify, Apple Music, YouTube Music, dan browser apa pun.
</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Unduh" src="https://img.shields.io/github/v/release/dark-cyber37/Liriko?label=download&color=2ec4a6"></a>
  <img alt="Windows 10 dan 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-3a7bd5">
  <img alt="Linux: AppImage dan deb" src="https://img.shields.io/badge/Linux-AppImage%20%7C%20deb-e0a030">
  <a href="LICENSE"><img alt="Lisensi MIT" src="https://img.shields.io/github/license/dark-cyber37/Liriko?color=8a8f98"></a>
</p>
<p align="center"><a href="README.md">English</a> · <b>Bahasa Indonesia</b></p>

<p align="center">
  <a href="../../releases/latest"><b>Unduh</b></a> ·
  <a href="guide/id/README.md"><b>Panduan Pengguna</b></a> ·
  <a href="../../blob/dev/docs/ROADMAP.md"><b>Roadmap</b></a> ·
  <a href="https://github.com/dark-cyber37/Liriko/issues/new?template=bug_report.yml"><b>Laporkan Bug</b></a>
</p>

> [!TIP]
> **0.3.2 sudah rilis** (sekarang juga tersedia untuk Linux) dan **0.4.0-beta.7** sudah bisa dicoba (pembaruan langsung dari aplikasi, sumber online yang nonaktif sampai kamu aktifkan, Azure Translator dengan key milikmu sendiri, mencoba lagi otomatis setelah koneksi terputus, pencocokan lirik untuk lagu remix & kolaborasi yang lebih pintar, serta tampilan & ikon baru).
> [Unduh versi terbaru](https://github.com/dark-cyber37/Liriko/releases/latest) · [Coba beta 0.4](https://github.com/dark-cyber37/Liriko/releases)

<p align="center">
  <img alt="Tampilan Karaoke stage Liriko yang melayang di atas desktop Windows" src="assets/screenshots/demo.gif">
</p>

## Kenapa Liriko?

- **Tidak pernah menghalangi.** Selalu tampil di atas jendela lain dengan mode tembus klik penuh — klikmu langsung diteruskan ke game atau aplikasi di belakangnya, dan lirik memudar saat mouse berada di atasnya.
- **Ikut bernyanyi dalam bahasa apa pun.** Efek karaoke kata per kata, romanisasi offline (termasuk kamus kanji Jepang offline), mode **Latin letters first**, dan terjemahan bahasa Inggris opsional.
- **Atur sesuai gayamu.** Pilih tata letak **Classic**, **Karaoke stage**, atau **Mini player**. Ubah font, warna, latar belakang kaca/gradien/sampul album, dan bingkai neon — lalu pakai **Copy / Paste look** untuk berbagi gaya dengan teman.
- **Apa pun beres dengan satu tombol.** Geser timing lirik, ketuk mengikuti lagu untuk menyinkronkan (`Ctrl+Alt+T`, di Linux `Ctrl+Alt+Y`), ganti ke pilihan lirik berikutnya (`Ctrl+Alt+N`), atau cari sendiri di LRCLib.
- **Dibuat untuk dipakai setiap hari.** Status *"Listening to"* di Discord, mode hemat baterai otomatis, sembunyi otomatis saat ada aplikasi layar penuh, dan kontras pintar.

<table>
  <tr>
    <td align="center" width="50%">
      <img alt="Lirik Jepang yang terisi kata per kata, dengan romaji dan terjemahan bahasa Inggris di bawahnya" src="assets/screenshots/hero.png"><br>
      <b>Efek karaoke kata per kata + romaji + terjemahan</b><br>
      <sub>Ikuti lagu dalam bahasa apa pun</sub>
    </td>
    <td align="center" width="50%">
      <img alt="Tampilan Karaoke stage" src="assets/screenshots/stage.png"><br>
      <b>Karaoke stage</b><br>
      <sub>Gulir lirik dari awal sampai akhir lagu</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img alt="Tampilan Mini player" src="assets/screenshots/mini.png"><br>
      <b>Mini player</b><br>
      <sub>Kartu ringkas dengan sampul album</sub>
    </td>
    <td align="center" width="50%">
      <img alt="Romaji sebagai baris utama" src="assets/screenshots/latin.png"><br>
      <b>Latin letters first</b><br>
      <sub>Ikut bernyanyi tanpa harus bisa membaca kanji atau hangul</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img alt="Liriko Settings — tab Theme dengan pratinjau langsung" src="assets/screenshots/settings.png"><br>
  <b>Tema kustom &amp; pratinjau langsung</b> — pilih tema awal, atur latar belakang dan bingkai, lalu bagikan tampilan sebagai JSON.
</p>

## Mulai dalam 30 detik

1. **Unduh & jalankan** `Liriko_x.y.z_x64-setup.exe` dari **[rilis terbaru](../../releases/latest)**.
   *(Aplikasi ini masih baru & belum punya tanda tangan digital: kalau Windows SmartScreen muncul, klik **More info → Run anyway**.)*
   **Linux** (baru di 0.3.2): ambil file `.AppImage` atau `.deb`, lalu baca [Cara pasang di Linux](guide/id/linux.md).
2. **Putar lagu** di Spotify, Apple Music, YouTube Music, atau pemutar apa pun yang muncul di kontrol media sistem kamu.
3. **Nikmati.** Liriko berjalan di system tray — **klik** ikonnya untuk menampilkan/menyembunyikan lirik, **klik dua kali** untuk membuka Settings (Pengaturan).

Baca **[Panduan Pengguna](guide/id/README.md)** untuk info tentang tata letak, tema, romaji, timing, dan cara mengatasi masalah.

## Kontrol cepat

| Aksi | Cara |
|---|---|
| **Tampilkan / sembunyikan lirik** | Klik ikon tray atau tekan `Ctrl+Alt+L` |
| **Toolbar lirik** *(timing, ukuran, tata letak)* | Tahan `Ctrl` lalu arahkan kursor ke lirik |
| **Pilihan lirik berikutnya** | `Ctrl+Alt+N` atau lewat menu tray |
| **Sinkron dengan ketukan** | Tekan `Ctrl+Alt+T` tepat saat sebuah baris dimulai |
| **Pindahkan & ubah ukuran** | `Ctrl+Alt+U` (buka kunci, geser, lalu klik **Lock**) |
| **Buka Settings** | Klik dua kali ikon tray |

Lihat [semua pintasan →](guide/id/using-liriko.md#shortcuts)

<details>
<summary><b>Privasi &amp; data apa saja yang keluar dari PC kamu</b></summary>

- Liriko hanya mengirim judul lagu dan nama artis ke [LRCLib](https://lrclib.net) untuk mengambil lirik.
- **Musixmatch** dan **Google Translate** **nonaktif secara bawaan** dan diberi label jelas *Unofficial* di Settings → Lyrics → Online sources. Romanisasi tetap berjalan offline tanpa keduanya.
- **Azure Translator** juga nonaktif secara bawaan. Dengan kunci milikmu sendiri, baris-baris lirik dikirim ke Microsoft. Kunci hanya disimpan di PC-mu, dan dienkripsi di Windows.
- Pengecekan pembaruan menanyakan versi terbaru ke GitHub; status Discord (nonaktif secara bawaan) hanya berkomunikasi dengan aplikasi desktop Discord lokal di PC kamu.
- Pengaturan, tampilan yang kamu simpan, dan cache lirik tetap berada di PC kamu, di `%APPDATA%\app.liriko\` (Linux: `~/.local/share/app.liriko/`). Hak cipta lirik milik pemiliknya masing-masing.

</details>

<details>
<summary><b>Kanal rilis</b></summary>

| Kanal | Lokasi | Cocok untuk |
|---|---|---|
| **Stable** | [Rilis terbaru](../../releases/latest) | Pemakaian sehari-hari |
| **Beta** | Pre-release bernama `vX.Y.Z-beta.N` | Mencoba fitur baru lebih awal |
| **Dev** | [`dev-latest`](../../releases/tag/dev-latest) | Menguji build paling mutakhir |

</details>

## Sebarkan & ikut berkontribusi

Kalau Liriko membuat pengalaman mendengarkan musikmu jadi lebih seru, **beri ⭐ untuk repo ini** atau bagikan ke teman yang suka ikut bernyanyi lagu berbahasa asing:

```text
Liriko: lirik sinkron yang melayang di desktop untuk Windows dan Linux, dengan efek karaoke, romaji, dan terjemahan.
https://github.com/dark-cyber37/Liriko
```

Mau ikut menentukan fitur berikutnya? Cek **[roadmap](../../blob/dev/docs/ROADMAP.md)**, buka issue, atau berkontribusi di branch [`dev`](../../tree/dev).

---

[Lisensi MIT](LICENSE)
