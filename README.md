# Sakha

**Sakha** (dari bahasa Sanskerta yang berarti *sahabat / pendamping*) adalah aplikasi desktop **local-first** berbasis **Tauri v2 + Tokio + Rust Core + SQLite** untuk mengorkestrasi tim sub-agen AI per proyek melalui papan **Kanban berbasis status**, **Multi-AI Parallel Connections**, **Skills Registry** (upload file/ZIP & *import* GitHub terpin), serta **Hard Policy Gate**.

## Fitur Utama

* **Status-Driven Kanban Board:** Kolom merepresentasikan fase kerja (`Backlog`, `Spec`, `Develop`, `Review`, `Blocked`, `Done`), bukan nama agen. Setiap *card* mengikuti **Single-Assignee Rule** agar tidak terjadi tumpang tindih eksekusi.
* **Orchestrator + Sub-Agen per Proyek:** Isolasi *state*, *artifact*, dan *routing* per proyek (`team.json` + `sakha.db`), lengkap dengan fitur **"Susun dengan AI"** (*draft* konfigurasi agen sebelum disimpan).
* **Multi-AI Beriringan Tanpa Ribet:** Hubungkan banyak *provider* (*paste API key*, OAuth PKCE / device code opsional, atau *endpoint* lokal seperti Ollama) dengan *semaphore* dan *rate limiter* per koneksi.
* **Resiliensi Free Tier:** Mendukung *timeout*, *retry* dengan *exponential backoff + jitter* (`429`, `502`, `503`, `504`), *fallback* koneksi/model, *per-project lock*, serta *circuit breaker* otomatis ke `Blocked` saat `attempt >= max_attempts`.
* **Halaman Add Skill (Upload & GitHub):** Impor skill dari `.md`, `.json`, `.yaml`, `.zip`, atau URL GitHub dengan *dry-run preview*, *warning* izin, *pinning* `commit_sha` + `sha256`, dan *capability ceiling* (`min(agent_caps, skill_caps)`).
* **Hard Policy Gate & Local Security:** API key/token disimpan di **OS Keychain** (*namespace* `sakha:<connection_id>`), akses file divalidasi lewat `fs::canonicalize()` di dalam *workspace* proyek, dan aksi berisiko (`git push`, *deploy*, *network egress* baru) memicu **Approval Modal**.

## Arsitektur Singkat

```text
sakha/
├── src/                                  # Frontend UI (Vue + TypeScript)
│   ├── components/
│   │   ├── kanban/                       # Board, Card, Transition Drawer
│   │   ├── agents/                       # Team Configurator, Skill Binding & "Susun dengan AI"
│   │   ├── connections/                  # Multi-AI Manager (API Key, Login, Local, Rate Limit)
│   │   └── skills/                       # Add Skill (Upload File/ZIP, Import GitHub, Diff & Pin)
│   └── lib/
│       ├── ipc.ts                        # Typed wrapper ke Tauri invoke() & event listeners
│       └── schemas.ts                    # Client-side validation mirrors
│
└── src-tauri/                            # Tauri v2 Host & Rust Workspace
    ├── capabilities/                     # Strict Tauri capability allowlist
    ├── src/main.rs                       # Entry point, IPC commands & event emitter
    └── crates/
        ├── sakha-core/                   # Kanban state machine, Orchestrator, project lock
        ├── sakha-db/                     # SQLite (sqlx), migrations, audit log
        ├── sakha-llm/                    # Connection pool, per-provider limiter, retry & fallback
        ├── sakha-skills/                 # Parser, GitHub importer, SHA-256 pin, sanitizer
        ├── sakha-policy/                 # Path sandbox, command gate, approval queue
        └── sakha-gateway/                # (Opsional) Ingress lokal (CLI, webhook, chat)
```

Dokumen teknis terkait:
* `prd.md` — visi produk, target pengguna, kebutuhan fungsional/non-fungsional, dan metrik keberhasilan.
* `architecture.md` — prinsip desain, komponen, aliran data, keamanan, dan *roadmap*.
* `schema.md` — spesifikasi `team.json`, `skill.json`, kontrak *handoff*, *policy gate*, dan DDL SQLite (`sakha.db`).
* `roadmap.md` — tahapan implementasi dari Phase 1 hingga Phase 4.

## Lokasi Data Lokal

