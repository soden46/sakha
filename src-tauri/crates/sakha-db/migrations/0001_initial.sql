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
