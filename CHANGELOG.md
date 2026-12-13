# Changelog

## v2.0.7

### Unduhan Video (`yt-dlp`)
- **Prioritas HLS `m3u8_native` untuk Video & Audio:** Menambahkan `proto:m3u8_native` pada urutan sort `-S` (`res,fps,proto:m3u8_native,ext:mp4:m4a,vcodec:h264,acodec:aac`) agar `yt-dlp` memprioritaskan stream HLS terfragmentasi untuk video 1080p H.264 maupun audio AAC, sehingga 8 koneksi paralel (`-N 8`) aktif penuh dan menghindari throttling CDN YouTube pada stream `https` tunggal (tetap fallback otomatis ke `https` jika situs/video tidak memiliki HLS).

## v2.0.6

### Tampilan & Ikon Baru (Arc Studio)
- **Redesign UI Arc Studio:** Tata letak *floating frame* modern untuk tema Dark & Light, sidebar dengan kategori lengkap (termasuk **Images**), *Live Speed* sparkline, kartu unduhan dengan area klik yang presisi, serta kontras teks aksen dan dukungan RTL yang dirapikan.
- **Ikon Aplikasi Asli & Bendera Negara:** Ekstraksi ikon aplikasi/berkas asli Windows (`SHGetFileInfoW`) dengan *squircle tile* dan cache aman (memperbarui ikon `.exe`/`.msi` begitu unduhan selesai), ikon kategori/pengaturan baru, serta 66 bendera negara vektor pada dialog **Pilih bahasa**.

### Unduhan Video, Ekstensi & Keamanan
- **Perbaikan `yt-dlp` (Kecepatan, Kualitas 1080p+, Nama File):** Menghapus `--http-chunk-size 10M` dan menambahkan `-N 8` untuk kecepatan multi-fragmen penuh, memperbaiki prioritas sort `-S "res,fps,..."` agar pilihan 1080p tidak jatuh ke 360p, memotong titik berlebih di akhir stem nama file Windows, serta mencegah `[Errno 32] Broken pipe` lewat batas ukuran output & `--extractor-args youtube:skip=translated_subs`.
- **Stabilitas Engine, Ekstensi & Keamanan:** Memperketat guard SSRF IPv6 & dual-record DNS dengan timeout resolusi 5 detik, instalasi atomik `ffmpeg`/`deno`, pembatalan `204` ekstensi tanpa fallback browser, optimasi `MutationObserver`, fallback `python3` ZIP di Linux saat `unzip` tidak tersedia, serta pembersihan paket MSIX Microsoft Store.

## v2.0.5

### Perbaikan Keamanan & Mesin Unduhan
- **Proteksi SSRF Berbasis Resolusi DNS:** Menambahkan `SafeDnsResolver` (`reqwest::dns::Resolve`) pada klien HTTP inti untuk menyaring IP hasil DNS sebelum koneksi dibuka (memblokir metadata/link-local/reserved serta IP privat/loopback dari domain publik / DNS rebinding).
- **Verifikasi Ed25519 & Hardening Updater/Tools:** Menambahkan dukungan verifikasi tanda tangan kriptografis Ed25519 (`SHA256SUMS.txt.sig`) lintas OS di `updater.rs` & `release.yml`, mengubah cek Authenticode Windows menjadi *fail-closed*, membatasi pembacaan respons HTTP secara streaming, menambahkan flag hardening `tar` (`--no-same-owner`, `--no-same-permissions`, `--force-local`), dan membatasi sidecar `payload.bin` hanya untuk bundle macOS `.app/Contents/MacOS`.
- **Stabilitas Core Engine & SQLite:** Memperbaiki rekursi tak terbatas `finalize_temp`/`finalize_copy_new` di filesystem Unix tanpa hard-link, memaksa verifikasi prefix saat resume memakai Weak ETag (`W/"..."`), memisahkan timeout header probe agar tidak memutus streaming body, memperbaiki *lost wakeup* dan *phantom debt* pada `RateLimiter`, mencegah `truncate_file_name` menghasilkan `"."`/`".."`, mengganti transaksi SQLite read-then-write menjadi `IMMEDIATE`, memperbaiki `auto_resume` saat aplikasi ditutup normal, menyalurkan `proxy_url` ke VirusTotal scan, dan mencegah `unzip` Linux hang pada ZIP terenkripsi.

