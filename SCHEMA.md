# Schema Specification: Sakha (v1.1)

Dokumen ini mendefinisikan kontrak data kanonis untuk aplikasi desktop **Sakha** (Tauri v2 + Rust Core + SQLite) yang menyatukan:
1. **Connections & Auth (`connections`)** — multi-AI paralel (API key, OAuth PKCE/device code opsional, endpoint lokal) + *rate limiter*.
2. **Portable Team Config (`team.json`)** — konfigurasi tim agen, *routing rule* per status Kanban, dan *binding* skill.
3. **Skills Registry & Import (`skill.json` / GitHub / Upload)** — manifest skill, *pinning* `commit_sha` & `sha256`, serta *capability ceiling*.
4. **Kanban Card & Handoff Contracts** — *state machine*, *payload* masuk/keluar agen, dan *meta-agent* ("Susun dengan AI").
5. **Policy & Approval Schema (`sakha-policy`)** — evaluasi `allow` / `deny` / `require_approval` sebelum eksekusi *tool/command*.
6. **SQLite DDL (`sakha.db`)** — skema relasional, *idempotency*, *per-project lock*, *skill bindings*, dan *audit trail*.

---

## 1. Konvensi Umum

* **Format:** JSON (UTF-8) untuk pertukaran IPC/file; `snake_case` untuk seluruh *field*.
* **Versioning:** Setiap dokumen konfigurasi/kontrak wajib menyertakan `schema_version` (mis. `"1.1"`).
* **Identifier:** ID menggunakan UUIDv7 atau *prefix* deterministik (`proj_`, `conn_`, `skl_`, `agt_`, `crd_`, `run_`, `apr_`).
* **Secrets:** API key dan token OAuth **tidak pernah** disimpan di `team.json`, `skill.json`, maupun SQLite (`sakha.db`). Simpan di OS Keychain dengan *namespace* `sakha:<connection_id>` dan referensikan lewat `secret_ref` (mis. `"sakha:conn_nvidia_free"`).
* **Single-Assignee Rule:** Setiap *card* hanya punya 1 agen aktif pada satu status Kanban.

---

## 2. Multi-AI Connection Schema

Digunakan oleh `sakha-llm` untuk menjalankan beberapa *provider* secara beriringan dengan *semaphore* & *rate limiter* terpisah.

```json
{
  "schema_version": "1.1",
  "connection_id": "conn_nvidia_free",
  "label": "NVIDIA NIM Free Tier",
  "provider_kind": "nvidia_nim",
  "auth": {
    "mode": "api_key",
    "account_email": null,
    "secret_ref": "sakha:conn_nvidia_free"
  },
  "endpoint": {
    "kind": "openai_compatible",
    "base_url": "https://integrate.api.nvidia.com/v1",
    "timeout_ms": 60000
  },
  "rate_limit": {
    "max_concurrent": 2,
    "min_interval_ms": 400,
    "retry": {
      "max_retries": 3,
      "base_delay_ms": 1500,
      "max_delay_ms": 15000,
      "retry_on_status": [429, 502, 503, 504]
    }
  },
  "enabled": true
}
```

Nilai `auth.mode`: `"api_key"` | `"oauth_pkce"` | `"device_code"` | `"none"`.

---

## 3. Skills Manifest & Import Contracts

### 3.1 Skill Manifest (`skill.json` / Frontmatter `SKILL.md`)

```json
{
  "schema_version": "1.1",
  "id": "skl_laravel_security_audit",
  "name": "Laravel Security Checklist",
  "version": "1.0.0",
  "summary": "Audit mass assignment, SQL injection, dan auth middleware.",
  "source": {
    "type": "github",
    "repo_url": "https://github.com/org/ai-skills",
    "subpath": "security/laravel",
    "ref": "main",
    "commit_sha": "9f86d081884c7d659a2feaa0c55ad015",
    "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
  },
  "instruction_path": "SKILL.md",
  "reference_files": ["rules/owasp.md"],
  "requested_capabilities": {
    "fs_read": true,
    "fs_write_artifacts_only": true,
    "fs_write_workspace": false,
    "shell_exec": false,
    "git_write": false,
    "network_egress": false
  }
}
```

Nilai `source.type`: `"upload_file"` | `"upload_zip"` | `"github"`.

### 3.2 Preview / Dry-Run Payload (`skills_preview_*`)

Dikembalikan sebelum instalasi agar UI dapat menampilkan *warning* izin berisiko:

