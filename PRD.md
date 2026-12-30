# Product Requirements Document (PRD): Sakha

**Versi Dokumen:** 1.0  
**Status:** Pre-Implementation (Final Draft)  
**Platform:** Desktop App (Windows, macOS, Linux) — Tauri v2 + Tokio + Rust Core + SQLite  

---

## 1. Visi & Latar Belakang Produk

**Sakha** (berasal dari bahasa Sanskerta yang berarti *sahabat / pendamping*) adalah aplikasi desktop **local-first** yang membantu developer dan tim kecil mengorkestrasi tim sub-agen AI melalui papan **Kanban berbasis status**.

Banyak *AI coding tool* saat ini memaksa pengguna bergantung pada server *cloud*, mengunci satu *provider* model, atau menjalankan agen secara bebas tanpa batas keamanan lokal. **Sakha** hadir untuk memberikan kendali penuh di mesin pengguna:
* **Bebas memilih dan menggabungkan banyak AI** (API key, OAuth/device code opsional, atau model lokal) yang berjalan beriringan.
* **Terstruktur lewat Kanban**, bukan *chat loop* tak terkendali.
* **Aman secara arsitektur** melalui *Hard Policy Gate* di Rust dan penyimpanan rahasia di OS Keychain.

---

## 2. Target Pengguna

1. **Solo Developer / Indie Hacker:** Ingin mengelola beberapa proyek sekaligus dengan bantuan tim sub-agen (PM, Coder, QA) memakai kombinasi *free tier* (mis. NVIDIA NIM) dan model lokal.
2. **Small Engineering Team / Tech Lead:** Membutuhkan alur kerja *reproducible* (`team.json` yang portabel), *audit trail* lokal, dan kontrol ketat terhadap perintah berisiko (`git push`, *deploy*, akses file sensitif).
3. **AI Power User:** Ingin memasang dan berbagi *skill* kustom dari file lokal maupun GitHub dengan mudah tanpa risiko *supply-chain* atau *script* liar.

---

## 3. Tujuan & Kriteria Keberhasilan

| Tujuan | Metrik Keberhasilan |
| :--- | :--- |
| **Zero-Server Friction** | Aplikasi dapat dibuka dan dijalankan sepenuhnya di lokal tanpa *hosting* atau konfigurasi server manual. |
| **Multi-AI Paralel** | Minimal 2 proyek berbeda dapat mengeksekusi *run* secara bersamaan di koneksi AI berbeda tanpa *race condition*. |
| **Resiliensi Free Tier** | *Error* `429` / `502` / `503` ditangani otomatis lewat *retry + jitter* dan *fallback*, serta *loop* gagal berhenti aman di `Blocked` saat `attempt >= max_attempts`. |
| **Keamanan Lokal** | 0% kredensial tersimpan dalam *plain text* di SQLite/`team.json`; 100% akses file melewati `fs::canonicalize()` di `sakha-policy`. |

---

## 4. Ruang Lingkup Fitur (Functional Requirements)

### 4.1 Multi-AI Connections (`Connections Manager`)
* **FR-1.1:** Pengguna dapat menambahkan, menguji, mengaktifkan/menonaktifkan, dan menghapus koneksi AI.
* **FR-1.2:** Mendukung 3 mode autentikasi:
  * *Paste API Key* (disimpan di OS Keychain dengan *namespace* `sakha:<connection_id>`).
  * *OAuth PKCE / Device Code* opsional untuk *provider* yang mendukung.
  * *Local / Zero-Auth* (mis. Ollama / llama.cpp).
* **FR-1.3:** Setiap koneksi memiliki konfigurasi `max_concurrent`, `min_interval_ms`, `timeout_ms`, dan *retry policy* sendiri.

### 4.2 Proyek, Tim Agen & "Susun dengan AI"
* **FR-2.1:** Setiap proyek memiliki `workspace_path`, file portabel `team.json` (tanpa *secret*), dan folder `artifacts/` terpisah di `~/Documents/Sakha/projects/<project_id>/`.
* **FR-2.2:** Pengguna dapat membuat dan mengedit peran agen, *routing rule* per kolom Kanban (`Spec`, `Develop`, `Review`), serta *binding* koneksi/model utama dan *fallback*.
* **FR-2.3:** Fitur **"Susun dengan AI"** (*meta-agent*) menghasilkan draf konfigurasi agen dari *prompt* singkat pengguna, dan baru disimpan setelah disetujui.

### 4.3 Status-Driven Kanban & Orchestrator
* **FR-3.1:** Papan Kanban memiliki 6 status baku: `Backlog`, `Spec`, `Develop`, `Review`, `Blocked`, `Done`.
* **FR-3.2 (Single-Assignee Rule):** Setiap *card* hanya boleh memiliki 1 agen aktif pada satu status.
* **FR-3.3:** Setiap transisi antar fase wajib memenuhi kontrak JSON *handoff* (`outcome`, `summary`, `artifacts`, `open_questions`, `reject_reason`, `requested_actions`).
* **FR-3.4:** Penolakan QA (`Review -> Develop`) menaikkan `attempt += 1`; jika `attempt >= max_attempts` (default `3`), *card* otomatis berpindah ke `Blocked` untuk eskalasi ke manusia.
* **FR-3.5:** UI menampilkan *live event stream* status eksekusi serta riwayat *audit trail* (`runs`).

