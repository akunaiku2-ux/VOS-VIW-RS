---
name: repo-readme
description: "Maintain the Biblionexa flagship README and its animated SVG assets. Use whenever a change touches anything README-visible: features, crates/modules, import formats, platforms, public commands, release tags, test counts, contracts, design tokens, or the README/SVG/skill/AGENTS/guard files themselves. Decides MUST UPDATE vs SKIP, re-verifies every fact from the repo, preserves the locked voice fingerprint (dialek Melayu Medan (ko, gada, reti, dah, cak lah, belom, ni/tu), bukan bahasa Indonesia ditaburi slang Jakarta, dan dibuka dengan sapaan bukan perkenalan produk: contractions mandatory, kau- proclitics and -mu suffixes preferred, formal connectives and chained written passives banned in voice zones, fragments and rhetorical questions required, register scored by tools/gaya.py, zero literary atmosphere, awak forbidden, aku/saya/kami forbidden, hard ban on maki and SARA, folio-constellation motif kept), enforces zero prose colons, and ends with the guard checks."
license: Apache-2.0
metadata:
  version: "3.5"
---

# repo-readme — perawatan README flagship Biblionexa

README adalah permukaan publik repo. Skill ini menjaganya tetap benar dan
tetap hidup. Setiap fakta harus bisa ditelusur ke kode, CI, atau dokumen pada
commit yang sama, dan suara penulisnya tidak boleh kembali menjadi formal
robotik, kembali ke narrator orang pertama, atau kembali ke nada sastra yang
melankolis.

Perubahan besar di v3.0 (2027-01-01, perintah pemilik produk)

1. **`aku` dilarang mutlak.** Suara lama memakai `aku` sebagai narrator
   flagship. Voice fingerprint pindah ke lirik tanpa subjek, orang ketiga `ia`
   / `-nya`, dan `kamu` yang hangat. Aturan lama "jaga pola aku/kamu" tidak
   berlaku lagi dan jangan dipulihkan.
2. **Titik dua prosa dilarang mutlak.** Bukan hanya "Fitur utama:", semua
   titik dua di kalimat manusia, heading, caption, alt text, `<text>` SVG, dan
   jawaban FAQ ikut dibersihkan.
3. Rubrik naik dari 5 dimensi/50 menjadi 6 dimensi/60.
4. Grid gerak SVG dinaikkan ke grammar bersetara (stroke-draw, parallax tiga
   lapis, arrival ring, satu jam cerita).

Perubahan besar di v3.5 (2027-01-02, perintah pemilik produk)

1. **Bahasa yang dipakai itu dialek Melayu Medan, bukan bahasa Indonesia
   digado-gadoi slang Jakarta.** Keluhan pemilik: "ga ada medan-medan nya kau
   buat". Lihat §1.5 blok "Dialek, bukan gaul Jakarta".
2. **README dibuka dengan sapaan, bukan perkenalan produk.** Pemilik: "gausa
   kau kenalin aplikasi ini, cukup ko mulai misal di atas 'Woi bujang, cak lah
   ko tengok ini...'". Kalimat pembuka tipe "Buat yang ngurusin ..., ini
   alatnya" dicabut.
3. **Nada promosi dilarang.** Teks yang terdengar seperti landing page
   (superlatif, "solusi", daftar keunggulan) dihitung sebagai kegagalan suara.
4. **gaya.py ikut diubah.** Penanda cakapan diganti penanda dialek, tiap blok
   prosa tanpa penanda dialek jadi temuan, daftar tulis diperluas (`juga`,
   `belum`, `masih`, `sudah`, `justru`, `seluruh`, `karena`, `akan`).

Perubahan besar di v3.4 (2027-01-02, perintah pemilik produk)

1. **Register cakapan jadi hukum.** Keluhan pemilik: teks masih terasa formal
   karena kalimatnya disusun pakai tata bahasa tulis, cuma ditaburi kata Medan.
   Yang diminta kalimat chat orang Medan, ditulis apa adanya. Lihat §1.5 blok
   "Register cakapan".
2. **Kontraksi wajib bila padanan cakapannya ada.** `tidak` jadi `tak`/`gak`,
   `saja` jadi `aja`, `sudah` jadi `udah`/`dah`, `kalau` jadi `kalok`, `lihat`
   jadi `tengok`, `hanya` jadi `cuma`, `sangat` jadi `kali`, `agar` jadi `biar`,
   `untuk` jadi `buat`, `melalui` jadi `lewat`, `menyebabkan` jadi `bikin`.
3. **Prokitik dianjurkan.** `tinggal kau salin`, `kueri yang kau jalankan`, `itu
   urusanmu`, `di komputermu sendiri`. `awak` tetap dilarang, `kau` berdiri
   sendiri cukup satu dua kali.
4. **Pasif tulis berantai dicabut dari zona suara.** `dibangkitkan dari` jadi
   `keluar dari`, `dibekukan pada tag` jadi `dikunci di tag`, `dilaporkan secara
   terstruktur` jadi `dilaporkan, pesannya terstruktur`.
5. **Ukur, jangan rasakan.** `tools/gaya.py` menghitung skor register dan
   mencari paragraf serta bullet yang seragam. Zona suara wajib skor >= 0.60
   dan temuan 0 (langkah 11 di §6).

Perubahan besar di v3.3 (2027-01-01, perintah pemilik produk)

1. **Yang dibongkar sekarang struktur kalimatnya, bukan cuma daftar katanya.**
   kosakata Medan di atas tata bahasa tulis yang rapi tetap terasa formal dan
   kaku. Pola kalimat tulis (subjek-predikat-lengkap, konjungsi birokrasi,
   paragraf seragam) dilarang, lihat §1.5 soal struktur.
2. **Wajib ada fragmen dan inversi.** Minimal satu kalimat pendek (<= 4 kata)
   atau kalimat yang dibalik predikatnya per seksi suara, seperti orang ngomong:
   "jauh kali", "palak kali kalok...", "Datanya? Di mesin sendiri."
3. **Konjungsi tulis dicabut.** `jika` jadi `kalok`, `agar` jadi `biar`,
   `untuk` jadi `buat`, `hanya` jadi `cuma`, `menyebabkan` jadi `bikin`,
   `melalui` jadi `lewat`, `sangat` jadi `kali`, `belum` bisa `belom`,
   `bukan hanya ... tetapi juga` dibuang.
4. **Daftar butir tidak boleh berseragam.** Minimal satu butir panjang, satu
   pendek, satu yang cuma fragmen. Kalau tiga butir berurutan kerangkanya sama,
   rombak.
5. Partikel medan yang tadinya jarang muncul (`lah`, `pun`, `kalok`, `kan`)
   dipakai lagi secukupnya, dan `bang`/`kelen` boleh jadi sapaan.

Perubahan besar di v3.2 (2027-01-01, perintah pemilik produk)

1. **Suara sastra dicabut total.** Yang boleh tinggal kalimat orang Medan yang
   bicara langsung soal mesinnya. Kalimat pengatur suasana (_scene-setting_),
   majas perbandingan, personifikasi alat, paralelisme retoris, dan penutup
   berbentuk aforisme dilarang, termasuk yang sudah terlanjur masuk di v3.1
   (`dicatat namanya`, `saling nyapa`, `aman sampai pagi`, `satu ingatan dua
   muka`, `dua kepala`, `jatuh ke lantai`, `bukan di palak doang`).
2. **`awak` dicabut.** Di Medan `awak` bisa berarti saya dan bisa berarti kamu,
   jadi kalimatnya sering tidak nyambung. Penulis menyebut dirinya `kita` atau
   tanpa subjek sama sekali.
3. **`kau` dibatasi.** Maksimal satu tiap tiga sampai empat kalimat, hanya di
   tempat penutur sunguhan menyapa lawan bicara. Bentuk `-nya`, `-mu`, dan
   kalimat tanpa ganti orang lebih sering dipakai, seperti orang ngomong beneran.
4. **Partikel diputar, tidak diulang.** `lah`, `kali`, `bah`, `ni`/`tu`, `pulak`,
   `makannya`, `ja`, `doang` dipakai selang-seling, satu penanda per kalimat,
   dan jangan penanda yang sama dua kali dalam satu paragraf.
5. **Emosi wajib ada.** Pening, palak, gerah, gondok, kaco, heran, sukak,
   ngeri kali dipakai untuk menyatakan reaksi nyata terhadap pekerjaan, bukan
   sebagai hiasan. Teks yang seluruhnya netral terasa machine-generated.
6. **`bujang` keluar dari leksikon.** Di Medan dan di pergaulan Batak Urban
   frasa itu makian, bukan penegas santai. `gak ado` juga diturunkan
   pemakaiannya karena lebih terdengar Aceh ketimbang Medan.
7. Yang tetap tidak ikut berubah, rangka README, urutan bagian, `<details>`,
   tabel, badge, palet, `viewBox`, node, `@keyframes`, `transform-box`,
   `prefers-reduced-motion`, `<picture>`, penjaga, dan seluruh angka teknis.

Perubahan besar di v3.1 (2027-01-01, perintah pemilik produk)

1. **Seluruh nada teks pindah ke gaya tongkrongan anak Medan.** Suara lama
   adalah surat nokturnal yang puitis dan melankolis. Suara sekarang keras,
   blak-blakan, tengil tipis, dan santai, seperti ngobrol di warkop, tapi tetap
   aman. Faktanya tidak berubah, hanya cara bicara yang berubah.
2. **Kata ganti.** `aku`, `akulah`, `akupun`, `diriku`, `saya`, dan `kami` tetap
   dilarang. Pembaca disapa `kau`, kumpulan pembaca disapa `kelen`, dan bila
   penulis harus menyebut dirinya, pakai `awak` (aturan ini dicabut di v3.2).