```json
{
  "schema_version": "1.1",
  "manifest": {
    "id": "skl_laravel_security_audit",
    "name": "Laravel Security Checklist",
    "version": "1.0.0"
  },
  "computed_sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  "resolved_commit_sha": "9f86d081884c7d659a2feaa0c55ad015",
  "files_detected": ["SKILL.md", "rules/owasp.md"],
  "warnings": [
    {
      "code": "CAPABILITY_REQUESTED",
      "severity": "info",
      "message": "Meminta fs_write_artifacts_only; tidak dapat menaikkan izin di atas policy agen."
    }
  ]
}
```

---

## 4. Portable Team Config (`~/Documents/Sakha/projects/<project_id>/team.json`)

```json
{
  "schema_version": "1.1",
  "project_id": "proj_sim_proyek_a",
  "name": "SIM Proyek A",
  "workspace": {
    "root_path": "D:/workspaces/sim-proyek-a",
    "isolation_mode": "canonical_check",
    "worktree_enabled": false,
    "denied_dotfiles": [".env", ".env.*", ".git/config", "~/.ssh"]
  },
  "concurrency": {
    "project_max_parallel_runs": 1,
    "default_max_attempts": 3,
    "context_max_handoffs": 4
  },
  "agents": [
    {
      "id": "agt_pm_bowo",
      "name": "Bowo - Project Manager",
      "role": "Project Manager",
      "connection_binding": {
        "connection_id": "conn_nvidia_free",
        "fallback_connection_id": "conn_ollama_local",
        "model": "nvidia/nemotron-super-49b-v1",
        "fallback_model": "qwen2.5-coder:14b",
        "temperature": 0.2,
        "max_tokens": 2048
      },
      "skill_ids": ["skl_laravel_security_audit"],
      "responsibilities": [
        "Memecah brief menjadi acceptance criteria yang terukur",
        "Menentukan urutan tugas dan menandai ambigu"
      ],
      "policy": {
        "allowed": [
          "Membaca dokumen acuan di folder docs/",
          "Menulis spesifikasi ke artifacts/<card_id>-spec.md"
        ],
        "forbidden": [
          "Menulis atau mengubah kode sumber aplikasi",
          "Menjalankan git commit, push, atau deploy"
        ],
        "tool_capabilities": {
          "fs_read": true,
          "fs_write_artifacts_only": true,
          "fs_write_workspace": false,
          "shell_exec": false,
          "git_write": false,
          "network_egress": false
        }
      },
      "references": [
        { "type": "doc", "ref": "docs/PMBOK-summary.md" },
        { "type": "adr", "ref": "docs/adr/0001-stack.md" }
      ]
    }
  ],
  "routing_rules": [
    { "status": "Backlog", "primary_agent_id": null, "fallback_agent_id": null, "auto_run": false },
    { "status": "Spec", "primary_agent_id": "agt_pm_bowo", "fallback_agent_id": null, "auto_run": true },
    { "status": "Develop", "primary_agent_id": "agt_coder_main", "fallback_agent_id": "agt_coder_free", "auto_run": true },
    { "status": "Review", "primary_agent_id": "agt_qa_reviewer", "fallback_agent_id": null, "auto_run": true },
    { "status": "Blocked", "primary_agent_id": null, "fallback_agent_id": null, "auto_run": false },
    { "status": "Done", "primary_agent_id": null, "fallback_agent_id": null, "auto_run": false }
  ]
}
```

---

## 5. Kanban Card, Handoff & Meta-Agent Contracts

### 5.1 Enum Status Kanban & Transisi Valid

`Backlog` | `Spec` | `Develop` | `Review` | `Blocked` | `Done`

* `Backlog -> Spec`
* `Spec -> Develop | Blocked`
* `Develop -> Review | Blocked`
* `Review -> Done | Develop | Blocked` (`Review -> Develop` menaikkan `attempt += 1`)
* `Blocked -> Spec | Develop | Review` (hanya lewat *human override* / *approval*)

### 5.2 Handoff Input Packet (Orchestrator -> Sub-Agen)