### 4.4 Skills Registry (`Add Skill`)
* **FR-4.1:** Pengguna dapat menambahkan *skill* melalui **Upload File/ZIP** (`.md`, `.json`, `.yaml`, `.zip`) atau **Import dari GitHub** (URL repo/file/folder dengan *ref* dan *subpath* opsional).
* **FR-4.2:** Sebelum instalasi, aplikasi menampilkan *dry-run preview*, daftar file, `sha256`, `commit_sha`, dan *warning* jika *skill* meminta kapabilitas berisiko.
* **FR-4.3:** *Skill* disimpan secara lokal (terpin dan *offline-ready*) dan di-*bind* secara eksplisit per agen per proyek.

### 4.5 Hard Policy Gate & Human-in-the-Loop
* **FR-5.1:** Setiap operasi *filesystem* wajib lolos `fs::canonicalize()` di dalam `workspace.root_path` dan memblokir *dotfile* sensitif (`.env`, `.git/config`, `~/.ssh`). Untuk file yang belum ada, *canonicalize* folder induk, pastikan berada di dalam root *workspace*, lalu gabungkan nama file yang sudah divalidasi.
* **FR-5.2 (Capability Ceiling):** Izin efektif selalu dibatasi oleh nilai terkecil antara izin agen dan izin *skill* (`min(agent_caps, skill_caps)`).
* **FR-5.3:** Perintah berisiko (`git commit`, `git push`, *deploy*, *network egress* baru) memicu **Approval Modal** untuk konfirmasi eksplisit pengguna.
* **FR-5.4 (Batas Shell):** `canonicalize()` tidak membatasi proses *shell*; *command* wajib lolos *allowlist* atau approval, dan isolasi proses dievaluasi di Phase 4.
* **FR-5.5 (Urutan Rilis):** Sebelum Phase 4 selesai, agen hanya menghasilkan teks dan *artifact* (folder `artifacts/`), tanpa *shell*, git, atau perubahan *workspace*; `requested_actions` hanya dicatat.

### 4.6 Studio Video Animasi 3D (Phase 5, Pasca-MVP)
* **FR-6.1:** Dari satu ide di card Kanban, tim agen dapat menghasilkan video animasi 3D pendek (MP4, 1080×1920) bergaya tren video 3D berbasis kode.
* **FR-6.2 (5A — Template + JSON):** Alur ide → naskah & daftar shot → scene Three.js → preview → approval user → render. Agen hanya mengisi kontrak JSON scene; field `threejs_scene` berisi ID template terdaftar, bukan kode atau path bebas. Render dengan Remotion + `@remotion/three`.
* **FR-6.3 (5B — Versi Penuh):** Agen dapat menulis dan memperbaiki kode scene Three.js. Kode agen dijalankan di *sandbox* tanpa akses Tauri IPC, filesystem, atau network. Mendukung voiceover, subtitle, musik, dan timeline antar-shot.
* **FR-6.4:** Skill gaya visual dapat dipasang per proyek untuk menentukan estetika rendering.
* **FR-6.5:** Render (proses Node) wajib melewati `sakha-policy` dan mendapat *approval* dari user sebelum dieksekusi.
* **FR-6.6:** Cek lisensi Remotion dan aset dilakukan sebelum distribusi.

---

## 5. Kebutuhan Non-Fungsional (Non-Functional Requirements)

* **Local-First & Offline-Capable:** Data inti, *state* Kanban, dan *skill* terinstal tetap dapat diakses tanpa koneksi internet.
* **Performa & Isolasi:** *Per-project lock* mencegah konflik *workspace*, sedangkan *semaphore* per koneksi menjaga stabilitas API *rate limit*.
* **Keamanan Supply-Chain:** Ekstraksi `.zip` dari *upload*/GitHub tidak pernah mengeksekusi *binary/script* secara otomatis.
* **Portabilitas:** Konfigurasi tim (`team.json`) dapat diekspor, dibagikan, atau di-*commit* ke repositori pengguna tanpa membocorkan kredensial.
* **Pembatasan Tauri:** Frontend tidak diberi akses langsung ke `fs`/`shell`; seluruh aksi sistem melewati *command* Rust tervalidasi.

---

## 6. Di Luar Ruang Lingkup (Out of Scope untuk MVP)

* *Cloud sync* bawaan atau *multi-user real-time collaboration* berbasis server pusat.
* *Marketplace* *skill* publik dengan sistem pembayaran.
* Eksekusi otomatis perintah destruktif/produksi tanpa persetujuan manusia.
* **Studio Video Animasi 3D (Phase 5):** fitur studio video 3D (FR-6.x) diletakkan di Phase 5, setelah Phase 1–4 selesai, dan bukan bagian dari MVP.

---

## 7. Referensi Dokumen Terkait

* `architecture.md` — desain sistem, struktur crate Rust (`sakha-*`), dan aliran data.
* `schema.md` — spesifikasi JSON (`team.json`, `skill.json`, kontrak *handoff*) dan DDL SQLite (`sakha.db`).
* `roadmap.md` — tahapan implementasi dari Phase 1 hingga Phase 4.