3. **Yang tidak ikut berubah** — layout README, urutan bagian, struktur
   `<details>`, tabel, badge, palet, `viewBox`, node diagram, `@keyframes`,
   `transform-box: fill-box`, `prefers-reduced-motion`, `<picture>` light/dark,
   penjaga, dan seluruh angka teknis. Gaya teks diganti di atas rangka yang sama.
4. **Batas aman tetap keras.** Keras di lidah bukan izin untuk makian kasar,
   vulgar berat, rasisme, SARA, penghinaan fisik atau personal, pelecehan, dan
   ujaran kebencian. Lihat §5.

## 1. Fingerprint terkunci repo ini

Jangan diganti tanpa keputusan pemilik.

### 1.1 Layout archetype

**Meja Tongkrongan + Field Dossier** (empat lapis, rangkanya tidak berubah).

- Lapis 1, buka. Hero `<picture>`, badge, jump-link, satu baris identitas,
  tiga paragraf pembuka, satu alert yang earned.
- Lapis 2, penjelasan visual. `arch-*` lalu `flow-*`, masing-masing dengan
  lead-in satu baris dan dua sampai tiga kalimat prosa.
- Lapis 3, dossier. Tabel fitur, tabel spesifikasi, perintah, privasi,
  batasan. Angka dan fakta hidup di tabel, tidak di prosa.
- Lapis 4, lipatan. `<details>` untuk peta crate, format impor, pemeriksaan
  kontribusi, dan atribusi legal. Ditutup satu kalimat penutup yang menggema
  ke pembuka, tapi nadanya seperti pamit dari tongkrongan, bukan puisi.

Seksi dipisah hairline `---` atau `divider-*.svg`. Maksimal dua placement
divider. Judul seksi pendek dan anchor-safe (huruf kecil, tanpa tanda baca).

### 1.2 Motif SVG — keluarga "Folio" dan kartu berpita

Folio bergaris + konstelasi node sitasi berhairline + pita penanda buku,
dan lembar-lembar baru yang berbagi benang yang sama, hairline spektrum di
kepala, label mono berjarak huruf, kartu bersudut membulat, dan satu garis
ukur putus-putus. Domain-native, lulus swap-test, jangan ditukar motif generik
repo lain. Tujuh lembar kini hidup di `.github/assets/`, `formats`, `layout`,
dan `trust` adalah tambahan 2027-01-01 atas permintaan pemilik supaya suite
tidak mengulang bentuk yang sama.

Semua kanvas **hampir bujur sangkar atau tegak**, bukan banner melebar. Ini
keharusan, lihat §4 soal ponsel.

- Hero — `440×422,6` (rasio 1,04), ditampilkan pada `width="520"` supaya jadi
  masthead yang sedikit lebih lebar dari diagram di bawahnya; semua lembar lain
  tampil pada ukuran intrinsiknya. Folio ruling dan **peta jaringan dari metadata
  sitasi** dalam tiga lapisan kedalaman menempati blok atas, 36 simpul berradius
  bobot, 14 halo dan medan cluster, 43 jalur tergambar, dan lima hue menandai
  keanggotaan cluster, sitasi inti, metode, terapan, rujukan jauh, kolaborasi.
  Pita menggantung dari pin-nya di kanan atas, lalu wordmark terpusat, garis
  aksen, micro-line, dan satu baris mono platform di blok bawah, dengan satu
  baris legenda lima hue di antara peta dan micro-line. Radius lingkaran
  membawa bobot, jumlah simpul per hue tidak membawa peringkat.
- Arch — `440×488` (rasio 0,90, portrait). Tumpuk empat lapis, dua kolom 188
  dengan gap 32, bridge UniFFI lebar penuh sebagai focal, satu jahitan
  putus-putus antar engine dan facade. 7 node `.box`, 6 kawat.
- Flow — `440×440` (rasio 1,00). Enam tahap zigzag tiga baris, bukan conveyor
  lurus, pita mark di tahap Screening. 6 node, 5 sambungan.
- Divider — `440×48` transparan, hairline dengan dua titik cahaya dan permata.
- Formats — `440×432` (rasio 1,02). Tiga pita putus-putus, empat kartu per pita,
  tiap kartu memegang satu glif berkas, 12 kartu, 3 sambungan, satu butir per
  sambungan. Isi kartunya diambil dari `docs/formats.md`, bukan dari ingatan.
- Layout — `440×510,7`. Enam jendela kartu dua kolom tiga baris, tiap jendela
  berisi glif tata letak yang berbeda bentuknya, heksagon bersarang untuk
  k-core, cincin berjari untuk circular ego, dua gumpalan untuk Louvain.
- Trust — `440×464`. Satu kartu inti, empat kartu batas di sudut, tiga pil
  mitigasi, satu panah keluar. Semuanya berasal dari `docs/security.md`.

### 1.3 Token palet — pastel lembut (keputusan pemilik 2027-01-01)

Suite README memakai **turunan pastel** dari palet aplikasi (`windows/src/theme/palette.rs`
dan `docs/design-system.md`), bukan nilai aslinya. Permintaan pemilik, sengaja —
supaya nyaman dibaca lama dan tidak melelahkan mata. Palet aplikasi untuk UI
egui dan Android **tidak ikut berubah**, hanya aset `.github/assets/` yang
memakai nilai di bawah ini.

| Token | Dark | Light |
| --- | --- | --- |
| canvas / base | `#20242C` | `#F5F7FB` |
| surface | `#2C333E` | `#E9EDF5` |
| text | `#E9ECF3` | `#363D4B` |
| accent tunggal (cluster inti sitasi) | `#A9CBEB` | `#3F6B99` |
| edge (garis, non-teks) | `#7A8492` | `#7A8492` (bersama) |
| cluster metode | `#7FC6B2` | `#3F8C79` |
| cluster terapan | `#A99BD0` | `#7B6BA6` |
| cluster rujukan jauh | `#F0B87C` | `#A9762F` |
| kolaborasi, sintesis, ekspor | `#B3DE69` | `#5E8C2E` |
| jaringan, bridge, keluaran | `#9BD5E8` | `#2E7F9E` |
| komunitas, penanda | `#F4B6D2` | `#A8557F` |
| aksen permata divider | `#EC9A90` | `#C9736A` |

Ketentuan.

- Dark tidak memakai hitam pekat maupun putih murni, supaya kontrasnya lembut.
- Delapan hue pastel kini tinggal di palet, semuanya berchroma rendah dan
  diambil dari keluarga Set3 dan Pastel ColorBrewer. Plafon per berkas 12 hex,
  lima token dasar plus maksimal tujuh hue, dan `PALETTE` di guard adalah satu-
  satunya daftar yang sah, warna lain menggagalkan CI.
- Hue bukan hiasan dan tidak berpindah makna antar berkas. Di hero warna membaca
  keanggotaan cluster dan itu satu-satunya berkas yang punya legenda; di arch hue
  menandai lapis, di flow menandai tahap, di divider ia hanya bahan rambut garis.
  Di moda gelap keempat cluster memakai pastel murni (terang
  78-95%, satura 30-55%, diambil dari set Set3 ColorBrewer), dan tiap hue punya
  satu nada tengah untuk moda terang. VOSviewer membuang pelangi penuh pada 2018
  karena warna seharusnya membaca keanggotaan cluster, bukan bersaing dengan
  bentuk, jadi suite ini memakai empat hue saja, satu per cluster.
- Mode terang **tidak** menyalin pastel mentah. Kontras `#A9CBEB`, `#7FC6B2`,
  `#A99BD0`, `#F0B87C` terhadap `#F5F7FB` cuma 1,3 sampai 1,7, jadi berkas terang
  adalah turunan dengan peta hue tetap — `#20242C` ke `#F5F7FB`, `#2C333E` ke
  `#E9EDF5`, `#E9ECF3` ke `#363D4B`, `#A9CBEB` ke `#3F6B99`, `#7FC6B2` ke
  `#3F8C79`, `#A99BD0` ke `#7B6BA6`, `#F0B87C` ke `#A9762F`, `#EC9A90` ke
  `#C9736A`, `#7A8492` tidak berubah. Peta itu invertibel, dan CI membuktikannya.
- Maks 12 hex per berkas — lima token dasar plus maksimal tujuh hue cluster.
  Sebelumnya harga mati di 5, lalu 9 untuk empat cluster, kini 12 untuk delapan
  hue. Setiap pelebaran adalah permintaan pemilik, bukan keputusan agen, dan naik
  sendiri tanpa permintaan tetap penolakan.
- Kontras terverifikasi di kedua moda — teks ke canvas 13,2:1 (dark) dan
  10,2:1 (light), teks ke surface 10,8:1 dan 9,3:1, aksen ke surface 7,5:1
  dan 4,7:1. Hue cluster terhadap canvas gelap 6,1 sampai 7,9 (lilac terendah,
  mint tertinggi), nada terangnya terhadap surface 2,7 sampai 4,7 — semua dipakai
  sebagai isi dan garis, tidak pernah sebagai teks.- `.dim` memakai `opacity:.78`, hasil kontras 7,5:1 (dark) dan 5,4:1 (light).
  Nilai `.7` atau `.72` **tidak lagi aman** di light, ia jatuh ke 4,36:1.
- `#7A8492` adalah edge bersama, hanya untuk garis dan border, tidak pernah
  untuk teks (3,2 sampai 4,1:1).

### 1.4 Spesifikasi emosi-ke-gerak

Temperamen — anak tongkrongan yang jaga mesin sampai pagi. Mulutnya keras,
gerakannya tetap hati-hati, jadi geraknya exhale panjang, bukan refleks cepat.