```json
{
  "schema_version": "1.1",
  "run_id": "run_019b6f10-77bb",
  "project_id": "proj_sim_proyek_a",
  "card_id": "crd_019b6f10-0001",
  "target_status": "Develop",
  "attempt": 1,
  "objective": "Implementasi validasi JWT sesuai spec.",
  "effective_capabilities": {
    "fs_read": true,
    "fs_write_artifacts_only": true,
    "fs_write_workspace": true,
    "shell_exec": true,
    "git_write": false,
    "network_egress": false
  },
  "attached_skills": [
    { "id": "skl_laravel_security_audit", "version": "1.0.0", "sha256": "e3b0c442..." }
  ],
  "artifact_refs": ["artifacts/crd_019b6f10-0001-spec.md"],
  "recent_handoffs": [
    { "from_agent_id": "agt_pm_bowo", "outcome": "done", "summary": "Spec selesai." }
  ]
}
```

### 5.3 Handoff Output Contract (Sub-Agen -> Orchestrator)

```json
{
  "schema_version": "1.1",
  "outcome": "done",
  "summary": "Menambahkan middleware JWT dan unit test.",
  "artifacts": [{ "path": "artifacts/crd_019b6f10-0001.patch", "kind": "patch" }],
  "open_questions": [],
  "reject_reason": null,
  "requested_actions": [
    { "tool": "shell_exec", "command": "cargo test jwt", "requires_human_approval": false }
  ]
}
```

Nilai `outcome`: `"done"` | `"needs_revision"` | `"blocked"`.

### 5.4 Meta-Agent ("Susun dengan AI")

* **Input:** `project_id`, `prompt`, `connection_id`, `model`.
* **Output:** `draft_agent` (`name`, `role`, `responsibilities`, `policy`, `suggested_skill_ids`, `suggested_references`) — belum aktif sampai di-*save* user.

---

## 6. Policy Gate Decision Schema (`sakha-policy`)

```json
{
  "schema_version": "1.1",
  "decision": "require_approval",
  "reason": "Perintah git commit memerlukan konfirmasi manusia",
  "normalized_target": "D:/workspaces/sim-proyek-a",
  "effective_capabilities_ok": true,
  "requires_human_approval": true
}
```

Nilai `decision`: `"allow"` | `"deny"` | `"require_approval"`.

Keputusan approval ditentukan `sakha-policy`. Nilai `requires_human_approval` dari output agen diabaikan.

---

## 7. SQLite Schema (`~/Documents/Sakha/sakha.db`)

**Sumber data utama:** agen, *routing rule*, dan *concurrency* proyek ada di `team.json`. Card, run, approval, lock, koneksi, dan skill (termasuk *binding*) ada di SQLite. `agents[].skill_ids` diisi dari `agent_skills` saat ekspor. Folder skill dibedakan jika versi sama tetapi `sha256` berbeda.

```sql
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

CREATE TABLE IF NOT EXISTS connections (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    provider_kind TEXT NOT NULL,
    auth_mode TEXT NOT NULL CHECK (auth_mode IN ('api_key', 'oauth_pkce', 'device_code', 'none')),
    account_email TEXT,
    base_url TEXT NOT NULL,
    secret_ref TEXT,
    timeout_ms INTEGER NOT NULL DEFAULT 60000 CHECK (timeout_ms >= 1000),
    max_concurrent INTEGER NOT NULL DEFAULT 2 CHECK (max_concurrent >= 1),
    min_interval_ms INTEGER NOT NULL DEFAULT 0 CHECK (min_interval_ms >= 0),
    retry_json TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS skills (
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    source_type TEXT NOT NULL CHECK (source_type IN ('upload_file', 'upload_zip', 'github')),
    source_uri TEXT,
    git_ref TEXT,
    git_commit_sha TEXT,
    sha256 TEXT NOT NULL,
    requested_caps_json TEXT NOT NULL,
    manifest_json TEXT NOT NULL,
    local_dir TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (id, version, sha256)
);

CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    workspace_path TEXT NOT NULL,
    team_json_path TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS project_locks (
    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    holder_run_id TEXT,
    locked_until TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS agent_skills (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    skill_id TEXT NOT NULL,
    skill_version TEXT NOT NULL,
    skill_sha256 TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    PRIMARY KEY (project_id, agent_id, skill_id),
    FOREIGN KEY (skill_id, skill_version, skill_sha256)
        REFERENCES skills(id, version, sha256) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS cards (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    raw_brief TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL CHECK (
        status IN ('Backlog', 'Spec', 'Develop', 'Review', 'Blocked', 'Done')
    ),
    active_agent_id TEXT,
    reviewer_agent_id TEXT,
    attempt INTEGER NOT NULL DEFAULT 0 CHECK (attempt >= 0),
    max_attempts INTEGER NOT NULL DEFAULT 3 CHECK (max_attempts >= 1),
    last_reject_reason TEXT,
    source_channel TEXT NOT NULL DEFAULT 'desktop_ui',
    source_external_ref TEXT,
    idempotency_key TEXT,
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (project_id, idempotency_key)
);

CREATE INDEX IF NOT EXISTS idx_cards_project_status
    ON cards(project_id, status);

CREATE TABLE IF NOT EXISTS card_transitions (
    id TEXT PRIMARY KEY,
    card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    from_status TEXT NOT NULL,
    to_status TEXT NOT NULL,
    trigger_type TEXT NOT NULL CHECK (trigger_type IN ('orchestrator', 'user', 'gateway', 'policy_breaker')),
    reason TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS runs (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    connection_id TEXT REFERENCES connections(id) ON DELETE SET NULL,
    model_used TEXT NOT NULL,
    used_fallback INTEGER NOT NULL DEFAULT 0 CHECK (used_fallback IN (0, 1)),
    status TEXT NOT NULL CHECK (status IN ('queued', 'running', 'succeeded', 'failed', 'blocked')),
    handoff_output_json TEXT,
    policy_violations_json TEXT,
    tokens_in INTEGER,
    tokens_out INTEGER,
    error_message TEXT,
    started_at TEXT NOT NULL,
    finished_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_runs_card_started
    ON runs(card_id, started_at DESC);

CREATE TABLE IF NOT EXISTS approval_requests (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    tool_name TEXT NOT NULL,
    command_or_path TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'rejected')),
    decided_by TEXT,
    decided_at TEXT,
    created_at TEXT NOT NULL
);
```