### Ekstensi Browser & Pembaruan UI
- **Perbaikan Kritis Ekstensi (`LajuFile Capture`):** Memperbaiki halaman **Options** agar penyimpanan pengaturan tidak gagal (`save(event)`), memperbaiki Alt+Click bypass pada link redirect, menambahkan fallback aturan desktop ke `chrome.storage.local` saat `/rules` timeout, memastikan unduhan browser dilanjutkan saat `onDeterminingFilename` error, dan membungkus `sendMessage` di panel video dengan `try/catch`.
- **Pembaruan Tampilan Desktop:** Palet warna Light & Dark yang lebih modern, header brand & badge pill pada sidebar, strip ringkas metrik (*items*, *active*, *speed*, *completed*), toast baru, serta ilustrasi *empty-state* baru; perbaikan seleksi toolbar terhadap item terfilter, input spasi pada Save Location, shortcut `Escape`, validasi proxy saat impor backup, clipboard monitor, serta profil font RTL untuk bahasa Uyghur (`ug`).

## v2.0.4

### Keamanan & Hardening
- **Verifikasi Authenticode & Batas Unduhan:** `updater.rs` memverifikasi kecocokan thumbprint sertifikat Authenticode saat pembaruan mandiri dari biner bertanda tangan, serta membatasi ukuran unduhan installer/tool (512 MiB) dan pembacaan respons API (`smart_sources`, `huggingface`, VirusTotal).
- **Perlindungan SSRF, Downgrade & Ekstraksi:** Memblokir redirect downgrade `https` → `http`, memvalidasi URL pada request awal (`probe`, `download_single`, `download_segmented`), memblokir `::ffff:127.0.0.1` pada guard bridge lokal, mencegah kebocoran `x-apikey` VirusTotal lewat redirect, serta memperketat validasi segmen API, `parse_payload`, dan `extract` (`--force-local` di Linux tanpa `.trim()`).
- **Keamanan Ekstensi & Website:** Ekstensi memblokir rentang loopback lengkap (`127.0.0.0/8`, `::1`, `0.0.0.0`, `*.localhost`, `::ffff:127.*`) dan menonaktifkan cookie pada `direct-video-download` lintas situs; `site/Dockerfile` tidak lagi menyalin `Dockerfile`/`Caddyfile` ke `/srv` dan `site/Caddyfile` menambahkan HTTP security headers.

### Stabilitas Mesin, UI & Packaging
- **Mesin Unduhan & SQLite:** Memperbaiki race condition `on_split` saat dynamic splitting, validasi resume `prefix_matches` ketika segmen 0 belum berprogres, penolakan weak ETag pada `If-Range`, pengembalian token `RateLimiter` saat `set_kbps(0)`/pembatalan, perlindungan `settings.json` saat gagal unseal, migrasi SQLite `IMMEDIATE` (`v4` dengan index `url` & `queue_order`), dan `finalize_copy_new` atomik.
- **UI Non-Blocking & Performa Ekstensi:** Memindahkan instalasi/uninstall `lajufile-setup`, enumerasi folder picker (`GetLogicalDrives` + background thread), dan `sync_autostart` dari thread UI; menghapus `querySelectorAll("*")` pada scroll di `content.js`; serta menyimpan bypass MV3 di `chrome.storage.session`.
- **Pipeline Rilis & MSIX:** Memperbaiki urutan penandatanganan MSIX di `release.yml` sebelum pembersihan PFX, menambahkan timestamping + `signtool verify`, dan menyamakan penamaan installer Windows.

## v2.0.3

