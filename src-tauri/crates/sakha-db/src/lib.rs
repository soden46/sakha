// SQLite (sqlx), migrations, audit log

use std::path::Path;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};

pub async fn init_db(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let opts = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal);
    let pool = SqlitePool::connect_with(opts).await?;
    sqlx::migrate!().run(&pool).await?;
    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    async fn all_tables_exist(pool: &SqlitePool) -> bool {
        let expected = [
            "connections",
            "skills",
            "projects",
            "project_locks",
            "agent_skills",
            "cards",
            "card_transitions",
            "runs",
            "approval_requests",
        ];
        for table in &expected {
            let row: Option<(String,)> =
                sqlx::query_as("SELECT name FROM sqlite_master WHERE type='table' AND name=?1")
                    .bind(table)
                    .fetch_optional(pool)
                    .await
                    .unwrap();
            if row.is_none() {
                return false;
            }
        }
        true
    }

    #[tokio::test]
    async fn init_db_creates_file_and_runs_migration() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("sakha.db");
        let pool = init_db(&path).await.unwrap();
        assert!(path.exists());
        assert!(all_tables_exist(&pool).await);
        pool.close().await;
    }

    #[tokio::test]
    async fn init_db_idempotent_on_repeat() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("sakha.db");
        init_db(&path).await.unwrap();
        let pool = init_db(&path).await.unwrap();
        assert!(all_tables_exist(&pool).await);
        pool.close().await;
    }

    #[tokio::test]
    async fn foreign_keys_enforced() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("sakha.db");
        let pool = init_db(&path).await.unwrap();

        let project_exists: Option<(i64,)> =
            sqlx::query_as("SELECT COUNT(*) FROM projects WHERE id='proj_nonexistent'")
                .fetch_optional(&pool)
                .await
                .unwrap();
        assert_eq!(project_exists.unwrap().0, 0);

        let result = sqlx::query(
            "INSERT INTO cards (id, project_id, title, raw_brief, status, payload_json, created_at, updated_at) VALUES ('crd_1', 'proj_nonexistent', 't', '', 'Backlog', '{}', '2026-01-01', '2026-01-01')",
        )
        .execute(&pool)
        .await;
        assert!(result.is_err(), "insert with missing FK should be rejected");

        pool.close().await;
    }

    #[tokio::test]
    async fn same_skill_id_different_version_and_sha256_allowed() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("sakha.db");
        let pool = init_db(&path).await.unwrap();

        sqlx::query(
            "INSERT INTO skills (id, name, version, source_type, sha256, requested_caps_json, manifest_json, local_dir, created_at) VALUES ('skl_1', 'Skill A', '1.0.0', 'upload_file', 'aaa', '{}', '{}', 'dir1', '2026-01-01')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let result = sqlx::query(
            "INSERT INTO skills (id, name, version, source_type, sha256, requested_caps_json, manifest_json, local_dir, created_at) VALUES ('skl_1', 'Skill A', '2.0.0', 'upload_file', 'bbb', '{}', '{}', 'dir2', '2026-01-02')",
        )
        .execute(&pool)
        .await;
        assert!(
            result.is_ok(),
            "same id with different version+sha256 should be allowed"
        );

        pool.close().await;
    }
}
