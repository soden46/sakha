# Architecture: Sakha (Local-First AI Harness Desktop App)

**Sakha** adalah aplikasi desktop **local-first** berbasis **Tauri v2 + Rust Core** untuk menjalankan tim sub-agen AI per proyek dengan pendekatan **Orchestrator + Status-Driven Kanban**, **Multi-AI Parallel Connections** (paste API key, login OAuth/device flow opsional, model lokal), **Skills Registry** (upload file/zip & import GitHub), serta **Hard Policy Gate**.

---

## 1. Prinsip Desain

1. **Local-First & Zero-Server Friction:** Semua konfigurasi tim, *state* Kanban, *skills* terinstal, *artifact*, dan *audit log* tersimpan lokal di mesin pengguna (`sakha.db` + folder proyek `~/Documents/Sakha/`).
2. **Status-Driven Kanban (Bukan Agen-Driven):** Kolom Kanban merepresentasikan **fase kerja** (`Backlog`, `Spec`, `Develop`, `Review`, `Blocked`, `Done`), bukan nama agen. Agen dipetakan lewat *routing rule* per status.
3. **Single-Assignee Rule:** Setiap *card* hanya punya **1 agen aktif** pada satu status. Kolaborasi terjadi lewat transisi *handoff*, bukan menumpuk banyak agen di satu *todo*.
4. **Multi-AI Beriringan Tanpa Ribet:** Koneksi AI dikelola terpusat (API key, OAuth PKCE/device code opsional, atau endpoint lokal) dengan *semaphore/rate-limiter* per koneksi agar proyek berbeda bisa jalan paralel tanpa saling mematikan.
5. **Untrusted Skills, Hard Policy Gate:** Skill dari upload maupun GitHub diperlakukan sebagai data terpin + *capability ceiling* (`min(agent_caps, skill_caps)`). Aturan `TIDAK BOLEH` ditegakkan di Rust sebelum *tool/command* dieksekusi.
6. **Resilient terhadap Rate Limit:** Dirancang untuk *free tier* (mis. NVIDIA NIM) lewat *per-project lock*, *exponential backoff + jitter*, *fallback provider*, dan *circuit breaker* ke `Blocked`.

---

## 2. Struktur Workspace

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
    ├── src/main.rs                       # Entry point, IPC commands, event emitter
    └── crates/
        ├── sakha-core/                   # Kanban state machine, Orchestrator, project lock
        ├── sakha-db/                     # SQLite (sqlx), migrations, audit log, projections
        ├── sakha-llm/                    # Connection pool, per-provider limiter, retry & fallback
        ├── sakha-skills/                 # Parser (.md/.json/.yaml/.zip), GitHub importer, sanitizer
        ├── sakha-policy/                 # Canonical path sandbox, command gate, approval queue
        └── sakha-gateway/                # (Opsional) Ingress lokal (CLI, webhook, Discord/Slack)
```

---

## 3. Arsitektur Komponen & Aliran Data

```text
[ UI: Kanban / Connections / Skills ] <--- Tauri IPC & Events ---> [ Tauri Host (sakha) ]
[ Gateway Opsional (CLI / Webhook) ]  ----------------------------->          |
                                                                              v
                                                                       [ sakha-core ]
                                                             (Orchestrator + Scheduler + Locks)
                                                           /       |          |          \
                                                          v        v          v           v
                                                  [ sakha-db ] [ sakha-llm ] [ sakha-skills ] [ sakha-policy ]
                                                    (SQLite +   (Conn Pool +  (Upload/GitHub,  (Path Sandbox,
                                                     Audit Log)  NV NIM Free / SHA256 Pin,      Cmd Gate,
                                                                 Local / OAuth) Cap Ceiling)     Approval)