### Ekstensi Browser & Penangkapan Universal
- **Auto-Capture Semua Tipe File:** Filter ekstensi browser & desktop default dikosongkan (`""` serta migrasi otomatis dari daftar default lama) agar seluruh unduhan HTTP/HTTPS (termasuk `.png`, `.jpg`, `.md`, dan berkas tanpa ekstensi) tertangkap ke LajuFile, disertai kenaikan timeout probe lokal ke 10 detik dan konteks menu klik kanan lebih luas (`link`, `image`, `video`, `audio`).
- **Tombol Video Mengambang Universal:** Menambahkan tombol mengambang *"Download with LajuFile"* di pojok kanan atas pemutar video di berbagai situs (YouTube Watch/Shorts, TikTok, Instagram, X/Twitter, Facebook, embed, stream HLS/DASH, dan HTML5 `<video>`) lengkap dengan penerusan `--referer` tervalidasi untuk `yt-dlp`.
- **Bulk Gallery / Page Asset Grabber:** Tab pemindaian aset pada popup ekstensi (`sniff-page-assets`) untuk mengumpulkan gambar beserta resolusinya, dokumen, dan arsip lalu memasukkannya ke antrean secara massal.

### Fitur Desktop, Sumber Pintar, Keamanan & CLI
- **GitHub Releases & Civitai Smart Downloader:** *Add Download* kini mendeteksi halaman GitHub Releases (`/releases`, `/releases/tag/...`, `/releases/latest`) dan model Civitai (`civitai.com/models/...`) di samping HuggingFace, lengkap dengan ranking aset OS/arsitektur, parsing checksum `.sha256`/`SHA256SUMS`, serta `civitai_token` terenkripsi.
- **Kategori `Images` & Per-Domain Folder Routing:** Kategori baru **Images** plus aturan direktori simpan khusus per domain/subdomain.
- **Mode Video Ekstra & Smart Link Refresh:** Pilihan konversi audio **MP3**, unduh subtitle saja (`.srt`), pemotongan bagian clip (`--download-sections`), serta **Smart Link Refresh** untuk memperbarui URL & header kedaluwarsa tanpa menghapus progres segmen yang sudah terunduh.
- **Auto-Throttle Mode Gaming / Meeting:** Mendeteksi aplikasi *fullscreen* / *presentation* Windows (`SHQueryUserNotificationState`) dan otomatis membatasi kecepatan global sesuai `auto_throttle_kbps` (default `512` KB/s).
- **Auto-Scan Keamanan:** Pemindaian otomatis berkas executable/installer selesai melalui Windows Defender (`MpCmdRun.exe`) serta lookup hash SHA-256 opsional via API VirusTotal.
- **Statistik Unduhan, Backup Pengaturan & Floating Mini Widget:** Dialog **Statistics & Backup** (rekam kecepatan puncak, ringkasan 7/30 hari, kategori, serta ekspor/impor JSON tanpa rahasia/token) dan jendela mini *always-on-top* dengan tombol buka cepat serta *drag-and-drop* berkas `.url`/`.txt`/`.ef2`/`.md`.
- **CLI Ringan:** Dukungan perintah `lajufile add <url> [--name] [--video] [--format] [--clip]` dan `lajufile status`.

## v2.0.1

### Integrasi Microsoft Edge Add-ons
- **Tautan Resmi Microsoft Edge Add-ons:** Wizard Ekstensi Browser, Settings, dan README kini mengarah langsung ke halaman resmi **LajuFile Capture** di Microsoft Edge Add-ons sehingga pengguna Microsoft Edge bisa memasang ekstensi 1 klik tanpa Developer Mode (termasuk meluncurkan Edge langsung ke halaman toko).