| Perilaku | Durasi | Kurva | Sumber rasa |
| --- | --- | --- | --- |
| Ink draw (garis tergambar) | 2,4 s | `cubic-bezier(.45,0,.3,1)` | tinta menyentuh kertas |
| Bloom node | 1,1 s | `cubic-bezier(.34,1.16,.64,1)` | muncul dari diam, scale .5 ke 1, tidak pernah dari 0 |
| Parallax drift 3 lapis | 9,5 / 13,5 / 19 s | `cubic-bezier(.37,0,.63,1)` alternate, delay -3 s dan -7 s | layers tak pernah sinkron |
| Ribbon sway | 11 s | `cubic-bezier(.45,0,.55,1)` alternate ±2,2° | kertas yang belum ditutup |
| Arrival ring | 9,6 s loop, tampil ~1,5 s | `cubic-bezier(.16,1,.3,1)` | sampai, bukan berkedip |
| Packet wire | 9,6 s loop, transit 16% | `linear` di kawat, `cubic-bezier(.3,0,.2,1)` di flow | kerja yang berjalan sabar |
| Seam pulse / gleam | 6,4 s dan 4,6 s | `cubic-bezier(.45,0,.55,1)` | dua bagian ditahan satu ruang |
| Bead divider | 14 s | `cubic-bezier(.45,0,.55,1)` alternate | lampu lorong selepas tengah malam |
| Rise entry (baris, judul, node teks) | 640 ms | `cubic-bezier(.25,1,.5,1)` | semuanya mendarat, tidak ada yang mengetik |
| Drop entry (pita, penanda halaman) | 760 ms | `cubic-bezier(.34,1.56,.64,1)` | benda jatuh lalu settle, spring pelan |
| Quick draw (garis rambut, margin) | 1,5 s | `cubic-bezier(.45,0,.3,1)` | tarikan tangan, bukan tinta kubah |
| Lume border (kotak focal) | 7,4 s loop | `cubic-bezier(.45,0,.55,1)` | bingkai yang menjaga diri, stroke-opacity .55 ke 1 |
| Hush wire (konektor) | 8,8 s dan 11,2 s | `cubic-bezier(.45,0,.55,1)` | kabel ikut hidup saat paket lewat |
| Sheen sweep (hero, divider) | 11 s dan 12 s, sapuan 31-38% | `cubic-bezier(.45,0,.55,1)` | cahaya pagi melewati kertas, sekali lalu rest |
| Comet (jalur terjauh hero) | 16 s dan 19 s | `cubic-bezier(.3,0,.2,1)` | satu sitasi menempuh relasi paling panjang |
| Twinkle node jauh | 5,5 / 7,2 / 8,6 s | `cubic-bezier(.45,0,.55,1)` | tiga jam berbeda, tidak pernah serempak |
| Gem tilt (divider) | 9,6 s | `cubic-bezier(.45,0,.55,1)` | permata yang diputar tangan, ±4 derajat |
| Hub beat (titik pusat hero) | 6,8 s | `cubic-bezier(.45,0,.55,1)` | janji yang dijaga, napas di bawah ketenangan |
| Orbit bead (lingkup pengaruh) | 22 s, transit 42% | `cubic-bezier(.65,0,.35,1)` | satu rujukan mengitari simpul pusat, lalu rest panjang |
| Star sparkle (node tersibuk) | 13 s, tampil ~1,5 s | `cubic-bezier(.16,1,.3,1)` | kilau sesaat, bukan lampu neon |
| Wordmark wipe | 1,15 s | `cubic-bezier(.65,0,.35,1)` | tirai terbuka dari tengah, bukan fade |
| Paper holes | bloom berjenjang 1,62 / 1,74 / 1,86 s | `cubic-bezier(.34,1.16,.64,1)` | folio sungguhan punya tiga lubang |
| Aura focal (arch) | 8,2 s | `cubic-bezier(.45,0,.55,1)` | ruang cahaya, opacity .045 ke .13 |
| Chevron arah (arch) | 3,4 s, delay 0 dan 0,45 s | `cubic-bezier(.45,0,.55,1)` | kerja selalu turun |
| Scan line (arch) | 21 s, transit 24% | `cubic-bezier(.65,0,.35,1)` | garis ukur menutup seluruh stack sekali |
| Stage flash (flow) | 12 s per tahap, delay ikut jam | `cubic-bezier(.45,0,.55,1)` | tahap yang baru disinggahi menyala sejenak |
| Step ticks (flow) | 12 s, delay .2 / 1,3 / 3,9 / 6 / 8,5 / 10,5 s | `cubic-bezier(.45,0,.55,1)` | enam hitungan langkah di kepala diagram |
| Counter bead (divider) | 18 s | `cubic-bezier(.45,0,.55,1)` alternate | lampu kedua, arah berlawanan |
| Gem ring (divider) | 15 s | `cubic-bezier(.16,1,.3,1)` | satu cincin keluar, lalu garis tenang lagi |
| Cluster field (hero) | jam halo 7,6 / 9,4 / 12,2 s | `cubic-bezier(.45,0,.55,1)` | tiap kelompok bernapas pada waktunya sendiri |
| Spectrum rule (arch, flow) | quick draw 1,5 s | `cubic-bezier(.45,0,.3,1)` | satu garis rambut membawa keempat hue sekaligus |
| Second comet (hero) | 19 s di tautan terpanjang kedua | `cubic-bezier(.3,0,.2,1)` | dua sitasi sedang menempuh jalan, bukan satu |
| Legend row (hero) | tanpa gerak, opacity tetap | — | peta tanpa keterangan warna hanyalah hiasan |
| Band march (formats) | 26 / 34 / 42 s | `linear` | bingkai pita yang digambar tangan, bukan dicetak |
| Stamp ring (formats, trust) | 12,4 / 15,8 / 19,2 s dan 15,6 s | `cubic-bezier(.16,1,.3,1)` | cap yang jatuh setelah berkas selesai dibaca |
| Sift bead (formats) | 13,6 s dan 17,4 s | `cubic-bezier(.65,0,.35,1)` | satu baris disaring di bawah label |
| Glyph tidy (formats) | 6,8 / 8,4 / 10,6 s | `cubic-bezier(.45,0,.55,1)` | ikon yang tidak berdenyut serempak |
| Breath glyph (layout) | 8,2 / 10,4 / 12,6 s | `cubic-bezier(.45,0,.55,1)` | gumpalan yang bernapas, tiga jam |
| Slow turn (layout) | 42 s dan 58 s, satu reverse | `linear` | tatanan yang memutar seleambat jarum jam |
| Shell cascade (layout) | 9,8 s, delay 0 / 1,6 / 3,2 s | `cubic-bezier(.45,0,.55,1)` | kulit k-core dibuka dari dalam |
| Bridge ring (layout) | 14,2 s | `cubic-bezier(.16,1,.3,1)` | satu jembatan komunitas dilaporkan sekali |
| Ring rider (layout) | 21 s | `cubic-bezier(.65,0,.35,1)` | butir menyusuri cincin ego, lawan arah putarannya |
| Gate pulse (trust) | 9,6 s | `cubic-bezier(.16,1,.3,1)` | inti menguak sekali, lalu tenang |
| Beacon (trust) | 8,8 s | `cubic-bezier(.45,0,.55,1)` | satu panah keluar yang diizinkan |
| Sheen in clip (trust) | 13,8 s, sapuan 34% | `cubic-bezier(.45,0,.55,1)` | cahaya tidak boleh keluar dari dinding kartu |

Aturan gerak yang tidak boleh dilanggar

- Satu jam cerita per diagram. arch `9.6s`, flow `12s`, dengan rest gap
  minimal 10% loop sebelum berulang.
- Stagger sibling 0,1 s sampai 1,1 s. Durasi identik pada sibling adalah
  tanda paling jelas bahwa gambar dibuat mesin.
- Aksen tunggal. Node tidak diwarnai, hanya jalur cerita yang pakai aksen.
- Setiap elemen yang di-`scale()` atau di-`rotate()` wajib `transform-box:
  fill-box` plus `transform-origin` eksplisit, dan dibungkus `<g>` statis agar
  Safari dan Chromium tidak memutar dari sudut (0,0).
- `pathLength="100"` untuk stroke-draw dan packet, tanpa `<animate>`.
- Frame statis harus lengkap. Base state = kondisi selesai. Elemen murni
  dekoratif (ring, packet) diberi `opacity:0` secara default, lalu
  `prefers-reduced-motion` tinggal mematikan animasi dan frame-nya terbaca
  utuh tanpa sisa.
- Jangan pernah `scale(0)`. Mulai dari 0,5 dengan opacity.
- `stroke-dasharray` wajib hidup di dalam `@keyframes`, bukan di aturan dasar.
  Renderer yang mengabaikan `pathLength` (resvg, Safari lama) mengubah garis
  rambut bertotol-totol bila `stroke-dasharray:1` diletakkan di kelas `.ink`.
- `pathLength` hanya dipercaya pada `<path>`. Elemen yang mau di-draw-on tidak
  boleh dipakai sebagai `<line>`; tulis `<path d="M40,60 H480"/>`.
- Base state setiap kelas loop wajib sama dengan nilai ujung keyframe-nya.
  `.lamp` diberi `opacity:.28` dan `.sheen` `opacity:0` supaya frame
  reduced-motion tidak kebetulan tampil menyala atau hilang.
- Satu elemen tidak menanggung dua kelas yang saling menimpa. `.accs` membawa
  `fill:none`, jadi menempelkannya pada kotak bersurface menghapus fill-nya;
  untuk kotak focal pakai `.focal` yang hanya mengatur `stroke`.
