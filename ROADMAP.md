# Roadmap Implementasi: Sakha

Dokumen ini memetakan tahapan pembangunan **Sakha** (*local-first desktop AI harness*) berbasis **Tauri v2 + Tokio + Rust Core + SQLite**, disusun secara bertahap agar setiap fase langsung bisa diuji dan dipakai.

---

## Ringkasan Fase

| Fase | Fokus Utama | Deliverable Kunci |
| :--- | :--- | :--- |
| **Phase 1** | Foundation, DB & Multi-AI Connections | Workspace `sakha-*`, `sakha.db`, OS Keychain, UI Koneksi & CRUD Tim |
| **Phase 2** | Kanban State Machine & Orchestrator | Transisi status, *project lock*, *rate limiter*, *retry/fallback*, *live events* |
| **Phase 3** | Skills Registry & Importer | Upload `.md/.json/.yaml/.zip`, GitHub importer + `commit_sha`/`sha256` pin |
| **Phase 4** | Hard Policy Gate & Gateway | `sakha-policy`, *capability ceiling*, *approval modal*, *worktree* & gateway opsional |

---

## Phase 1 — Foundation, DB & Multi-AI Connections

**Tujuan:** Aplikasi desktop bisa dibuka, menyimpan data lokal dengan aman, terhubung ke banyak AI (*API key*, *OAuth/device code* opsional, atau lokal), dan mengelola tim agen.

### Backend (Rust / Tauri v2 + Tokio)
- [ ] Inisialisasi Tauri v2 host + Cargo workspace (`src-tauri/crates/sakha-core`, `sakha-db`, `sakha-llm`, `sakha-skills`, `sakha-policy`, `sakha-gateway`).
- [ ] Implementasi migrasi SQLite (`sakha.db`, WAL mode, foreign keys) sesuai `schema.md`.
- [ ] Integrasi **OS Keychain** dengan namespace `sakha:<connection_id>` untuk menyimpan API key & token tanpa *plain text* di DB/JSON.
- [ ] Implementasi *basic OpenAI-compatible client* (`reqwest`) di `sakha-llm` untuk endpoint seperti NVIDIA NIM dan Ollama lokal.
- [ ] Tauri IPC commands dasar: `connections_*`, `projects_*`, dan ekspor/impor `team.json`.

### Frontend (UI)
- [ ] Halaman **Connections Manager** (*paste API key*, uji koneksi ringan, atur `max_concurrent` & `min_interval_ms`).
- [ ] Halaman **Team Configurator** (CRUD agen, *routing rule* per status Kanban).
- [ ] Fitur **"Susun dengan AI"** (*meta-agent* yang menghasilkan draf konfigurasi agen sebelum disimpan).

**Exit Criteria:** User bisa menambahkan minimal 2 koneksi AI berbeda, membuat 1 proyek lokal, dan menyimpan `team.json` tanpa ada *secret* di dalamnya.

---

## Phase 2 — Kanban State Machine & Orchestrator

> **Batas Phase 2-3:** Sebelum Phase 4 selesai, agen hanya menghasilkan teks dan *artifact* (folder `artifacts/`), tanpa *shell*, git, atau perubahan *workspace*; `requested_actions` hanya dicatat.

**Tujuan:** *Card* bisa berpindah otomatis antar fase (`Spec` -> `Develop` -> `Review` -> `Done/Blocked`) dengan *single-assignee rule*, *rate limiter* per koneksi, dan ketahanan terhadap *limit* `429`.

### Backend (`sakha-core` + `sakha-llm` + `sakha-db`)
- [ ] Implementasi *state machine* Kanban dan validasi transisi + kontrak *handoff* JSON (`serde`).
- [ ] **Per-Project Lock:** mencegah *race condition* pada workspace proyek yang sama.
- [ ] **Per-Connection Semaphore & Rate Limiter:** memungkinkan proyek berbeda berjalan paralel di koneksi AI masing-masing.
- [ ] **Resiliensi Free Tier:** *timeout*, *exponential backoff + jitter* (`429`, `502`, `503`, `504`), *auto-fallback* ke koneksi/model cadangan, dan pencatatan `used_fallback` di tabel `runs`.
- [ ] **Circuit Breaker:** `Review -> Develop` menaikkan `attempt += 1`; jika `attempt >= max_attempts`, pindah otomatis ke `Blocked`.
- [ ] *Live event stream* dari Tauri ke UI untuk status `running`, `succeeded`, `failed`, dan `blocked`.