### Perbaikan Stabilitas, Keamanan & Ekstensi
- **Resume File Besar di Windows & Unix Non-Sparse:** `ensure_disk_space()` pada unduhan multi-segmen kini menghitung ruang yang sudah dialokasikan oleh file `.lajufile` yang ada (`allocated_file_bytes`), serta memeriksa keutuhan file sementara sebelum pengecekan ruang disk.
- **Pembatasan Ketat Token HuggingFace:** `is_huggingface_host()` kini mewajibkan skema `https://` sebelum melampirkan header `Authorization: Bearer`.
- **Retry Video `yt-dlp` yang Dapat Dilanjutkan:** Berhenti menghapus berkas `.part`/`.ytdl` saat `yt-dlp` gagal agar retry melanjutkan unduhan yang ada, serta otomatis me-reset progres ke `0` jika berkas `.part` tidak ditemukan (`video::has_parts`).
- **Hardening Auto-Extract Bebas Locale:** Pemindaian `tar -tvf` kini mengenali tanggal lokal Windows non-Inggris (`Agt`, `Okt`, `Dez`, `févr.`, format CJK, dsb.) dan gagal tertutup (*fail-closed*) bila ada ukuran file reguler yang gagal dibaca.
- **Aksi Selesai Antrean Lebih Aman:** `check_queue_complete()` menunda hitung mundur *Exit / Sleep / Shutdown* hingga seluruh URL probe (`in_flight_probes`) dan dialog simpan browser (`pending_captures`) selesai.
- **Web Page Grabber & Ekstensi:** `extract_links_from_html()` men-decode entitas `&amp;`/`&#38;`/`&#x26;` pada atribut `href` tautan bertanda tangan, dan `interceptor.js` berhenti mengirim nama `%20` mentah agar desktop menghormati `Content-Disposition` maupun dekode URL yang bersih.

## v2.0.0

### Stabilitas Mesin Unduhan & Concurrency
- **Perbaikan Resume Pasca Dynamic Splitting:** `validate_segments()` kini memvalidasi keunikan `idx` dan kesinambungan rentang `0..size` yang diurutkan berdasarkan `start`, sehingga resume setelah *work stealing* tidak lagi mengulang unduhan dari awal.
- **Sinkronisasi Work Stealing Tanpa Race Condition:** Mengganti pasangan atomik terpisah donor/thief dengan `Mutex<SegmentBounds { end, done, reserved }>` per segmen dan penyatuan jalur `flush_segment_buf`, menghilangkan risiko pemotongan *buffer* atau korupsi byte saat segmen dibelah di tengah pengunduhan.
- **Move File Aman Lintas Filesystem:** Menyatukan `Command::MoveFile` ke `move_file_no_overwrite` agar pemindahan berkas tidak pernah menimpa file tujuan secara diam-diam (termasuk lintas partisi).

### Keamanan & Proteksi Sistem
- **Enkripsi Kredensial `settings.json` at Rest:** `hf_token` dan `proxy_url` berkredensial kini dienkripsi otomatis pada disk dengan prefix `enc:v1:` (Windows DPAPI / `HMAC-SHA256` + `CTR` di Unix) lengkap dengan migrasi transparan dari konfigurasi lama.
- **Hardening Auto-Extract (*Fail-Closed* & Anti-Zip-Bomb):** Inspeksi `tar -tvf` dan `unzip -Z` kini *fail-closed*, memblokir seluruh mode entri selain file reguler/direktori (`-`/`d`), menambahkan batas jumlah entri (`50.000`), batas rasio dekompresi (`>100x` di atas `128 MiB`), pengecekan ruang disk sebelum ekstraksi, `LC_ALL=C`, serta menyembunyikan jendela konsol `tar` di Windows.
- **Dependensi Linux Tanpa GTK3 (`glib 0.18`):** Mengalihkan backend Linux `tray-icon` ke `ksni` (pure-Rust D-Bus *StatusNotifierItem*), menghapus 40 crate GTK3 lama termasuk `glib 0.18.5` (`GHSA-wrw7-89jp-8q8g` / `RUSTSEC-2024-0429`).

### Scheduler, Video, Platform & Ekstensi
- **Penegakan Scheduler & Aksi Selesai Antrean:** `pump_queue()` kini menghormati jendela jadwal aktif (`is_schedule_blocking()`), mengevaluasi jadwal langsung saat startup maupun perubahan pengaturan, dan menunda aksi **On Queue Complete** (*Exit/Sleep/Shutdown*) hingga seluruh verifikasi **SHA-256** dan **Auto-Extract** di latar belakang selesai (`in_flight_post_tasks`).
- **Batas Kecepatan Per-Item untuk Video:** `yt-dlp` kini menerapkan batas terketat antara batas global dan `speed_limit_kbps` per unduhan.
- **Platform Native Windows & Unix:** Mengganti `rundll32 powrprof.dll,SetSuspendState` dengan pemanggilan Win32 langsung `SetSuspendState(false, false, false)` (mencegah mode *hibernate* tak disengaja), menyembunyikan jendela konsol `shutdown`, dan mengganti subproses `date +%H:%M` di Unix dengan FFI libc `time` + `localtime_r`.
- **UI HuggingFace & Ekstensi Browser:** Otomatis mereset/memperbarui kolom `expected_sha256` saat mengganti file atau URL HuggingFace; memuat `common.js` sebelum `interceptor.js` (menghapus duplikasi helper), memfilter hanya klik primer tepercaya (`event.isTrusted && event.button === 0`), menangani `decodeURIComponent` secara aman serta balasan `sniff-page-media` pada iframe; menambahkan logo toko Edge `300×300` (`assets/icons/icon-300.png`) dan menyelaraskan panduan instalasi Firefox ke paket rilis `lajufile-extension-firefox.zip`.

