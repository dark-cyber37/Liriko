# Pemecahan masalah

*[English](../troubleshooting.md)*

[← Panduan pengguna](README.md) · Jika kamu memakai Linux, lihat juga [Liriko di Linux](linux.md)

## Lirik tidak muncul

1. **Periksa kotak media Windows**: Tekan tombol volume di keyboard. Jika pemutar musikmu tidak muncul di kotak kontrol media Windows, Liriko tidak bisa membaca lagu yang sedang diputar.
2. **Periksa apakah lirik sedang disembunyikan**: Klik ikon tray, tekan **Ctrl+Alt+L**, atau centang **Lyrics shown** di bagian atas Settings (Pengaturan).
3. **Ada aplikasi layar penuh di layar yang sama**: Jika **Hide during fullscreen apps** aktif (Settings → **Window**), Liriko akan bersembunyi selama ada game atau video layar penuh yang terbuka di depan pada monitor tersebut.
4. **Lagu tidak ditemukan**: Arahkan kursor ke ikon tray (atau buka Settings → **Lyrics → Current source**) untuk melihat apakah Liriko menemukan sesuatu.
   - Coba **Search yourself** di Settings → **Lyrics** (coba cari hanya dengan judul lagu, atau judul dalam bahasa aslinya).
   - Aktifkan **Musixmatch** di Settings → **Lyrics → Online sources** untuk katalog yang lebih luas.

## Lirik atau timing salah

- **Lirik yang dipilih salah**: Tekan **Ctrl+Alt+N**, klik **Next lyrics** di toolbar, atau gunakan **Search yourself** di Settings → **Lyrics** lalu klik **Use** pada versi yang benar.
- **Terlalu cepat atau terlalu lambat**: Tahan **Ctrl** dan arahkan kursor ke lirik, lalu gunakan **Earlier** / **Later** atau **Tap sync** (atau tekan **Ctrl+Alt+T** tepat saat sebuah baris dimulai). Perubahan disimpan untuk setiap lagu.

## Romaji / terjemahan salah atau tidak muncul

- **Kanji Jepang menampilkan romaji yang salah atau tidak ada romaji**: Buka Settings → **Lyrics → Japanese dictionary**. Jika ada tombol **Download**, unduh kamusnya (~10 MB) agar cara baca kanji bisa berfungsi secara offline.
- **Aksara lain (Thai, Arab, Devanagari, dan lain-lain) atau terjemahan tidak muncul**: Aktifkan **Google Translate** di Settings → **Lyrics → Online sources**, lalu pastikan **English translation** aktif.
- **Sumber tidak resmi berhenti berfungsi**: **Musixmatch** dan **Google Translate** sama-sama API tidak resmi, jadi sesekali bisa terkena pembatasan permintaan (rate limit) atau berhenti berfungsi. Kamu bisa mematikannya kapan saja di Settings → **Lyrics → Online sources** dan memakai LRCLib + romanisasi offline.

## Liriko tidak muncul di tangkapan layar atau rekaman

Matikan **Smart contrast** di Settings → **Window → When to step aside**. Selama Smart contrast aktif, Liriko menyembunyikan overlay-nya dari tangkapan layar.

## Peringatan Windows SmartScreen

Saat menjalankan penginstal, Windows mungkin menampilkan *"Windows protected your PC"*. Liriko masih baru dan belum memiliki tanda tangan kode (code signing), jadi Windows belum mengenalinya. Klik **More info → Run anyway** untuk melanjutkan.

## Mengatur ulang pengaturan

- Di samping pengaturan yang sudah kamu ubah, klik **↺** untuk mengembalikannya ke nilai bawaan.
- Untuk mengatur ulang pintasan, buka Settings → **Shortcuts → Reset all shortcuts**.
- Semua pengaturan, gaya tampilan tersimpan, dan lirik yang disimpan (cache) ada di `%APPDATA%\app.liriko\` (Linux: `~/.local/share/app.liriko/`).

## Mengirim laporan bug

1. Buka Settings → **Window → Help** lalu klik **Copy report** (ini menyalin log error lokal terbaru ke clipboard-mu; tidak ada yang dikirim secara otomatis).
2. Buka [laporan bug di GitHub](https://github.com/dark-cyber37/Liriko/issues/new?template=bug_report.yml), jelaskan apa yang terjadi, lalu tempelkan laporannya.

---

[← Jendela & lainnya](window-and-more.md) · [Kembali ke panduan](README.md)