- `transform` attribute tidak boleh menempel pada elemen yang animasinya
  menyentuh `transform`. CSS menggantikan atribut, bukan menambahnya, jadi
  permata `rotate(45)` yang diberi kelas `bloom` berubah jadi kotak di browser
  sementara perender diam tetap melihat berlian. Gerakkan grup pembungkusnya,
  bukan elemennya.
- Setiap `url(#id)` wajib menunjuk id yang ada di berkas yang sama, gradient
  atau clipPath yang hilang membuat fill atau clip diam-diam tidak terpasang.
- Elemen yang di-clip `clipPath` harus punya base state lengkap, wipe
  `scaleX(.02)` hanya hidup di dalam keyframes, supaya frame reduced-motion
  menampilkan kata utuh.
- Dua animasi pada satu selektor boleh dan justru rapi, misalnya `.drawgleam`
  (draw lalu gleam) atau penanda halaman yang `drop` lalu `mark`, selama
  keduanya terdaftar di blok reduced-motion.

### 1.5 Voice persona

Orang Medan yang biasa di warkop dan ngerti mesinnya sendiri. Bicaranya ceplas,
datar ke faktanya, ada reaksi manusiawi (kesal, heran, puas, santai), dan tidak
bersusun-susun kalimat. Hasil tulisan harus terasa diketik orang yang sudah
seribu kali beresin referensi jam sebelas malam, bukan ditulis tim marketing.
Yang dijaga di bagian ini ada dua lapis, kata dan struktur; dua-duanya harus
Medan, salah satu cukup bikin teks terasa palsu.

**Dialek, bukan gaul Jakarta (v3.5).** Pemilik produk menolak hasil v3.4 dengan
kalimat "ga ada medan-medan nya kau buat, malah kek macam promosi". Berarti
slang Jakarta (gak, aja, doang, cepet) yang ditaburkan ke kalimat Indonesia
masih belum dianggap Medan. Yang dipakai sekarang dialek Melayu Medan.

- Penanda dialek yang harus kelihatan: `ko` (kau), `gada` / `tak ado` (tidak
  ada), `reti` (tahu), `cak lah` (bagaimana), `dah` (sudah), `belom` (belum),
  `kek` (kayak), `ni` / `tu` (ini / itu), `mari` (sini), `kalok` (kalau),
  `pun`, `kali` (sangat), `jan` (jangan), `suka ati`, `palak` (kepala),
  `capang` (repot), `longor` (santai).
- Tiap blok prosa di zona suara wajib bawa minimal satu penanda dialek. Blok
  yang bersih dari penanda berarti masih bahasa Indonesia biasa.
- Pembuka README itu sapaan, bukan perkenalan produk. Bentuk yang diterima:
  "Woi bujang, cak lah ko tengok ini dulu." Bentuk yang ditolak: "Buat yang
  ngurusin bibliometrik, ini alatnya", "Biblionexa adalah ...", "Ini alat buat
  peneliti yang ...". Jangan jual barang, cerita dulu kerjaan yang bikin pening.
- Nada promosi dilarang keras. Superlatif, daftar keunggulan, "solusi",
  "dirancang untuk", "membantu peneliti", kalimat yang terdengar seperti
  landing page — semua temuan.

**Register cakapan (v3.4).** Kalimat yang gramatikanya tulis tapi dikasinya Medan
tetap terasa formal, dan pemilik produk sudah tiga kali menolak hasil yang
begitu. Acuan bunyinya chat, bukan paragraf majalah.

- Kontraksi wajib bila padanan cakapannya ada.

  | tulis | cakapan |
  | --- | --- |
  | tidak | tak / gak |
  | saja | aja |
  | sudah | udah / dah |
  | kalau | kalok |
  | lihat | tengok |
  | hanya | cuma |
  | sangat | kali (hebat kali) |
  | agar | biar |
  | untuk | buat |
  | melalui | lewat |
  | menyebabkan | bikin |
  | terdapat | ada |
  | bagaimana | cemana / kekmana |

- Prokitik dianjurkan: `tinggal kau salin`, `yang kau jalankan sendiri`, `itu
  urusanmu`, `di komputermu sendiri`, `mesinmu`. `awak` tetap dilarang,
  `aku/saya/kami` tetap nol, `kau` berdiri sendiri cukup satu dua kali.
- Pasif tulis berantai dicabut dari zona suara: `dibangkitkan dari` jadi `keluar
  dari`, `dibekukan pada tag` jadi `dikunci di tag`, `dilaporkan secara
  terstruktur` jadi `dilaporkan, pesannya terstruktur`.
- Tanya-jawab retoris itu alat utama, bukan hiasan: "Ungah-mengunggah? Gak ada.",
  "Keputusan screening? Ya hilang."
- Panjang kalimat dalam satu paragraf harus beda tajam, campur 3-5 kata dengan
  20-an kata. Tiga kalimat panjangnya nyaris sama = temuan.
- Bullet juga tidak boleh seragam: campur satu kalimat, dua kalimat, satu klausa.
- Diukur pakai alat, bukan perasaan.
  `python3 .agents/skills/repo-readme/tools/gaya.py --svg` — zona suara wajib
  skor >= 0.60 dan `TOTAL TEMUAN GAYA 0`.


**Struktur, bukan cuma kata (v3.3).** Kalimat yang kosakatanya Medan tapi
tata bahasanya tulis tetap gagal. Yang bikin terasa orang Medan ngomong itu
pola kalimatnya.

- Boleh dan harus: kalimat pendek tanpa subjek ("Udah.", "Gak ada.", "Sikat."),
  topik dilepas dulu lalu dijelas ("Datanya? Di mesin sendiri."), predikat
  didahulukan ("jauh kali", "palak kali kalok ketahuan belakangan"),
  pertanyaan retoris yang langsung dijawab sendiri, dan dua tiga klausa pendek
  disambung koma, bukan konjungsi.
- Dicabut sebagai pola tulis: `jika` (pakai `kalok`), `agar` (`biar`), `untuk`
  (`buat`), `hanya` (`cuma`), `sangat` (`kali`), `melalui` (`lewat`),
  `menyebabkan` (`bikin`), `menunjukkan` (`ngasih lihat`), `terdapat`
  (`ada`). `belum` boleh `belom`, `tidak` boleh `tak`.
  Juga buang `sehingga`, `namun`, `serta`, `yakni`, `yaitu`, `apabila`,
  `bahwa`, `telah`, `dapat`, `selain itu`, `dengan demikian`, `perlu diingat`,
  `hal tersebut`, `berfungsi sebagai`.
- Satu ide satu kalimat, tapi panjang kalimat jangan seragam. Paragraf yang
  semua kalimatnya 15-22 kata terasa machine-generated. Selang-seling 3 kata
  dan 25 kata.
- Pasif `di-...-kan` berantai dilarang kalau versi aktif lebih pendek:
  "kolom diusulkan" cukup, "kolom yang diusulkan lewat mekanisme
  ColumnMappingSuggestion disediakan" jangan.
- Bullet tidak boleh berseragam. Boleh satu bullet tiga kata, boleh satu bullet
  dua kalimat. Kalau kerangka tiga bullet berurutan identik, rombak.
- Heading dan lead-in tidak mengulang nama seksi. "## Privasi" tidak perlu
  dibuka "Bicara soal privasi, ...".
- Contoh sebelum-sesudah.
  - baku: "Kolom yang tidak dikenal akan diusulkan melalui mekanisme
    `ColumnMappingSuggestion` sehingga tidak dibuang secara diam-diam."
  - medan: "Kolom yang tak dikenal tidak dibuang, diusulkan dulu lewat
    `ColumnMappingSuggestion`."
  - baku: "Apabila hasil yang diperoleh tidak dapat direproduksi, mohon
    dilaporkan disertai berkas sumber."
  - medan: "Hasil di mesin kelen tidak cocok? Buka issue, sertakan berkas dan
    versinya sekalian."
  - baku: "Fitur ini disediakan untuk menjamin konsistensi tata letak."
  - medan: "Ini biar tata letaknya tidak berubah-ubah."

- **Nol suasana.** Jangan ada kalimat yang isinya cuma mengatur mood atau
  membangun pemandangan. "Jam dua pagi. Daftar pustaka masih acak-acakan." itu
  bukan informasi, itu suasana. Buang, ganti fakta yang diwakilinya.
- **Nol majas.** Larang perbandingan (`bagaikan`, `laksana`, `kek ... aja`),
  larang alat dipersonifikasi (`dia cuma jagain`, `keputusan dicatat namanya`,
  `sumber disapa`, `kartu memegang`, `pil duduk`), larang penutup aforisme
  (`sitasi akhirnya bisa saling nyapa`), dan larang pola retoris yang diulang
  (`bukan X, tapi Y` lebih dari sekali dalam satu halaman).
- **Emosi itu bagian dari informasi.** Boleh dan sebaiknya ada: `pening`,
  `palak`, `gerah`, `gondok`, `kaco`, `loak`, `heran`, `sukak`, `ngeri kali`,
  `tak jelas kali`. Pakai pada saat reaksi itu memang muncul dari pekerjaan
  nyata (data kotor, hasil tidak bisa diulang, kolom hilang). Reaksi yang tidak
  nyambung ke pekerjaan berarti kata itu dipaksa, buang.
- **Sapaan.** `kita` untuk penulis dan pembaca, `kelen` untuk pembaca banyak,
  `kau` secukupnya dan hanya bila penutur sungguh menyapa. `awak` dilarang
  karena ambigu. Nol `aku`, `akulah`, `akupun`, `diriku`, `saya`, `kami` di
  prosa mana pun, juga di `<text>`, `<title>`, dan `<desc>` SVG.