## v1.0.9

### Fitur Baru
- **Dynamic Segment Splitting (Work Stealing):** Saat satu segmen unduhan selesai lebih cepat, worker secara otomatis membelah sisa rentang byte dari segmen lain yang masih berjalan (selama sisa `>= 1 MiB`) sehingga bandwidth tetap penuh hingga akhir unduhan tanpa bottleneck ekor (*tail latency*).
- **Scheduler & Aksi Selesai Antrean (*One-Shot*):** Menambahkan penjadwal jam aktif unduhan (*Start/Stop Hour*, termasuk jendela lintas tengah malam) serta aksi otomatis sekali jalan saat seluruh antrean selesai (**Keluar Aplikasi**, **Tidur / Sleep**, atau **Matikan Komputer / Shutdown** lintas Windows, macOS, dan Linux) lengkap dengan banner hitung mundur 10 detik dan tombol **Batalkan**.
- **Priority Queue & Batas Kecepatan Per-Item:** Mendukung **Pindahkan ke Atas Antrean** (*Move to Top*), **Paksa Mulai** (*Force Start* melewati batas konkurensi), dan batas kecepatan khusus per unduhan (`speed_limit_kbps`, migrasi skema SQLite `v3`) yang bekerja bersama pembatas kecepatan global.
- **Verifikasi SHA-256 Otomatis:** Kolom opsional **Expected SHA-256** pada dialog *Add Download* dan *Download File Info* yang otomatis mencocokkan hash berkas saat unduhan selesai dan menandai hasilnya di status & Properties.
- **AI Model Downloader (HuggingFace):** Menempel URL repositori HuggingFace (`https://huggingface.co/{owner}/{repo}`) di *Add Download* kini memuat daftar berkas model (termasuk bobot `.gguf`/`.safetensors`) lengkap dengan ukuran dan auto-isi checksum **SHA-256** (`lfs.oid`), serta dukungan **HuggingFace Access Token** bertopeng di Settings yang hanya dikirim ke host `*.huggingface.co`.
- **Multi-Site Media Sniffer:** Memperluas deteksi situs media di desktop dan ekstensi browser ke YouTube, Vimeo, Twitch, TikTok, X/Twitter, Dailymotion, SoundCloud, Bilibili, Reddit, Instagram, dan Facebook, ditambah deteksi stream `<video>`/`<audio>`/`.m3u8` langsung di popup ekstensi.
- **Ekstraksi Arsip Otomatis yang Aman (*Auto-Extract*):** Opsi **Auto-extract archives** di Settings untuk mengekstrak `.zip`, `.tar`, `.tar.gz`, dan `.tgz` secara otomatis ke folder bernama sama setelah selesai (dan lolos verifikasi SHA-256), dengan validasi pra-ekstraksi ketat terhadap *Zip-Slip* (*path traversal*) dan *symlink*.