```

### Tanggung Jawab Tiap Crate
* **`sakha-core`:** Menjalankan *state machine* Kanban, memvalidasi kontrak *handoff*, menjaga *lock* per `project_id`, menerapkan `attempt >= max_attempts` ke `Blocked`, dan menyusun *system prompt* (termasuk skill aktif yang sudah lolos *ceiling*).
* **`sakha-db`:** Menyimpan *state* relasional di `sakha.db` (WAL mode), mencatat *audit trail* `runs` & `card_transitions`, serta mengekspor *snapshot* portabel `team.json` dan `state.json`.
* **`sakha-llm`:** Mengelola *registry* koneksi AI, *semaphore* & *rate limiter* per `connection_id`, *OpenAI-compatible client* (`reqwest`), *structured output* validation, *retry/backoff*, dan *fallback* antar-koneksi.
* **`sakha-skills`:** Mem-parsing `.md` (dengan *frontmatter*), `.json`, `.yaml`, dan `.zip` (tanpa eksekusi *binary* otomatis); mengambil file/folder/repo GitHub dengan *pinning* `commit_sha` + `sha256`; menghasilkan *dry-run preview* & *permission warning*.
* **`sakha-policy`:** Mengevaluasi `allow` / `deny` / `require_approval` memakai `fs::canonicalize()`, blokir *dotfile* sensitif, *command allowlist/denylist*, dan *skill capability ceiling*.
* **`sakha-gateway` (Opsional):** Menerima *event* eksternal (CLI/webhook/chat) dengan *idempotency key* lalu memasukkannya ke `Backlog` proyek target.

### Studio Video Animasi 3D (Phase 5)
Alur video dimulai dari ide di card Kanban dan melalui `sakha-core` sebagai orchestrator:

```text
[ Ide Card Kanban ] --> [ Naskah & Daftar Shot ] --> [ Scene Three.js / Remotion ]
                                                     |
                                                     v
                                              [ Preview di Aplikasi ]
                                                     |
                                     [ Approval User (sakha-policy) ]
                                                     |
                                                     v
                                              [ Render MP4 1080×1920 ]
                                                     |
                                                     v
                                         [ Folder Proyek / artifacts/ ]
