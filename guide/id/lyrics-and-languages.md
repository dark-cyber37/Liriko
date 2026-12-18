# Lirik & bahasa

*[English](../lyrics-and-languages.md)*

[← Panduan pengguna](README.md)

Semua hal tentang mencari lirik, memperbaiki timing, romanisasi, dan terjemahan ada di Settings (Pengaturan) → **Lyrics**.

## Dari mana lirik berasal

Secara bawaan, Liriko mencari lirik sinkron di **LRCLib**. Setelah lirik sebuah lagu dimuat, lirik itu disimpan (cache) di PC-mu sehingga langsung muncul saat kamu memutar lagu itu lagi.

Liriko juga bertanya ke **Musixmatch** jika LRCLib tidak punya lirik sinkron, atau untuk timing per kata selama **Word-by-word fill** aktif:

- Memberimu lebih banyak lagu dan **timing per kata** (untuk efek karaoke kata per kata).
- Mengirim judul lagu dan nama artis ke Musixmatch.
- Bukan API resmi, jadi bisa berhenti berfungsi.

Di versi 0.3.2, Musixmatch dan Google Translate tidak bisa dimatikan. Mulai 0.4, keduanya nonaktif sampai kamu mengaktifkannya.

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

Liriko memakai **Google Translate** untuk terjemahan bahasa Inggris dan untuk romanisasi aksara yang tidak ditangani secara offline, seperti Thai, Arab, atau Devanagari:

- Mengirim baris-baris lirik ke Google.
- Bukan API resmi, jadi bisa berhenti berfungsi.

Dua opsi di bagian **Language** mengatur terjemahan:

- **English translation**: Menyalakan atau mematikan baris terjemahan.
- **Don't translate**: Lewati terjemahan untuk bahasa yang sudah kamu pahami. Ketik kode bahasa (misalnya `en`, `id`, `ms`) lalu tekan **Enter** untuk menambahkannya; klik **×** pada chip untuk menghapusnya.

---

[← Tampilan & Tema](look-and-theme.md) · Berikutnya: [Jendela & lainnya](window-and-more.md) · [Kembali ke panduan](README.md)