### Keamanan, Stabilitas & Perbaikan
- **Streaming Langsung dari Probe `200 OK`:** `probe()` kini menyimpan *live stream* pada respons `200 OK` (dengan batas waktu segar 30 detik dan fallback GET baru bila kedaluwarsa), sehingga tautan *signed/one-time* dan file tanpa dukungan `Range` tidak lagi mengunduh dua kali atau gagal 403/410.
- **Keamanan & Validasi:** Penolakan absolut `file://` dan symlink escape pada arsip; SSRF *Web Page Grabber* menolak loopback/private/CGNAT di setiap hop; *self-updater* memverifikasi nama berkas aset secara ketat tanpa wildcard longgar; `deno` dan alat video memakai URL versi yang dipin dengan verifikasi **SHA-256** wajib; dan perbaikan race condition saat pause segmen di bawah beban CPU tinggi.
- **Ekstensi, CI & Struktur Kode:** Mengekstrak utilitas bersama ekstensi ke `extension/common.js` (termasuk dukungan packaging & pengujian `extension_sender.mjs`), memecah `app.rs` (`app/{mod,actions,helpers}`) dan `engine/mod.rs` (`engine/{mod,intake,actions,speed,ssrf,video,huggingface,extract}`) menjadi modul terfokus, serta memperbarui matriks runner Linux ARM64 (`ubuntu-24.04-arm`) dan macOS Intel (`macos-15-intel`) pada workflow rilis GitHub Actions.

## v1.0.8

### Optimasi Memori (RAM) & Efisiensi
- Memuat font sistem secara **on-demand sesuai aksara bahasa aktif** (`install_system_fonts_for_language`), tidak lagi memuat paksa puluhan MB font CJK/Korea/Indic (`msyh.ttc`, `malgun.ttf`, `Nirmala.ttf`, `Arial Unicode.ttf`) saat antarmuka memakai aksara Latin/Indonesia/Inggris, serta membebaskan font berat otomatis saat berganti bahasa.
- Menonaktifkan buffer OpenGL 3D yang tidak dipakai oleh UI 2D (`depth_buffer: 0`, `stencil_buffer: 0`, `multisampling: 0` di `eframe::NativeOptions`).
- Membatasi runtime `tokio` engine ke `worker_threads(2)`, `max_blocking_threads(4)`, dan `thread_stack_size(1 MiB)` (sebelumnya memakai jumlah inti CPU penuh).
- Membatasi cache SQLite (`PRAGMA cache_size = -512`, `journal_size_limit = 1 MiB`) dan pool koneksi idle HTTP (`pool_max_idle_per_host(4)`, `pool_idle_timeout(30s)`).
- Menambahkan `platform::trim_process_memory()` (Win32 `SetProcessWorkingSetSize`) yang dipanggil saat startup selesai, setelah unduhan selesai, saat berganti profil font, dan saat jendela disembunyikan ke System Tray (sekaligus melepas handle clipboard sementara).

### Keamanan & Dokumentasi
- Menambahkan kebijakan keamanan [SECURITY.md](SECURITY.md) (mengaktifkan tab **Security / Keamanan** di GitHub lengkap dengan tautan pelaporan kerentanan privat dan ringkasan area keamanan utama LajuFile).

## v1.0.7

### Keamanan & Integritas
- Memperketat proteksi SSRF pada Web Page Grabber menggunakan `RedirectPolicy::none()`, validasi DNS publik di setiap redirect (maks. 5 hop), dan IP pinning melalui `resolve_to_addrs`.
- Mengganti unduhan alat video berbasis subproses `curl` menjadi `reqwest` HTTPS-only (memblokir downgrade ke HTTP pada redirect), mendukung proxy aplikasi, membersihkan temp file secara RAII, dan mewajibkan verifikasi **SHA-256** di semua OS termasuk `ffmpeg` macOS (`ffmpeg.martin-riedl.de`).
- Membatasi izin direktori data di Unix (`0o700`), penulisan atomik `settings.json` berizin `0o600`, dan pembuatan `.cookie.key` secara atomik (`create_new`, `0o600`) tanpa menimpa kunci lama saat gagal baca/korup.
- Menjadikan auto-updater sadar arsitektur CPU (`x64` vs `arm64`), mendukung proxy pengaturan, dan menempatkan staging installer di direktori privat `data_dir/updates`.
- Memperbaiki uninstaller agar non-rekursif (tidak menghapus berkas pengguna lain di folder instalasi bersama) dan memperbaiki resolusi root bundle macOS (`infer_uninstall_dir`).