- **Partikel.** Maksimal satu penanda per kalimat, dan jangan penanda yang sama
  dua kali dalam satu paragraf. Putar `lah`, `kali`, `bah`, `pulak`, `makannya`,
  `ja`, `doang`, `ni`/`tu`. Kalau sebuah kalimat sudah kuat tanpa partikel,
  jangan ditambahi.
- Diksi yang boleh hidup, dipakai sesuai makna, bukan ditabur — `cemana`,
  `kekmana`, `tengok`, `cakap`, `ngomong`, `bel`, `selo`, `santuy`, `sikit`,
  `cekak`, `enceng`, `lasak`, `kaco`, `loak`, `baling`, `apek`, `palak`, `gerah`,
  `pening`, `gondok`, `heran`, `ngeri kali`, `paten`, `gacok`, `aman`, `tak ada`,
  `mana ku tau`, `ndak tau`, `ni`/`tu`, `pulak`, `makannya`, `sikat saja`.
- Ritme datang dari isi, bukan dari gaya: selang-seling kalimat panjang dan
  pendek, boleh satu kalimat dua tiga kata untuk penegasan, tapi jangan
  dipakai sebagai efek dramatis.
- `---` dan `—` tidak dipakai di prosa. Ganti dengan koma, titik, atau kurung.
  Titik dua malas tetap dilarang, termasuk di caption dan `<text>` SVG.
- **Batas aman.** Keras boleh, kasar tidak. Dilarang makian berat dan vulgar
  (misalnya `pukimak`, `kimak`, `bujang inam`, `bodat`, `lontong`, `lapet`,
  `bengak`, `longor`, `lantam`, `kepala otak`, `bangsat`, `anjing`), rasisme,
  SARA, hinaan fisik atau personal, pelecehan, dan ujaran kebencian. Candaan
  wajib nyambung ke fungsi nyata repo ini; kalau candaannya bisa ditempel ke
  repo lain, buang.
- Zona suara (gaya bebas hidup) — micro-line hero, paragraf pembuka, lead-in
  satu baris tiap seksi, caption SVG, pengantar `<details>`, nada batasan,
  kalimat penutup.
- Zona tajam (100% persis, tanpa slang) — perintah, blok kode, tabel
  spesifikasi/format/modul, target platform dan SDK, jaminan keamanan dan
  privasi, teks legal. Di mari gaya berhenti, yang bicara faktanya.
- Protect-list seam. Pola di bagian ini adalah kanon. Strip anti-slop tidak
  boleh meratakan ritme tongkrongan yang sudah earned, dan jangan pula
  menyeret slang masuk ke zona tajam. Bila bertabrakan, laporkan ke pengguna,
  jangan sunting diam-diam. Larangan di §5 tetap menang atas gaya.

### 1.6 Jangkar fakta domain (rusak bila nama proyek diganti)

Enam hal yangREADME ini klaim. Di v3.2 daftar ini jadi jangkar **fakta**, bukan
kiasan: tiap butir ditulis apa adanya, tanpa perbandingan, dan tetap harus
bisa ditunjuk berkasnya.

1. Audit screening → keputusan screening disimpan sebagai catatan, bisa dibuka
   lagi, tidak berhenti di ingatan penulisnya.
2. Dedup berlapis → sumber yang masuk dua kali ketahuan sebelum masuk grafik.
3. Lokal tanpa telemetri → data tinggal di mesin sendiri, jaringan keluar hanya
   untuk kueri yang dijalankan.
4. Jaringan sitasi dan SNA → karya yang tidak pernah saling kutip bisa tampil
   dalam satu peta.
5. Penolakan `.sav` dan `.por` → format yang tidak didukung ditolak dengan pesan
   error terstruktur, parsernya tidak ditebak.
6. FTS5 dan 29 tabel → pencarian teks penuh dan skema riset berjalan di satu
   berkas SQLite.

### 1.7 DO dan DON'T untuk repo ini

- DO — buka dengan sapaan Medan, langsung ke kerjaan yang bikin pening.
  "Woi bujang, cak lah ko tengok ini dulu. Ref dari Scopus, WoS, sama OpenAlex
  kolomnya beda-beda terus, satu artikel bisa masuk tiga kali, gada yang reti."
- DON'T — "Buat yang ngurusin bibliometrik sama jaringan sosial, ini alatnya."
  (masih perkenalan produk, nada katalog; pemilik sudah menyuruh buang bagian ini)
- DON'T — "Biblionexa dirancang untuk membantu peneliti menavigasi corpus besar."
  (landing page, superlatif terselubung)
- DO — penanda dialek kelihatan di tiap blok. "Keputusan screening yang ko ambil
  pagi, sore dah ilang bareng riwayat browser. Malah bagian itu yang bikin palak."
- DON'T — "Ungah-mengunggah? Gak ada. Datanya ya di situ juga, di komputermu
  sendiri." (gaul Jakarta, belum Medan. Yang diterima: "Ungah-mengunggah? Gada.
  Datanya ya di situ-situ, tak numpang di server orang.")
- DO — kontraksi dan pasif dibalik seperti orang ngomong. "Binding-nya keluar
  dari definisi Rust, gada yang ngetik tangan, soalnya sinkron manual dua bahasa
  begini paling gampang bikin kaco."
- DON'T — "Binding dibangkitkan dari definisi Rust agar konsistensi antar bahasa
  terjaga." (tata bahasa tulis)
- DON'T — tiga bullet berurutan yang polanya identik (daftar berseragam).
- DO — penutup ajakan yang spesifik. "Hasil di mesin ko tak cocok dengan angka di
  tabel ni? Buka issue, sertakan berkasnya sama versinya."
- DON'T — "Kami berkomitmen pada kualitas dan transparansi." (first person jamak
  plus nada korporat)
- DON'T — "Sitasi-sitasi itu saling menyapa dalam simfoni malam yang sunyi."
  (nada sastra lama)
- DON'T — "Cek dulu lah bangsat, kode ni gak kaleng-kaleng." (makian; gaya keras
  bukan izin untuk kasar)
- DON'T — `cargo test --workspace, sikat kelen!` (slang yang menyeret masuk blok
  perintah, perintah jadi tidak bisa disalin mentah)
- DON'T — `awak`, `kamu`, `Anda`, `aku`, `saya`, `kami` di seluruh zona suara.
## 2. Matriks pemicu — MUST UPDATE vs SKIP

Nilai setiap perubahan terhadap tabel ini sebelum commit. Catat hasilnya di
pesan commit dan ringkasan PR sebagai `README: Updated (<seksi>)` atau
`README: N/A (<alasan singkat>)`.

| Perubahan | Keputusan | Yang diperbarui |
| --- | --- | --- |
| Fitur atau mekanisme pengguna berubah (modul, format impor/ekspor, platform, pipeline) | MUST UPDATE | README §Fitur; SVG arch/flow bila bentuknya ikut berubah |
| Crate atau workspace ditambah, dipindah, dihapus | MUST UPDATE | README §Spesifikasi, `<details>` peta crate, jumlah node arsitektur |
| Format impor atau ekspor ditambah/diubah di `docs/formats.md` | MUST UPDATE | `formats-*.svg`, kartu dan glifnya, bukan hanya teks |
| Layout atau algoritme komunitas baru di `docs/algorithms.md` | MUST UPDATE | `layout-*.svg`, jendela baru dengan glif sendiri |
| Batas kepercayaan atau mitigasi baru di `docs/security.md` | MUST UPDATE | `trust-*.svg` dan README §Privasi |
| Arsitektur, protokol, penyimpanan, atau arah dataflow berubah | MUST UPDATE | `arch-*.svg` dan/atau `flow-*.svg` wajib digambar ulang, bukan cuma teks |
| Perintah publik berubah (test, build, workflow CI yang dikutip) | MUST UPDATE | README §Mulai cepat, §Pemeriksaan |
| Versi toolchain, SDK, API target, atau batas resource berubah | MUST UPDATE | README §Spesifikasi |
| Batas keamanan, privasi, enkripsi, telemetri, atau disclaimer merek berubah | MUST UPDATE | README §Privasi, alert `> [!IMPORTANT]`, §Lisensi |
| Lisensi atau atribusi pihak ketiga berubah (termasuk aset peta) | MUST UPDATE | `<details>` atribusi, wajib 100% utuh |
| Tag atau rilis resmi terbaru berubah | MUST UPDATE | README §Rilis (badge release dinamis, tidak perlu disentuh) |
| Jumlah `#[test]` berubah | MUST UPDATE | README §Fitur baris Mutu |
| Versi kontrak inti atau research berubah | MUST UPDATE | README §Arsitektur dan alert kontrak |
| Token palet berubah di `palette.rs` (cek juga turunan pastel §1.3) | MUST UPDATE | Regenerasi keempat belas SVG lewat peta hue §1.3, lalu cek kontras ulang |
| Path dokumen yang ditautkan README berubah | MUST UPDATE | Semua tautan README |
| Refactor internal, rename privat, komentar, formatting tanpa perubahan perilaku | SKIP | `README: N/A (internal)` |
| Bug fix yang memulihkan perilaku terdokumentasi | SKIP | `README: N/A (bug fix)` — kecuali menutup batasan yang tertulis di README, maka MUST UPDATE |
| Test-only, tweak piksel UI, bump patch dependensi tanpa syarat berubah, cache CI, draf WIP | SKIP | `README: N/A (<alasan>)` |
| File tugas ini sendiri, `AGENTS.md`, atau guard berubah | MUST UPDATE (self-check) | Jalankan §6 penuh |

Ragu — bila pengguna repo bisa melihat perubahannya dari luar, pilih MUST
UPDATE.

## 3. Claim ledger dan sumber kebenarannya