```

Render (proses Node, Remotion + `@remotion/three`) wajib melewati `sakha-policy` dan mendapat approval user sebelum dieksekusi. Kode scene Three.js buatan agen (5B) dijalankan di sandbox tanpa akses Tauri IPC, filesystem, atau network.

---

## 4. Multi-AI Connections & Parallel Execution

### Mode Koneksi Tanpa Ribet
* **API Key:** Validasi format/ping ringan -> simpan *secret* ke **OS Keychain** (`sakha:<connection_id>`) -> simpan `secret_ref` di SQLite.
* **Login Email / Account (opsional per provider):** *OAuth PKCE* atau *device code flow* via browser -> token di OS Keychain (hindari *scraping* atau simpan *password* mentah).
* **Local / Zero-Auth:** Endpoint lokal (mis. Ollama/llama.cpp) dengan `secret_ref = null`.

### Aturan Paralelisme & Resiliensi
* **Isolasi *Scope*:** *Concurrency limit* diterapkan **per koneksi** (menjaga *RPM/TPM* & *free tier* NVIDIA NIM) dan **per proyek** (mencegah *race condition* pada *workspace*).
* **Routing per Fase / Per Agen:** *Triage/Draft* bisa memakai *free endpoint* cepat, *Develop* memakai koneksi *coding* atau lokal, *Review* memakai model *reasoning* kuat.
* **Failover Terukur:** `429` / `502` / `503` / `504` memicu *retry* dengan *jitter*; jika gagal melewati batas, alihkan ke `fallback_agent_id` / koneksi cadangan lalu catat `used_fallback = 1` di `runs`.

---

## 5. Skills Subsystem (Upload File & GitHub Import)

### Alur Instalasi & Verifikasi
1. **Acquire:** Upload file (`.md`, `.json`, `.yaml`, `.zip`) atau masukkan URL GitHub (repo/blob/tree, opsional *ref/commit* & *subpath*).
2. **Inspect (Dry-Run):** Ekstrak metadata, hitung `sha256`, tampilkan *diff/preview* isi, dan soroti *requested capabilities* berisiko (`shell_exec`, `git_write`, `network_egress`).
3. **Pin & Store:** Simpan salinan lokal ke `~/Documents/Sakha/skills/<skill_id>/<version>/` beserta `commit_sha` (untuk GitHub) agar *reproducible* dan *offline-ready*.
4. **Bind:** Hubungkan ke agen tertentu per proyek lewat `agent_skills` (tidak otomatis aktif global).

### Guardrail Supply-Chain
* **Effective Capability:** `effective_caps = min(agent_caps, skill_requested_caps)` di `sakha-policy`.
* **No Auto-Exec:** Arsip `.zip` hanya diekstrak sebagai teks/manifest/referensi; *script* tidak pernah dijalankan otomatis.

---

## 6. State Machine Kanban & Handoff Contract

| Status Kolom | Agen Default | Input Minimal (*Context Budget*) | Exit Criteria / Gate |
| :--- | :--- | :--- | :--- |
| `Backlog` | *(None)* | Judul & *raw brief* + *idempotency key* | Dipindah ke `Spec` |
| `Spec` | PM / Tech Lead | *Brief* + ringkasan *acuan* & skill aktif | *Acceptance criteria* valid |
| `Develop` | Coder | *Spec* + *constraints* + *workspace path* | *Artifact/diff* tersimpan & cek dasar lolos |
| `Review` | QA / Reviewer | *Spec* + *diff/artifact* | Tidak ada *blocker*; `policy_ok = true` |
| `Blocked` | Human / Orchestrator | `reject_reason` / *error log* / *approval* | Koreksi atau *approval* manual user |
| `Done` | *(None)* | Bukti verifikasi & *artifact ref* | Arsip & *audit trail* terkunci |

* **Transisi Penolakan QA:** `Review -> Develop` menaikkan `attempt += 1`. Bila `attempt >= max_attempts` (default `3`), *card* masuk `Blocked` untuk mencegah *loop* yang menghabiskan kuota gratis.
* **Kontrak Output Sub-Agen:** JSON terstruktur dengan `outcome` (`done` | `needs_revision` | `blocked`), `summary`, `artifacts`, `open_questions`, `reject_reason`, dan `requested_actions`.

---

## 7. Penyimpanan Lokal & Keamanan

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

* **Secrets:** Seluruh API key & token OAuth berada di OS Keychain dengan *namespace* `sakha:<connection_id>`; *file* ekspor tidak pernah memuat *credential*.
* **Filesystem & Shell Sandbox:** `fs::canonicalize()` wajib berada di dalam `workspace.root_path`, blokir *dotfile* sensitif, dan minta *human-in-the-loop approval* untuk aksi berisiko (`git push`, *deploy*, *network egress* baru).
* **Path file baru:** Untuk file yang belum ada, *canonicalize* folder induk, pastikan berada di dalam root *workspace*, lalu gabungkan nama file yang sudah divalidasi.
* **Batas shell:** `canonicalize()` tidak membatasi proses *shell*; *command* wajib lolos *allowlist* atau approval, dan isolasi proses dievaluasi di Phase 4.
* **Sumber data:** agen dan *routing* di `team.json`; *state* runtime di SQLite.
* **Tauri Capabilities:** Frontend tidak memiliki akses langsung ke `fs`/`shell`; semua operasi melewati *command* Rust yang tervalidasi.

---

## 8. Roadmap Implementasi

> Sebelum Phase 4 selesai, agen hanya menghasilkan teks dan *artifact* (folder `artifacts/`), tanpa *shell*, git, atau perubahan *workspace*; `requested_actions` hanya dicatat.

1. **Phase 1 — Core & Connections:** Tauri v2 + Cargo workspace (`sakha-*`) + SQLite (`sakha.db`) + UI Multi-AI (API key/login/lokal) & CRUD Tim + "Susun dengan AI".
2. **Phase 2 — Kanban Runner & Parallelism:** State machine, *per-project lock*, *per-connection rate limiter*, *retry/fallback*, dan *live event stream* ke UI.
3. **Phase 3 — Skills Manager:** Upload `.md/.json/.yaml/.zip`, GitHub importer + *commit/sha256 pin*, *preview/warning* UI, dan *binding* per agen.
4. **Phase 4 — Hard Policy & Gateway:** `sakha-policy` (*canonical check*, *capability ceiling*, *approval modal*), *git worktree* opsional, dan *adapter* ingress lokal.
5. **Phase 5 — Studio Video Animasi 3D:** Ide card Kanban → MP4 1080×1920 via Three.js + Remotion. 5A template + kontrak JSON scene; 5B kode scene di sandbox + voiceover/subtitle/musik/timeline. Render lewat `sakha-policy` + approval.