### Frontend (UI)
- [ ] Papan **Kanban** (`Backlog`, `Spec`, `Develop`, `Review`, `Blocked`, `Done`).
- [ ] *Transition Drawer* untuk melihat *artifact*, *audit trail* (`runs`), `reject_reason`, dan aksi *human override* dari `Blocked`.

**Exit Criteria:** Satu *card* dapat berjalan penuh dari `Backlog` sampai `Done` (atau berhenti aman di `Blocked` saat *limit* / ditolak berulang).

---

## Phase 3 — Skills Registry & Importer

**Tujuan:** User dapat memasang *skill* dari file lokal maupun GitHub dengan aman, terverifikasi, dan bisa digunakan secara *offline*.

### Backend (`sakha-skills`)
- [ ] Parser *manifest* & instruksi untuk `.md` (dengan *frontmatter*), `.json`, `.yaml`, dan `.zip` (tanpa eksekusi *binary/script* otomatis).
- [ ] **GitHub Importer:** ambil file/folder/repo dari URL GitHub (opsional *ref/branch* & *subpath*).
- [ ] Hitung `sha256` dan simpan *commit SHA* (`git_commit_sha`) sebagai *pin* di `~/Documents/Sakha/skills/<skill_id>/<version>/`.
- [ ] Generator *dry-run preview* dan *warning* jika skill meminta kapabilitas berisiko (`shell_exec`, `git_write`, `network_egress`).
- [ ] *Binding* skill per agen per proyek lewat tabel `agent_skills`.

### Frontend (UI)
- [ ] Halaman **Add Skill** dengan tab `Upload File/ZIP` dan `Import from GitHub`.
- [ ] Modal **Preview & Warning** sebelum tombol *Install* aktif.
- [ ] Checkbox pemilihan skill di halaman *Agent Configurator*.

**Exit Criteria:** Skill dari GitHub terpin lokal, bisa dilepas/pasang per agen, dan tetap berfungsi meski koneksi ke GitHub terputus.

---

## Phase 4 — Hard Policy Gate & Gateway Opsional

**Tujuan:** Menutup celah keamanan sebelum agen menyentuh *filesystem/shell* lokal, serta membuka opsi integrasi eksternal.

### Backend (`sakha-policy` + `sakha-gateway`)
- [ ] Validasi *canonical path* (`fs::canonicalize()`) agar operasi file wajib berada di dalam `workspace.root_path` dan menolak *dotfile* sensitif (`.env`, `~/.ssh`, `.git/config`). Untuk file yang belum ada, *canonicalize* folder induk, pastikan berada di dalam root *workspace*, lalu gabungkan nama file yang sudah divalidasi.
- [ ] **Batas shell:** `canonicalize()` tidak membatasi proses *shell*; *command* wajib lolos *allowlist* atau approval, dan isolasi proses dievaluasi di Phase 4.
- [ ] **Capability Ceiling:** terapkan `effective_caps = min(agent_caps, skill_requested_caps)`.
- [ ] **Command Gate & Approval Queue:** evaluasi `allow` / `deny` / `require_approval` (`approval_requests`) untuk aksi seperti `git commit`, `git push`, atau *network egress* baru.
- [ ] *(Opsional)* Dukungan `git worktree` untuk isolasi cabang saat *Develop* paralel.
- [ ] *(Opsional)* Crate `sakha-gateway` berbasis **Axum** lokal untuk menerima *webhook/CLI* dengan `idempotency_key` ke kolom `Backlog`.

### Frontend (UI)
- [ ] **Approval Modal** (*human-in-the-loop*) untuk menyetujui atau menolak aksi berisiko yang diminta agen.
- [ ] Ringkasan pelanggaran kebijakan (`policy_violations_json`) di detail *run*.

**Exit Criteria:** Percobaan akses di luar *workspace* atau perintah terlarang berhasil dicegat di Rust sebelum dieksekusi.

---

## Checklist Pasca-MVP (Opsional)

- [ ] Ekspor/impor paket proyek lengkap (tanpa *secret*).
- [ ] *Preset* tim agen bawaan (mis. Solo Dev, Web App Team, Security Audit).
- [ ] Auto-update Tauri untuk distribusi desktop lintas OS (Windows, macOS, Linux).