---

## 8. Studio Video Animasi 3D — Kontrak JSON Scene (DRAFT)

> **Status:** DRAFT. Kontrak ini berlaku untuk Phase 5 (studio video animasi 3D) dan belum diimplementasi.

### 8.1 Konvensi
* Semua field menggunakan `snake_case` (Section 1).
* Semua path dalam `assets`, `voiceover`, dan `music` bersifat **relatif di dalam folder proyek** (mis. `assets/charakter.glb`, `voiceover/narasi.mp3`, `music/latar.mp3`), bukan path absolut atau path bebas di luar proyek.
* `schema_version` diisi dengan `"1.1"`.

### 8.2 Kontrak JSON Scene (5A — Template + JSON)

```json
{
  "schema_version": "1.1",
  "scene_id": "scn_01abc",
  "project_id": "proj_sim_proyek_a",
  "card_id": "crd_019b6f10-0001",
  "title": "Intro Produk 3D",
  "resolution": {
    "width": 1080,
    "height": 1920
  },
  "fps": 30,
  "duration_seconds": 15,
  "shots": [
    {
      "shot_id": "sh_001",
      "duration_seconds": 5,
      "threejs_scene": "tpl_karakter_intro",
      "camera": "cam_utama",
      "assets": ["assets/karakter.glb", "assets/environment.glb"],
      "voiceover": "voiceover/narasi_1.mp3",
      "subtitles": "subtitles/narasi_1.vtt",
      "music": "music/latar_intro.mp3"
    }
  ],
  "threejs_scene": "tpl_karakter_intro",
  "status": "draft"
}
```

* `threejs_scene` (5A) hanya berisi **ID template Three.js yang sudah terdaftar**, bukan kode atau path bebas. Kode scene yang ditulis agen (5B) tidak ada di sini dan hanya dijalankan di sandbox.
* `shots[]` berisi daftar shot dengan durasi, template scene, kamera, aset, voiceover, subtitle, dan musik per shot.
* `status`: `draft` | `preview_ready` | `approved` | `rendering` | `done` | `rejected`.

### 8.3 Kontrak Kode Scene Agen (5B — Versi Penuh, Sandbox)

Kode scene Three.js yang ditulis agen (5B) disimpan terpisah dari kontrak JSON di atas dan **tidak dieksekusi di luar sandbox**. Sandbox melarang akses Tauri IPC, filesystem, dan network.

### 8.4 Aturan Render
* Render (proses Node, Remotion + `@remotion/three`) menghasilkan MP4 1080×1920.
* Render wajib melewati `sakha-policy` dan mendapat *approval* user sebelum dieksekusi.
* Cek lisensi Remotion dan aset dilakukan sebelum distribusi.