### Mesin Unduhan, Video & Platform
- Memperbaiki *infinite loop* saat deduplikasi nama file panjang (~180 karakter) atau direktori dalam dengan menyisipkan sufiks ` ({n})` sebelum pemotongan `stem`, serta membatasi percobaan `reserve_download_paths`.
- Menghindari retry-sleep pada error HTTP/disk permanen (mis. 404/403) pada unduhan tersegmentasi dan memastikan ukuran akhir unduhan *chunked* tersimpan ke database.
- Mengaktifkan routing **Category Folders** untuk unduhan default (termasuk ekstensi baru `.dmg`, `.deb`, `.rpm`, `.apk`, `.appimage`, `.tgz`), pengecekan duplikat di `insert_video`, serta `Command::Redownload` yang mempertahankan cookie terenkripsi.
- Meneruskan `--proxy`, `--limit-rate`, escaping `%%` pada template `-o`, dan pemisah `--` ke `yt-dlp`; menunggu thread `stdout`/`stderr` sebelum membaca pesan error, memverifikasi/mendeteksi ekstensi hasil akhir video, serta menjaga file `.part`/`.ytdl` saat Pause/Shutdown.
- Mengemas payload macOS ke sidecar `Contents/Resources/payload.bin` (`--payload-only`) agar tidak bentrok dengan `codesign`, melewati `package.ps1` saat packing, dan menambahkan single-instance `flock` serta anti-sleep (`caffeinate` / `systemd-inhibit`) untuk Unix.
- Memperbaiki duplikasi simbol Unix `acquire_unix_lock` (`E0428`) pada Linux/macOS serta menambahkan *graceful shutdown* untuk installer melalui endpoint bridge lokal terautentikasi `POST /shutdown` (menolak header `Origin` browser) sebelum *fallback* `taskkill`/`pkill`.
- Menambahkan cache *snapshot* in-memory pada `EngineState` dengan *overlay* `pending_segments` agar `publish()` tidak melakukan pemindaian SQLite penuh berulang kali pada setiap tick.
- Menstabilkan kecepatan unduhan dan grafik speed: mengganti perhitungan speed ke *sliding window* 4 detik (`SpeedTracker`) dengan *grace period* 3 detik dan *cooldown* decay 1 detik, menghindari penulisan SQLite `set_video_size` berulang pada setiap baris progres video, mengaktifkan `PRAGMA synchronous=NORMAL` pada WAL, menambahkan `PYTHONUNBUFFERED=1`, serta menyetel argumen `yt-dlp` (`-N 4`, `--buffer-size 64K`, `--progress-delta 0.25`).