Verifikasi dengan perintah pada commit yang sama, bukan dengan ingatan.
Klasifikasi tiap klaim sebagai **Verified** (terbukti di repo), **Attributed**
(menurut dokumen repo, sebutkan sumbernya), atau **Qualified** (beri syarat di
dekat klaim). Klaim yang tidak ketiganya harus dihapus, bukan diperhalus.

| Klaim | Sumber |
| --- | --- |
| Jumlah crate per workspace | `ls rust/crates research/crates` |
| Jumlah tes per workspace | `grep -r '#\[test\]' --include='*.rs' <dir>` untuk `rust/`, `research/`, `windows/` |
| Format impor bibliografis | `docs/formats.md`, dispatch di `rust/crates/bibsna-ingest/src/` |
| Format impor tabular dan batasnya | `research/crates/res-tabular/src/lib.rs` (`MAX_SOURCE_BYTES`, `MAX_ROWS`, `MAX_COLS`) |
| Algoritme jaringan, komunitas, statistik | `docs/algorithms.md`, `bibsna-algo`, `bibsna-netgen`, `bibsna-stats` |
| Nama layout yang digambar di `layout-*.svg` | `docs/algorithms.md` §4–§8 dan §17 |
| Kartu dan pil di `trust-*.svg` | `docs/security.md` bagian Batas kepercayaan dan tabel Aktor & abuse case |
| Glif dan label di `formats-*.svg` | `docs/formats.md`, nama parser ditulis apa adanya |
| Perintah CI | berkas `.github/workflows/ci-*.yaml`, baca `run:` apa adanya |
| Versi kontrak | `docs/contracts/core-api-spec.md` (inti), `docs/contracts/research-v1.1-api-spec.md` (research) |
| Jumlah tabel skema riset | `grep -hoiE 'CREATE TABLE( IF NOT EXISTS)? [a-z_0-9]+' research/crates/res-db/migrations/*.sql` |
| Target Android dan SDK | `app-android/app/build.gradle.kts` |
| Target Windows dan C runtime statis | `windows/README-PORTABLE.txt`, ADR-0103 |
| Versi toolchain Rust | `rust/rust-toolchain.toml`, `research/rust-toolchain.toml`, `windows/rust-toolchain.toml` |
| Palet warna | `windows/src/theme/palette.rs`, `docs/design-system.md` |
| Jaringan, allowlist, tanpa telemetri | `docs/security.md`, `windows/README-PORTABLE.txt` |
| Disclaimer merek dan status independen | `NOTICE-CORE.md` bagian Merek dagang, ADR-0001 |
| Atribusi aset peta | `NOTICE-RESEARCH.md`, ADR-0204, `research/assets/world_110m_cc0.LICENSE.txt` |
| Rilis dan tag | `gh release list`, `git ls-remote --tags origin` |

Yang **tidak** boleh ditulis — benchmark yang belum ada di `docs/benchmarks/`,
jumlah bintang, klaim kompatibilitas tanpa kode dispatch, roadmap yang tidak
ada di issue atau ADR, atau perangkat yang belum diverifikasi CI.

## 4. Aturan aset SVG (`.github/assets/`)

Suite wajib berpasangan — `hero`, `arch`, `flow`, `divider`, `formats`,
`layout`, `trust` kali `-dark` dan `-light`, empat belas berkas. Guard mengambil
daftar lembar dari isi `.github/assets/`, bukan dari daftar tangan, jadi lembar
baru langsung ikut semua aturan begitu ditambahkan. Di README selalu lewat
`<picture>` + `prefers-color-scheme`, dan fragmen `#gh-dark-mode-only` /
`#gh-light-mode-only` dilarang.

- XML mandiri yang valid, `xmlns`, `viewBox`, `width`, `height`, `role="img"`,
  `<title>`, `<desc>`, id `aria-labelledby` yang sama di kedua varian.
- Tepat satu blok `<style>`. Hanya CSS `@keyframes`. Dilarang — `<script>`,
  atribut `on*=`, SMIL `<animate*>`, `<foreignObject>`, `<image href>` eksternal,
  `@import`, `url()` yang tidak diawali `#`, webfont dari jaringan.
- Wajib `@media (prefers-reduced-motion: reduce)` yang mematikan animasi, dan
  frame statis wajib terbaca lengkap.
- `transform-box: fill-box` dan `transform-origin` eksplisit untuk setiap
  selektor yang men-scale, rotate, atau skew, di dalam `<g>` induk statis.
- Maks 12 hex, maks 81.920 byte (suite hidup sekarang 5,7 sampai 26,0 KB per
  berkas, 223,0 KB untuk empat belas berkas, 10 sampai 22 `@keyframes` per lembar),
  `4px` grid, padding teks minimal 16px, diagram maksimal 9 node `.box` dan
  12 konektor orthogonal, tanpa garis menembus node, tanpa teks terpotong viewBox.
- Berkas terang adalah **turunan** berkas gelap lewat peta hue §1.3, bukan salinan
  yang disunting tangan. CI membandingkan sidik jari struktur (nama `@keyframes`,
  selektor kelas, `id`, referensi `url(#...)`, daftar `animation-delay`, multiset
  tag) dan hasil penerapan peta, lalu menuntut panjang byte yang sama.
- Ikon digambar sebagai path, bukan emoji, bukan `<image>`, bukan font ikon.
  Satu glif berukuran kotak 20–26 unit, stroke 1,1–1,4, dan hue glif sama dengan
  hue kartunya supaya terbacalah satu benda, bukan dua.
- Tidak ada teks yang keluar viewBox atau menyapu kartu tetangga. Diperiksa dua
  kali, estimator lebar (0,63 em sans dan 0,60 em mono terhadap DejaVu Sans) dan
  render `@resvg/resvg-js` pada 390 px, keduanya nol tabrakan sebelum commit.
- Sapuan cahaya atau gelembung yang bisa keluar dari induknya wajib dijepit
  `clipPath`, dan `clipPath` wajib punya state dasar yang terbaca penuh.
- Font stack sistem — `system-ui` dan `ui-monospace`. Lebar teks diverifikasi
  dengan renderer memakai **DejaVu Sans**, yang lebih lebar dari `system-ui`,
  supaya muat di DejaVu berarti muat di browser.
- Teks di dalam SVG — nol `aku`, nol titik dua, nol paragraf yang mengulang
  prosa README. Prinsipnya, visual memperlihatkan dan README bercerita.
- **Kaidah ponsel, yang paling penting.** Skala render = lebar_kontainer /
  viewBox_lebar. Pada `390px`, kanvas `720` memberi skala 0,54 dan kanvas `620`
  memberi 0,63, sehingga label 11,5 px runtuh menjadi 6 sampai 7 px dan gambar
  terbaca seperti poster landscape yang menyusut. Karena itu lebar viewBox
  suite ini dikunci di **440 sampai 520**, dan komposisinya disusun ulang
  menjadi tumpukan tegak, bukan lajur melebar. Judul node minimal 15 sampai 16
  unit, sublabel minimal 11 unit. Jangan pernah lagi membuat banner Hero lebih
  lebar dari 560 unit.
- Aset `<img>` di README wajib membawa atribut `width` yang sama dengan lebar
  viewBox, supaya di laptop tampil pada ukuran intrinsiknya dan di ponsel
  menyusut rapi ke lebar konten, bukan dipaksa memenuhi kolom penuh.
- Light dan dark wajib parity geometri. Derivasi `-light` dari `-dark` lewat
  substitusi warna saja, lalu bandingkan skeleton-nya.
- **Kelas hue jangan membawa `fill:none` kalau kelas itu juga dipakai di
  kartu.** Suite menaruh hue pada `<rect class="box s1">`; bila `.s1` ditulis
  `stroke:…;fill:none`, aturan itu menang atas `.box{fill:…}` yang declare
  lebih awal dan seluruh kartu menjadi transparan — lembar terasa kosong walau
  koordinatnya rapat. Perbaiki dengan selector elemen setelah blok hue,
  `rect.box,rect.core,rect.pill{fill:#2C333E}`, supaya glif path tetap boleh
  memakai kelas yang sama tanpa kehilangan permukaannya.
- Setiap `animation-delay` wajib membawa satuan. `animation-delay:1.86` bukan
  waktu, deklarasi dibuang, dan semua elemen mendarat serentak pada frame
  pertama — gerakan terasa patah, bukan berjenjang.
- **Alat ukur wajib diuji dengan tes negatif.** Audit geometri yang pernah
  melaporkan nol tabrakan sementara lembarannya jelas bertumpuk sedang
  membaca perintah path relatif (`l v c m`) sebagai koordinat absolut, dan alat
  sapuan pernah melaporkan nol karena blok `prefers-reduced-motion`
  (`animation:none`) ditafsirkan sebagai definisi gerak. Sebelum sebuah alat
  dipercaya, rusakkan satu nilai, pastikan alat itu menemukan kerusakannya,
  lalu pulihkan.
- Kerapatan tinta diukur dari piksel, bukan dari gabungan bbox. Render ke PNG
  lalu hitung bagian kanvas yang berbeda dari warna kanvas; lembar kartu wajib
  berada di atas ambang 40%, dan `divider` dikecualikan karena ia memang garis.
- **Biaya gerak diukur, bukan dirasakan.** Suite dibaca lewat `<img>`, dan
  untuk SVG di dalam `<img>` Blink tidak mengomposit tiap elemen: frame gambar
  diperbarui dari thread utama, dan properti yang memicu raster ulang adalah
  `stroke-dashoffset`, `stroke-dasharray`, `stroke-width`, `stroke-opacity`,
  `r`, `cx`, `cy`, `x`, `y`, `width`, `height`, `fill`, `stroke`, `stop-color`,
  `offset-distance` — semuanya. `opacity` dan `transform` tidak. Karena itu:
  nol loop tanpa henti yang menyentuh properti paint; gerak merayap di kabel
  digambar sebagai titik yang berpindah dengan `translate` menyusuri
  `geo.polyline(path)`, bukan sebagai dashoffset yang digeser; `scale` dilepas
  dari loop yang bbox-nya di atas 8% kanvas.
