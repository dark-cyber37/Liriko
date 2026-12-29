# Lirik & bahasa

*[English](../lyrics-and-languages.md)*

[← Panduan pengguna](README.md)

Semua hal tentang mencari lirik, memperbaiki timing, romanisasi, dan terjemahan ada di Settings (Pengaturan) → **Lyrics**.

## Dari mana lirik berasal

Secara bawaan, Liriko mencari lirik sinkron di **LRCLib**. Setelah lirik sebuah lagu dimuat, lirik itu disimpan (cache) di PC-mu sehingga langsung muncul saat kamu memutar lagu itu lagi.

Kamu juga bisa mengaktifkan **Musixmatch** di bagian **Online sources**:

- Memberimu lebih banyak lagu dan **timing per kata** (untuk efek karaoke kata per kata).
- Mengirim judul lagu dan nama artis ke Musixmatch.
- Ditandai **Unofficial** karena bukan API resmi dan bisa berhenti berfungsi.

## Lirik salah atau tidak ada

Kamu bisa melihat asal lirik yang sedang tampil di **Current source** (atau dengan mengarahkan kursor ke ikon tray).

- **Coba pilihan lirik berikutnya**: Klik **Try next match** di Settings → **Lyrics**, klik **Next lyrics** di toolbar, pilih **Wrong lyrics? Next match** di menu tray, atau tekan **Ctrl+Alt+N**.
- **Cari sendiri**: Di Settings → **Lyrics → Find lyrics**, ketik **Artist** dan **Song title**, lalu klik **Search**. Klik **Use** pada versi yang kamu inginkan — pilihanmu disimpan untuk lagu itu.
  Jika tidak ada hasil, coba cari hanya dengan judul lagu, atau dengan judul dalam bahasa aslinya.

## Timing

Jika lirik muncul terlalu cepat atau terlalu lambat untuk lagu yang sedang diputar:

- **Geser 0,25 detik**: Gunakan **−** / **+** di Settings → **Lyrics → Timing**, **Earlier** / **Later** di toolbar, atau **Ctrl+Alt+←** / **→**.
- **Tap sync**: Klik **Tap sync** (di Settings atau di toolbar) atau tekan **Ctrl+Alt+T** tepat saat sebuah baris mulai terdengar. Liriko akan menyelaraskan lagu mulai dari momen itu.
- **Reset**: Klik **Reset** di Settings atau tekan **Ctrl+Alt+0** untuk kembali ke `0.00 s`.

Perubahan timing disimpan **per lagu**, jadi saat lagu itu diputar lagi, liriknya tetap sinkron.

## Romanisasi dan kamus bahasa Jepang

Di bagian **Language**:

- **Romanization**: Menampilkan huruf Latin untuk aksara non-Latin.
  Romanisasi offline berjalan tanpa mengirim apa pun ke internet untuk **bahasa Jepang** (kana, plus kanji dengan kamus), **bahasa Korea** (Hangul), **bahasa Mandarin** (pinyin), **Sirilik**, dan **Yunani**.
- **Latin letters first** *(juga tersedia sebagai sakelar cepat di bagian atas Settings)*: Menampilkan baris romanisasi sebagai teks utama yang besar, dengan aksara aslinya berukuran kecil di bawahnya.

### Kamus bahasa Jepang

Kanji bisa dibaca berbeda-beda tergantung konteksnya, jadi romaji bahasa Jepang secara offline menggunakan kamus lokal:

- Pada build yang sudah **menyertakannya (built in)**, kamus ini langsung berfungsi.
- Jika tidak, Settings → **Lyrics → Japanese dictionary** akan menampilkan tombol **Download** (unduh sekali saja, sekitar 10 MB). Setelah terpasang, kamu bisa menghapusnya kapan saja dengan **Remove**.

## Terjemahan

Untuk menerjemahkan lirik ke bahasa Inggris, aktifkan **Google Translate** di bagian **Online sources**:

- Mengirim baris-baris lirik ke Google untuk **terjemahan bahasa Inggris** dan romanisasi (termasuk aksara yang tidak ditangani secara offline, seperti Thai, Arab, atau Devanagari).
- Ditandai **Unofficial** karena bukan API resmi dan bisa berhenti berfungsi.

### Azure Translator (dengan kunci sendiri)

Google kadang menolak permintaan selama berjam-jam. **Azure Translator** adalah layanan resmi Microsoft dengan paket gratis 2 juta karakter per bulan, lebih dari cukup untuk kebanyakan orang.

1. Masuk ke [portal Azure](https://portal.azure.com) lalu buat resource **Translator** dengan pricing tier **Free F0**.
2. Buka resource itu, lalu **Keys and Endpoint**. Salin **KEY 1** dan **Location/Region**.
3. Di Liriko, aktifkan **Azure Translator** di bagian **Online sources**, tempel keduanya, lalu tekan **Save**. Liriko memeriksa kunci dengan satu terjemahan kecil.

- Liriko bertanya ke Azure lebih dulu. **Google Translate** hanya ditanya jika juga aktif dan Azure tidak bisa menjawab.
- Kunci hanya disimpan di PC-mu, dan dienkripsi di Windows. **Change** menggantinya (tempel lagi kuncinya kalau hanya ingin mengubah region), **Remove** menghapusnya.

Setelah **Google Translate** atau **Azure Translator** aktif, dua opsi tambahan muncul di bagian **Language**:

- **English translation**: Menyalakan atau mematikan baris terjemahan.
- **Don't translate**: Lewati terjemahan untuk bahasa yang sudah kamu pahami. Ketik kode bahasa (misalnya `en`, `id`, `ms`) lalu tekan **Enter** untuk menambahkannya; klik **×** pada chip untuk menghapusnya.

---

[← Tampilan & Tema](look-and-theme.md) · Berikutnya: [Jendela & lainnya](window-and-more.md) · [Kembali ke panduan](README.md)