### UI, Efisiensi, Ekstensi & Metadata
- Mengurangi penggunaan CPU saat idle (`recv_timeout(500ms)` di engine, repaint UI adaptif `1000ms`, reuse handle `Clipboard`, dan cache drive `roots()` di Folder Picker).
- Menyinkronkan nama file hasil probe `Content-Disposition` ke dialog *Download File Info* (bila belum diedit pengguna) dan menutup dialog stale bila request ekstensi timeout, serta merapikan badge bahasa *Built-in*/*RTL*, reset kualitas YouTube saat URL diubah, dan batas 512 KiB impor `.txt` Batch.
- Ekstensi browser kini membaca `remoteCapturedExtensions` dari `/rules` bila filter ekstensi lokal kosong, menangkap unduhan Firefox langsung tanpa delay 1,5 detik pada `onCreated`, merapikan menu YouTube agar responsif, serta memperbarui `README.md` dan `rust-toolchain.toml`.
- Memecah modul `engine`, `ui/dialogs`, dan `ui/main_window` menjadi sub-modul terfokus (`engine/{mod,ssrf,video}`, `ui/dialogs/{mod,settings,browser_lang,transfers,batch_update}`, `ui/main_window/{mod,chrome,table}`).

## v1.0.6

### Perbaikan
- Memastikan working directory aplikasi desktop tidak tertahan di folder sistem Windows yang terproteksi (`C:\Windows\System32` / `Program Files`) saat dijalankan lewat Windows Startup (`autostart`), shortcut shell, atau installer `--relaunch`.
- Menetapkan `.current_dir(...)` eksplisit yang dapat ditulis untuk proses anak `yt-dlp` (`spawn_video` ke folder simpan `save_path.parent()` / `%TEMP%`, dan `ytdlp_listing` ke `%TEMP%`) guna mencegah error `Permission denied: 'C:\Windows\system32\tmp*.tmp'`.
- Memperbaiki kegagalan `os error 32` saat auto-update / install menimpa biner yang sedang berjalan di Windows (`stop_running_lajufile` menunggu proses keluar penuh dengan fallback `/F` dan retry lock `ERROR_SHARING_VIOLATION`).

## v1.0.5

### Keamanan & Hardening
- Mengaktifkan MSVC **Control Flow Guard** (`/guard:cf`, `-C control-flow-guard=yes`), optimasi release `lto = "thin"`, `strip = "debuginfo"`, dan `/DEBUG:NONE` untuk menghilangkan path `.pdb` dari biner rilis.
- Self-updater kini memverifikasi integritas installer secara fail-closed melalui manifes `SHA256SUMS.txt` dari GitHub Releases serta validasi payload PE di Windows, plus dukungan Authenticode signing & verifikasi `signtool` pada pipeline rilis.
- Parser payload installer kini mendukung tabel sertifikat Authenticode (`IMAGE_DIRECTORY_ENTRY_SECURITY`) beserta alignment padding 0–7 byte dan membersihkan header sertifikat warisan agar `uninstall.exe` tetap valid.
- Pertahanan extension MV3: validasi ketat `sender.id`, halaman internal ekstensi, top-frame YouTube, URL HTTP/HTTPS, batas cache, dan sanitasi ukuran media; local HTTP bridge menambahkan middleware penolak DNS rebinding (`Host` loopback tunggal ketat) dan CORS khusus origin ekstensi.
- Verifikasi **SHA-256** otomatis saat mengunduh alat video (`yt-dlp` via `SHA2-256SUMS`, `deno` via `.sha256sum`, `ffmpeg` Windows via `gyan.dev` `.sha256` & Linux via `yt-dlp/FFmpeg-Builds` `checksums.sha256`).
- Enkripsi cookie di macOS/Linux ditingkatkan ke skema terautentikasi `HMAC-SHA256` + `SHA-256 CTR` (Windows tetap menggunakan DPAPI).

### Mesin Unduhan, Audio/Video, & UI
- Perbaikan finalisasi file lintas sistem berkas (**exFAT / FAT32 / NTFS**) menggunakan `MoveFileExW` tanpa overwrite di Windows dan fallback `create_new` copy yang aman.
- Cek kapasitas bebas disk (`GetDiskFreeSpaceExW` / `df`) sebelum alokasi segmen maupun unduhan file.
- Retry otomatis dengan jeda `[2s, 5s, 10s]` untuk kegagalan jaringan/HTTP sementara pada unduhan single-stream.
- Dukungan **HTTP / HTTPS / SOCKS proxy** di Settings + `User-Agent` dinamis mengikuti versi aplikasi (`LajuFile/1.0.5`).
- Perbaikan **Audio only (m4a)** agar menghasilkan berkas `.m4a` murni tanpa ekstensi ganda `.m4a.mp4` serta masuk ke kategori `Music`.
- **Windows Polish & Integrasi:** single-instance lock + aktivasi jendela existing via `/wake`, anti-sleep (`SetThreadExecutionState`) saat mengunduh, aksesibilitas `eframe/accesskit`, silent startup update checker dengan cooldown 24 jam + badge pembaruan di menu bar, dan shutdown halus sebelum force-kill saat update/uninstall.
- **Packaging & Metadata:** penyematan Windows Application Manifest (`asInvoker`, `PerMonitorV2` DPI, `longPathAware`, Common Controls v6), injeksi otomatis versi dari `Cargo.toml` ke `lajufile.rc`, pemeriksaan paritas versi di CI, paket zip ekstensi Chromium & Firefox otomatis di workflow rilis (dengan separator ZIP POSIX `/`, `strict_min_version: "140.0"`, dan `data_collection_permissions: ["none"]` untuk Firefox AMO), serta dokumen kebijakan privasi di [PRIVACY.md](PRIVACY.md).