Secara *default*, seluruh data disimpan di direktori pengguna tanpa bergantung pada server eksternal:

```text
~/Documents/Sakha/
├── sakha.db
├── skills/<skill_id>/<version>/          # Manifest, SKILL.md, references, checksum
└── projects/<project_id>/
    ├── team.json                         # Config agen & routing portabel (tanpa secret)
    ├── state.json                        # Snapshot proyek (opsional)
    ├── artifacts/                        # Spec, patch/diff, laporan QA
    └── workspace/                        # Opsional: repo binding / git worktree
```

## Prasyarat & Setup Lokal

1. **Rust toolchain** (`rustup`, `cargo`) dan dependensi sistem **Tauri v2**.
2. **Node.js** (LTS) + *package manager* (`pnpm` / `npm` / `bun`) untuk frontend UI.
3. **Kredensial AI (opsional saat awal):** API key (mis. NVIDIA NIM free/trial), *provider* lain, atau *endpoint* lokal (`http://127.0.0.1:11434/v1`).

Contoh alur pengembangan (sesuaikan dengan *script* di *repo*):

```bash
# 1. Install dependensi frontend
npm install

# 2. Cek kompilasi workspace Rust
cargo check --manifest-path src-tauri/Cargo.toml

# 3. Jalankan desktop app dalam mode dev
npm run tauri dev
```

## Alur Kerja Cepat

1. **Tambah Koneksi AI:** Buka *Connections*, masukkan API key / login / *endpoint* lokal, lalu atur `max_concurrent` dan `min_interval_ms`.
2. **Buat Proyek & Tim:** Pilih *workspace* lokal, lalu gunakan *Team Configurator* atau **"Susun dengan AI"** untuk membuat draf peran (`Spec`, `Develop`, `Review`).
3. **Pasang Skill:** Buka *Add Skill*, *upload* file/ZIP atau tempel URL GitHub, periksa *preview* & *warning*, lalu *bind* ke agen proyek.
4. **Jalankan Kanban:** Masukkan *card* ke `Backlog` -> pindahkan ke `Spec` -> pantau transisi otomatis ke `Develop` dan `Review`, serta tangani *approval*/*escalation* bila masuk `Blocked`.

## Keamanan & Batasan

* Jangan pernah memasukkan API key atau token OAuth ke `team.json` maupun `skill.json`; gunakan referensi OS Keychain (`sakha:<connection_id>`).
* Skill dari GitHub atau *upload* **tidak** menjalankan *binary/script* secara otomatis dan tunduk pada *capability ceiling* agen (`min(agent_caps, skill_caps)`).
* Aturan `TIDAK BOLEH` di *prompt* tetap dipasangkan dengan *hard gate* di `sakha-policy`.

* Untuk file yang belum ada, *canonicalize* folder induk, pastikan berada di dalam root *workspace*, lalu gabungkan nama file yang sudah divalidasi.
* `canonicalize()` tidak membatasi proses *shell*; *command* wajib lolos *allowlist* atau approval, dan isolasi proses dievaluasi di Phase 4.
* Sebelum Phase 4 selesai, agen hanya menghasilkan teks dan *artifact* (folder `artifacts/`), tanpa *shell*, git, atau perubahan *workspace*; `requested_actions` hanya dicatat.

## Roadmap

* [ ] **Phase 1:** Tauri v2 + workspace Cargo (`sakha-*`) + SQLite (`sakha.db`) + UI Multi-AI & CRUD Tim.
* [ ] **Phase 2:** State machine Kanban, *per-project lock*, *per-connection rate limiter*, *retry/fallback*, dan *live event stream*.
* [ ] **Phase 3:** Skills Manager (upload `.md/.json/.yaml/.zip`, GitHub *pinning*, *preview/warning*, *binding* per agen).
* [ ] **Phase 4:** `sakha-policy` lengkap, *git worktree* opsional, dan *adapter* ingress lokal.
* [ ] **Phase 5:** Studio Video Animasi 3D — ide card Kanban → MP4 1080×1920 via Three.js + Remotion (5A template + JSON scene; 5B kode scene di sandbox + voiceover/subtitle/musik/timeline).

## Lisensi

[MIT License](LICENSE.md). Panduan kontribusi ada di [COLLABORATORS.md](COLLABORATORS.md).