- **Yang bikin scroll patah bukan jumlah animasi, tapi berapa banyak elemen yang
  nilainya benar-benar berubah pada satu frame, dan seberapa luas.** Karena itu
  setiap keyframe wajib punya **plateau** — jendela gerak singkat lalu nilai
  ditahan, idealnya ≥60% perioda diam. Loop `from..to` dengan `alternate`
  diubah menjadi satu siklus penuh berplateau sehingga `alternate` bisa dilepas.
  `cost.py` menghitung `aktif/frame`, `sapuan/frame` (jumlah elemen × bbox ×
  bagian perioda yang berubah), loop paint, deklarasi yang tertutup kelas lain,
  dan kelas loop yang tidak dipakai markup; keempat yang terakhir wajib nol.
- **Satu elemen cuma bisa punya satu `animation` aktif.** Dua kelas pada elemen
  yang sama yang sama-sama mendeklarasikannya berarti yang declare lebih awal
  mati tanpa suara — di suite ini `rect.band.glow.march1` sebenarnya hanya
  menjalankan `march` dan `glow` tidak pernah jalan. `cost.py` melaporkan
  kejadian ini sebagai `MATI`, dan pemangkas CSS harus memakainya sebagai
  temuan, bukan membiarkannya.
- **Animasi pada `<g>` menyeret bbox seluruh subtree.** `geo.walk()` hanya
  mengembalikan daun (text, rect, circle, ellipse, path, line), jadi alat ukur
  yang memakai `walk` saja akan selalu melaporkan grup beranimasi lebih murah
  daripada kenyataannya; `<g class="rule paper">` yang opacity-nya dianimasikan
  itu sapuannya 30,8% kanvas. `cost.py` menelusuri pohon sendiri dan memakai
  bbox gabungan subtree.
- **Pemangkas CSS wajib satu borongan dan diperiksa tiga arah.** Menghapus
  sambil menghitung ulang offset pernah berujung `<style>` kosong. Susun
  kembali CSS dari potongan yang disimpan, lalu tegaskan: hasil tidak kosong,
  setiap kelas yang masih dipakai markup punya aturannya, setiap nama keyframe
  yang masih dirujuk `animation` (di CSS maupun `style=""` markup) masih ada.
- `geo.py` punya dua pembacaan path: `path_points()` hemat untuk bbox (titik
  kontrol, kurva dan busur dianggap) dan `polyline()` yang men-sampling kurva
  Kubik/Quadrik dan mengonversi busur `A` ke parameter pusat. `path_points()`
  **tidak** menambahkan titik dari `H`/`V` dan membaca busur sebagai pasangan
  koordinat, jadi lintasan orthogonal maupun lingkaran terukur sempit:
  `M0,-34 A34,34 0 1 1 -0.06,-34` hanya memberi bbox x −34..0 dengan
  `path_points()`, benar −34..34 dengan `polyline()`. Untuk pengukuran gerak dan
  penggambar ulang lintasan selalu pakai `polyline()`.
- **Satu nama keyframes menanggung bbox semua pemakainya.** `cost.py`
  mengalikan *jumlah elemen × bbox terbesar × bagian perioda yang berubah*, jadi
  satu halo `r=68` yang ber-glows membuat 13 lingkaran kecil lain ikut dihitung
  selebar halo. Solusinya bukan menghapus loop: salin blok keyframes-nya dengan
  nama lain (`glow` → `glowL`, `glowL2`, `glowL3`), pindahkan elemen besar ke
  nama baru itu, ritmenya tetap identik. Di hero ini menurunkan sapuan dari
  23,6% ke 11,0% kanvas tanpa menghapus satu animasi pun.
- **Kanvas pendek membuat bidang geser jadi mahal.** Pita kilau selebar kolom
  (400×16) hanya 9% dari kanvas setinggi 470, tapi 30% dari divider setinggi 48
  — begitu tinggi lembar dipangkas, pita gesernya harus ikut dipersempit
  (120×16) supaya glint tetap melintasi garis dan `sapuan/frame` turun ke 5,0%.
- **`transform` pada elemen beranimasi ditimpa keyframenya.** Menempelkan
  `transform="translate(...)"` pada `<g class="breath2">` tidak menggeser apa pun
  di peramban: keyframe yang sama-sama menulis `transform` menang. Untuk
  memindahkan glif, bungkus elemennya dengan `<g transform>` baru (tanpa kelas —
  guard menuntut setiap kelas markup punya aturan CSS) lalu biarkan animasi
  anaknya hidup di dalam pembungkus itu.
- **Audit hijau bukan lembar yang rapi.** Suite ini pernah mencapai `rapi 0` +
  `audit2 0` sambil menghasilkan angka langkah yang nyetak di atas judul kartu
  seberangnya dan enam kapsul teknologi yang kosong. Setiap lembar harus
  **dibuka PNG-nya**; `ink.py` dan bbox dump hanya bukti tambahan. Aturan yang
  ditemukan dari membaca render: teks yang dicocokkan ke wadah harus
  nearest-neighbour dan sekali pakai (satu wadah satu label, himpunan `dipakai`),
  dan label yang dipindah ke kapsul harus dipulangkan ke kapsul di kartunya
  sendiri, bukan ke kapsul terdekat secara global.
- **Daftar `prefers-reduced-motion` harus menyebut semua kelas ber-animasi,
  dengan titik.** Guard memeriksa ini, dan `animation:ride1 …` pada elemen
  baru yang lupa didaftarkan berarti pengguna reduced-motion tetap mendapat
  gerakan.
- Alat audit tinggal di repo, `../tools/` — `geo.py` (scanner path dan metrik
  teks yang benar), `audit2.py` (tabrakan teks-kartu-graf dan cakupan),
  `stab2.py` (sapuan keluar viewBox atau keluar clip, termasuk `animation`
  inline pada atribut `style`), `derive.py` (turunan terang plus paritas),
  `ink.py` (kerapatan tinta dan baris/kolom mati dari PNG), `cost.py` (beban
  gerak per lembar), `rapi.py` (kerapian:Margin/tepi/baris/kosong/tumpah),
  `tata.py` (normalisasi token: satu skala tipografi, satu grid, rx legal,
  tinggi kanvas), dan `oles.py` (pengelasan akhir per lembar — teks yang pulang
  ke wadannya, kapsul yang diisi, glif yang dipindah ke kartunya sendiri).
  Urutan bake yang reproduktif: `tata.py --terapkan` → `oles.py` → `oles.py flow`
  dua kali (sapuan pertama mendaratkan titik pada baseline 2, sapuan kedua
  baru memenuhi x ≡ y mod 2) → keenam alat audit. Yang tetap di `tools/preview/` (PNG hasil render, tidak
  ikut commit).


Alur kerja render-check — plan, draw, animate, render, repair. Render semua
varian ke `/tmp/readme-design-refs/_svg-preview/` di backdrop transparan,
gelap, dan terang pada lebar 960 dan 360, periksa secara visual, lalu
perbaiki tabrakan, garis menembus node, margin sempit, atau kontras lemah
sampai bersih. Renderer yang terbukti bekerja di sandbox ini — `@resvg/resvg-js`
lewat npm. `cairosvg` gagal karena `libcairo` tidak ada, dan tidak ada
rsvg-convert, inkscape, atau chromium.

## 5. Larangan teks README

Dilarang calque penerjemah dan connectors birokrasi — `yang mana`, `di mana`
sebagai kata ganti relatif, `hal ini memungkinkan`, `selanjutnya, perlu
dicatat bahwa`, `secara keseluruhan`, `tidak hanya itu`, `dengan demikian`,
`merupakan sebuah solusi`, `terobosan`, `transformasi digital`, `sinergi
antar-pemangku kepentingan`, inflasi kopula (`berfungsi sebagai` untuk
`adalah`), dan pola butir daftar tebal-lalu-titik-dua.

Dilarang cliché gombal — `di era digital yang serba cepat`, `lautan kode`,
`samudra kode`, `bintang penuntun di kegelapan`, `simfoni sempurna`,
`pengalaman tanpa batas`, `pelukan hangat teknologi`, `bukan sekadar ...
melainkan`, `perjalanan panjang yang penuh makna`, `dibangun dengan penuh
cinta dan dedikasi`, `tempat di mana teknologi bertemu seni`, `setia menemani
setiap langkahmu`, `kami dengan bangga`, rima dipaksa, `!!!`, melodrama
template.

Dilarang buzzword Inggris — blazingly fast, seamless, revolutionary,
cutting-edge, modern, sleek, premium, next-gen, effortless, game-changing,
robust, powerful, delve, tapestry.

Dilarang visual slop — screenshot, GIF, video, mockup perangkat, placeholder
"coming soon", badge wall, hit counter atau star counter, `readme-typing-svg`,
banner gelombang `capsule-render`, gradien ungu-pink atau neon-cyan untuk promosi, matrix
rain, emoji dekoratif (target 0), glow terminal, emoji memantul, bayangan
berat, dan diagram generik tanpa motif folio. Yang dilarang di sini adalah
gradien promosi dan neon, bukan hue cluster pastel yang membawa makna
keanggotaan, lihat §1.3. Bedanya, yang pertama menghias, yang kedua menjelaskan.

Dilarang nada lama yang sudah dicabut — surat nokturnal, "lenyap tanpa
nama", "saling menyapa di rak", "pelan-pelan", "selamat begadang" yang melankolis,
dan segala bentuk puisisme yang membuat instruksi jadi kabur. Ganti dengan
ceplas-ceplos yang tetap faktual.

Dilarang juga suasana dan kiasan yang disisipkan lewat slang — kalimat
pembuka yang cuma mengatur pemandangan ("jam dua pagi", "di ujung hari"), alat
yang bicara seperti orang ("dia jagain data", "keputusan dicatat namanya", "kartu
memegang glif"), penutup yang mau terdengar bijak ("sitasi akhirnya bisa saling
nyapa", "yang sudah dicentang masih ada besok pagi"), dan perbandingan berbalut
"kayak/kek/ibarat". Semua itu harus dibongkar jadi kalimat fakta, bukan dihias
ulang dengan kata gaul. Ganti `awak` (ambigu, bisa saya atau kamu), kurangi
keberadaan `kau`, dan jangan pakai partikel yang sama dua kali dalam satu
paragraf.

Dilarang kasar yang kelewatan — makian berat, vulgar, rasisme, SARA, hinaan
fisik atau personal, pelecehan, ujaran kebencian, termasuk yang dibungkus
candaan. Dilarang pula menabur slang sampai jadi parodi, dan dilarang
memasukkan slang ke blok perintah, tabel, angka, atau teks legal.

Dilarang struktur tulis di zona suara: konjungsi birokrasi (`sehingga`, `namun`,
`serta`, `yakni`, `yaitu`, `apabila`, `bahwa`, `telah`, `dapat`, `selain itu`,
`dengan demikian`, `perlu diingat`, `hal tersebut`), kata tulis yang punya padanan
Medan (`jika`/`kalok`, `agar`/`biar`, `hanya`/`cuma`, `sangat`/`kali`,
`melalui`/`lewat`, `menyebabkan`/`bikin`, `terdapat`/`ada`), paragraf yang
panjang kalimatnya seragam, dan bullet yang kerangkanya identik bertiga. Minimal
satu fragmen pendek atau inversi per seksi suara. Lihat §1.5.

Maksimal 5 badge `flat-square`. Maksimal 1 sampai 2 GitHub Alerts yang earned,
dan keduanya harus berisi disclaimer nyata, bukan hiasan. Em-dash nol di
prosa. Rubrik 6 dimensi (×10) — wajib lulus, lihat §6 langkah 7.

## 6. Alur kerja dan validasi

1. Nilai pemicu di §2, tulis `README: Updated (...)` atau `README: N/A (...)`.
2. Verifikasi ulang setiap klaim yang disentuh memakai tabel §3 pada commit
   ini. Angka dari ingatan dihitung sebagai kegagalan.
3. Gambar SVG lebih dulu bila bentuk berubah, baru README. Jangan menyunting
   berkas yang sama secara paralel.
4. Validasi SVG — XML well-formed, maksimal 81.920 byte, maksimal 12 hex dan
   semuanya dari palet §1.3, tepat satu `<style>`, `@keyframes` wajib diikuti
   `prefers-reduced-motion`, `transform-box: fill-box` pada setiap selektor
   yang men-scale atau men-rotate, nol `<script>`, `<animate`,
   `foreignObject`, atribut `on*=`, dan referensi eksternal, setiap kelas
   markup punya aturan CSS, setiap `url(#id)` resolve di berkas yang sama,
   node `.box` maksimal 12, konektor maksimal 16, `viewBox` plus `width` plus
   `height` plus `role="img"` plus `<title>` plus `<desc>` lengkap, salinan
   SVG bebas `aku` dan bebas titik dua, setiap `animation-delay` bersatuan,
   dan setiap kartu ber-hue masih punya permukaan. Untuk semua lembar selain `divider`
   berlaku juga batas geometri §4, lebar `viewBox` maksimal 560 dan rasio
   maksimal 1,45.
5. Turunkan berkas terang dari berkas gelap lewat peta hue §1.3, jangan disunting
   tangan, lalu buktikan paritas struktur dan `light == peta(dark)` byte per byte.
6. Tabrak-cek geometri — jalankan `python3
   .agents/skills/repo-readme/tools/audit2.py`, estimator lebar (0,63 em sans,
   0,60 em mono, DejaVu Sans) terhadap viewBox, kartu tetangga, dan graf, lalu
   `stab2.py` untuk sapuan gerak dan `ink.py` untuk kerapatan tinta setelah
   render. Nol temuan dan tinta di atas 40% sebelum commit, dan setiap alat
   yang melaporkan nol dibuktikan lebih dulu dengan tes negatif.
7. Render-check — render `@resvg/resvg-js` keempat belas berkas pada 960
   dan 390 px, backdrop gelap, terang, transparan, lalu inspeksi visual
   dan repair sampai bersih. Kalau renderer tidak tersedia, nyatakan apa adanya,
   jangan klaim sudah dilihat.
8. Validasi README — ukuran dokumen minimal 6.000 byte, seluruh empat belas aset
   suite dirujuk, judul `##` minimal 6, `<details>` minimal 2, `<p
   align="center">` berada di paling atas, dan setiap atribut `width` pada
   `<img>` sama dengan lebar `viewBox` berkas yang dirujuk.
9. Validasi README — tiap `<picture>` punya sumber dark, sumber light, dan
   `<img>` fallback, badge maksimal 5, fragmen `#gh-*-mode-only` absen,
   embed `.mp4/.mov/.webm/.gif` absen, raster `.png/.jpg/.jpeg/.webp` absen,
   emoji dekoratif absen, daftar larangan §5 absen, semua tautan relatif dan
   anchor hidup.
10. Rubrik 6 dimensi, skor dilaporkan apa adanya.

   | Dimensi | Inti pertanyaan |
   | --- | --- |
   | Nyawa tongkrongan | suara Medan yang hidup dan earned, nol gombal, nol makian |
   | Keterikatan konteks proyek | gagal swap-test berarti gagal dimensi |
   | Kewajaran non-formal Indonesia | nol kalke, nol `aku`, nol titik dua prosa, slang terasa asli bukan tempelan |
   | Kejelasan teknis dan kejujuran | claim ledger 100% terverifikasi |
   | Kualitas gerak dan seni SVG | grammar bersetara, transform-box, parity light/dark, hasil render-check |
   | Keunikan dan variasi identitas | tidak terasa kloningan repo lain |

   Target 50/60, wajib di atas 46/60, di bawah 46 wajib revisi.
11. Register cakapan — jalankan `python3
    .agents/skills/repo-readme/tools/gaya.py --svg`. Zona suara wajib skor
    register >= 0.60 dan `TOTAL TEMUAN GAYA 0`. Yang dihitung sekarang penanda
    dialek Medan, bukan slang Jakarta, dan tiap blok prosa tanpa satu pun
    penanda dialek dianggap temuan. Skor tinggi tapi temuan banyak artinya
    paragraf atau bullet masih seragam; rombak susunannya, jangan cuma ditukar
    katanya. Pembuka README harus sapaan, bukan perkenalan produk.
12. Uji baca-keras — baca tiap paragraf dengan suara seperti ngobrol di
    warkop jam dua pagi. Bila ada kalimat yang terasa dipaksakan, kaku, hasil
    terjemahan, bahasa AI yang sok gaul, atau bikin orang salah baca perintah,
    tulis ulang. Cek juga dua arah, gaya jangan sampai mengaburkan fakta.
13. Commit hanya path yang diizinkan — `README.md`, `.github/assets/*.svg`,
    skill ini beserta `tools/`-nya, pointer `AGENTS.md`,
    `.github/workflows/readme-guard.yml`.


## 7. Anti-pattern yang harus ditolak

- README menyusut jadi stub atau ditimpa versi lama tanpa menyentuh suite, dan
  `width` `<img>` dilebarkan melebihi `viewBox` aset. Guard menolaknya sebagai
  kegagalan keras, karena repo ini dikembangkan beberapa agen sekaligus dan
  suite adalah milik guard, bukan milik satu sesi.
- Screenshot, GIF demo, video, mockup perangkat, placeholder coming soon.
- Badge wall 10 ke atas, hit counter, typing effect, banner gelombang, gradien
  ungu-pink atau neon, matrix rain, emoji memantul, glow terminal.
- Diagram generik tanpa motif folio, node lebih dari 9, warna lebih dari 5,
  teks yang lebarnya belum diverifikasi dengan font lebar, canvas diagram
  760 unit yang membuat label ponsel jatuh di bawah 6px.
- Klaim format atau fitur tanpa membaca kode dispatch-nya, angka dari
  ingatan, benchmark yang tidak ada di `docs/benchmarks/`.
- Prosa formal birokratis yang membunuh suara, atau puisi yang mengaburkan
  perintah, angka, dan legal.
- Mengembalikan narrator `aku` dengan alasan "suara flagship lama". Sudah
  dicabut oleh pemilik produk dan tidak boleh dipulihkan diam-diam.
- Mengembalikan nada sastra/melankolis ("surat nokturnal", "lenyap tanpa nama",
  "dibaca pelan-pelan") dengan alasan itu identitas lama. v3.1 menggantinya
  dengan gaya tongkrongan Medan, dan penggantian itu perintah pemilik produk.
- Menabur slang Medan sampai tidak ada kalimat yang tersisa bermakna, atau
  memakai makian, SARA, dan hinaan personal biar terdengar "keras".
- Menyisipkan gaya ke blok perintah, tabel spesifikasi, atau teks legal,
  sehingga salin-tempel atau klaim lisensinya jadi tidak presisi.
- Menambah titik dua prosa "karena cuma label singkat". Label ditulis ulang
  jadi kalimat atau jadi tabel.
