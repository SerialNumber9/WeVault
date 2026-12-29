use crate::models::{
    AppSettings, CategoryStat, DashboardStats, FileCategory, FileRecord, FileRule, MigrationBatch,
    MonthlyStat, SearchFilter, SearchResult, SourceFacets,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, ToSql};
use std::path::Path;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone)]
pub struct UpsertFileInput {
    pub current_path: String,
    pub original_path: String,
    pub file_name: String,
    pub extension: String,
    pub category: String,
    pub size_bytes: u64,
    pub modified_at: i64,
    pub created_at: i64,
    pub location_status: String,
    pub source_account: String,
    pub source_channel: String,
    pub source_label: String,
    pub source_contact: Option<String>,
    pub source_chat_name: Option<String>,
    pub source_chat_type: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MigrationItemRow {
    pub id: i64,
    pub file_id: Option<i64>,
    pub src_path: String,
    pub dst_path: String,
    pub action: String,
    pub status: String,
}

impl Database {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("创建数据库目录失败: {}", e))?;
        }
        let conn = Connection::open(db_path).map_err(|e| format!("打开数据库失败: {}", e))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS files (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                current_path TEXT NOT NULL UNIQUE,
                original_path TEXT NOT NULL,
                file_name TEXT NOT NULL,
                extension TEXT NOT NULL,
                category TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                quick_hash TEXT,
                sha256 TEXT,
                modified_at INTEGER NOT NULL,
                created_at INTEGER NOT NULL,
                location_status TEXT NOT NULL,
                source_account TEXT NOT NULL,
                source_channel TEXT NOT NULL,
                source_label TEXT NOT NULL,
                source_contact TEXT,
                source_chat_name TEXT,
                source_chat_type TEXT,
                tags_json TEXT NOT NULL DEFAULT '[]',
                content_text TEXT,
                content_indexed INTEGER NOT NULL DEFAULT 0,
                archived_at INTEGER,
                batch_id TEXT,
                last_seen_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_files_sha256 ON files(sha256);
            CREATE INDEX IF NOT EXISTS idx_files_size ON files(size_bytes);
            CREATE INDEX IF NOT EXISTS idx_files_category ON files(category);
            CREATE INDEX IF NOT EXISTS idx_files_modified ON files(modified_at);
            CREATE INDEX IF NOT EXISTS idx_files_status ON files(location_status);
            CREATE INDEX IF NOT EXISTS idx_files_account ON files(source_account);

            CREATE TABLE IF NOT EXISTS migration_batches (
                batch_id TEXT PRIMARY KEY,
                created_at INTEGER NOT NULL,
                mode TEXT NOT NULL,
                trigger_source TEXT NOT NULL DEFAULT 'manual',
                overdue_days INTEGER NOT NULL,
                target_root TEXT NOT NULL,
                moved_count INTEGER NOT NULL DEFAULT 0,
                skipped_duplicate_count INTEGER NOT NULL DEFAULT 0,
                failed_count INTEGER NOT NULL DEFAULT 0,
                total_bytes INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'completed'
            );

            CREATE TABLE IF NOT EXISTS migration_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                batch_id TEXT NOT NULL,
                file_id INTEGER,
                src_path TEXT NOT NULL,
                dst_path TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                sha256 TEXT,
                action TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'done',
                error_msg TEXT,
                FOREIGN KEY(batch_id) REFERENCES migration_batches(batch_id)
            );

            CREATE INDEX IF NOT EXISTS idx_mig_items_batch ON migration_items(batch_id);

            CREATE TABLE IF NOT EXISTS app_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| format!("初始化数据库表结构失败: {}", e))?;

        // Safe schema migrations for existing v0.1 databases
        ensure_column(&conn, "files", "quick_hash", "TEXT")?;
        ensure_column(&conn, "files", "content_text", "TEXT")?;
        ensure_column(&conn, "files", "content_indexed", "INTEGER NOT NULL DEFAULT 0")?;
        ensure_column(
            &conn,
            "migration_batches",
            "trigger_source",
            "TEXT NOT NULL DEFAULT 'manual'",
        )?;

        // FTS5 full-text index (trigram tokenizer gives native CJK Chinese substring matching!)
        let _ = conn.execute_batch(
            "
            CREATE VIRTUAL TABLE IF NOT EXISTS files_fts USING fts5(
                file_name,
                source_label,
                content_text,
                content='files',
                content_rowid='id',
                tokenize='trigram'
            );

            CREATE TRIGGER IF NOT EXISTS files_ai AFTER INSERT ON files BEGIN
                INSERT INTO files_fts(rowid, file_name, source_label, content_text)
                VALUES (new.id, new.file_name, new.source_label, IFNULL(new.content_text, ''));
            END;

            CREATE TRIGGER IF NOT EXISTS files_ad AFTER DELETE ON files BEGIN
                INSERT INTO files_fts(files_fts, rowid, file_name, source_label, content_text)
                VALUES ('delete', old.id, old.file_name, old.source_label, IFNULL(old.content_text, ''));
            END;

            CREATE TRIGGER IF NOT EXISTS files_au AFTER UPDATE OF file_name, source_label, content_text ON files BEGIN
                INSERT INTO files_fts(files_fts, rowid, file_name, source_label, content_text)
                VALUES ('delete', old.id, old.file_name, old.source_label, IFNULL(old.content_text, ''));
                INSERT INTO files_fts(rowid, file_name, source_label, content_text)
                VALUES (new.id, new.file_name, new.source_label, IFNULL(new.content_text, ''));
            END;
            ",
        );

        // Rebuild FTS5 once if migrating an existing pre-FTS5 database
        let fts_ready: Option<String> = conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = 'fts5_initialized'",
                [],
                |row| row.get(0),
            )
            .optional()
            .unwrap_or(None);
        if fts_ready.is_none() {
            let _ = conn.execute("INSERT INTO files_fts(files_fts) VALUES('rebuild')", []);
            let _ = conn.execute(
                "INSERT INTO app_meta(key, value) VALUES('fts5_initialized', '1')
                 ON CONFLICT(key) DO UPDATE SET value = '1'",
                [],
            );
        }

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn load_settings(&self, fallback: AppSettings) -> Result<AppSettings, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = 'settings'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取设置失败: {}", e))?;

        match raw {
            Some(json) => serde_json::from_str(&json).or(Ok(fallback)),
            None => Ok(fallback),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| format!("序列化设置失败: {}", e))?;
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "INSERT INTO app_meta(key, value) VALUES('settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| format!("保存设置失败: {}", e))?;
        Ok(())
    }

    pub fn load_rules(&self, default_rules: Vec<FileRule>) -> Result<Vec<FileRule>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = 'file_rules'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取规则失败: {}", e))?;
        match raw {
            Some(json) => serde_json::from_str(&json).or(Ok(default_rules)),
            None => Ok(default_rules),
        }
    }

    pub fn save_rules(&self, rules: &[FileRule]) -> Result<(), String> {
        let json = serde_json::to_string(rules).map_err(|e| format!("序列化规则失败: {}", e))?;
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "INSERT INTO app_meta(key, value) VALUES('file_rules', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| format!("保存规则失败: {}", e))?;
        Ok(())
    }

    pub fn set_meta_i64(&self, key: &str, ts: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "INSERT INTO app_meta(key, value) VALUES(?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, ts.to_string()],
        )
        .map_err(|e| format!("写入元数据失败: {}", e))?;
        Ok(())
    }

    pub fn get_meta_i64(&self, key: &str) -> Result<Option<i64>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取元数据失败: {}", e))?;
        Ok(raw.and_then(|v| v.parse::<i64>().ok()))
    }

    pub fn set_last_scan_at(&self, ts: i64) -> Result<(), String> {
        self.set_meta_i64("last_scan_at", ts)
    }

    pub fn get_last_scan_at(&self) -> Result<Option<i64>, String> {
        self.get_meta_i64("last_scan_at")
    }

    /// Upserts a scanned file. Returns `(file_id, is_new, changed)`.
    pub fn upsert_scanned_file(
        &self,
        input: &UpsertFileInput,
        scan_ts: i64,
    ) -> Result<(i64, bool, bool), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        struct ExistingFileRow {
            id: i64,
            old_size: i64,
            old_mtime: i64,
            old_qhash: Option<String>,
            old_hash: Option<String>,
        }
        let existing: Option<ExistingFileRow> = conn
            .query_row(
                "SELECT id, size_bytes, modified_at, quick_hash, sha256 FROM files WHERE current_path = ?1",
                params![input.current_path],
                |row| {
                    Ok(ExistingFileRow {
                        id: row.get(0)?,
                        old_size: row.get(1)?,
                        old_mtime: row.get(2)?,
                        old_qhash: row.get(3)?,
                        old_hash: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|e| format!("查询文件失败: {}", e))?;

        if let Some(ExistingFileRow {
            id,
            old_size,
            old_mtime,
            old_qhash,
            old_hash,
        }) = existing
        {
            let changed = old_size != input.size_bytes as i64 || old_mtime != input.modified_at;
            let keep_qhash = if changed { None } else { old_qhash };
            let keep_hash = if changed { None } else { old_hash };
            let reset_content = if changed { 0i64 } else { 1i64 };

            conn.execute(
                "UPDATE files SET
                    file_name = ?1,
                    extension = ?2,
                    category = ?3,
                    size_bytes = ?4,
                    quick_hash = ?5,
                    sha256 = ?6,
                    modified_at = ?7,
                    created_at = ?8,
                    location_status = ?9,
                    source_account = CASE WHEN source_account = 'archive' AND ?10 != 'archive' THEN ?10 ELSE source_account END,
                    source_channel = CASE WHEN source_channel = 'archive' AND ?11 != 'archive' THEN ?11 ELSE source_channel END,
                    source_label = CASE WHEN source_label = '归档库' AND ?12 != '归档库' THEN ?12 ELSE source_label END,
                    content_indexed = CASE WHEN ?13 = 0 THEN 0 ELSE content_indexed END,
                    last_seen_at = ?14
                 WHERE id = ?15",
                params![
                    input.file_name,
                    input.extension,
                    input.category,
                    input.size_bytes as i64,
                    keep_qhash,
                    keep_hash,
                    input.modified_at,
                    input.created_at,
                    input.location_status,
                    input.source_account,
                    input.source_channel,
                    input.source_label,
                    reset_content,
                    scan_ts,
                    id,
                ],
            )
            .map_err(|e| format!("更新文件记录失败: {}", e))?;
            Ok((id, false, changed))
        } else {
            conn.execute(
                "INSERT INTO files (
                    current_path, original_path, file_name, extension, category,
                    size_bytes, quick_hash, sha256, modified_at, created_at, location_status,
                    source_account, source_channel, source_label,
                    source_contact, source_chat_name, source_chat_type,
                    tags_json, content_text, content_indexed, last_seen_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, '[]', NULL, 0, ?16)",
                params![
                    input.current_path,
                    input.original_path,
                    input.file_name,
                    input.extension,
                    input.category,
                    input.size_bytes as i64,
                    input.modified_at,
                    input.created_at,
                    input.location_status,
                    input.source_account,
                    input.source_channel,
                    input.source_label,
                    input.source_contact,
                    input.source_chat_name,
                    input.source_chat_type,
                    scan_ts,
                ],
            )
            .map_err(|e| format!("插入文件记录失败: {}", e))?;
            let id = conn.last_insert_rowid();
            Ok((id, true, true))
        }
    }

    pub fn remove_unseen_in_statuses(
        &self,
        statuses: &[&str],
        scan_ts: i64,
    ) -> Result<usize, String> {
        if statuses.is_empty() {
            return Ok(0);
        }
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let placeholders = statuses.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let sql = format!(
            "DELETE FROM files WHERE location_status IN ({}) AND last_seen_at < ?",
            placeholders
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("清理失效索引失败: {}", e))?;
        let mut args: Vec<&dyn ToSql> = statuses.iter().map(|s| s as &dyn ToSql).collect();
        args.push(&scan_ts);
        let deleted = stmt
            .execute(args.as_slice())
            .map_err(|e| format!("执行清理失效索引失败: {}", e))?;
        Ok(deleted)
    }

    pub fn update_file_hashes(
        &self,
        current_path: &str,
        quick_hash: Option<&str>,
        sha256: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "UPDATE files SET
                quick_hash = COALESCE(?1, quick_hash),
                sha256 = COALESCE(?2, sha256)
             WHERE current_path = ?3",
            params![quick_hash, sha256, current_path],
        )
        .map_err(|e| format!("更新文件哈希失败: {}", e))?;
        Ok(())
    }

    pub fn update_file_hash(&self, current_path: &str, sha256: &str) -> Result<(), String> {
        self.update_file_hashes(current_path, None, Some(sha256))
    }

    pub fn update_file_content(
        &self,
        file_id: i64,
        content_text: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "UPDATE files SET content_text = ?1, content_indexed = 1 WHERE id = ?2",
            params![content_text, file_id],
        )
        .map_err(|e| format!("更新正文索引失败: {}", e))?;
        Ok(())
    }

    /// Returns files that need a quick_hash (stage 1) or full sha256 (stage 2: small files OR colliding sizes/quick_hashes).
    pub fn list_files_needing_quick_hash(&self) -> Result<Vec<(String, u64)>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT current_path, size_bytes FROM files
                 WHERE quick_hash IS NULL AND location_status != 'quarantined'",
            )
            .map_err(|e| format!("查询待快检哈希文件失败: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
            })
            .map_err(|e| e.to_string())?;
        let mut res = Vec::new();
        for r in rows {
            res.push(r.map_err(|e| e.to_string())?);
        }
        Ok(res)
    }

    /// Lists active files needing full SHA-256: either <= 32 MB or colliding with another file's `quick_hash` + `size_bytes`.
    pub fn list_files_needing_full_sha256(&self, small_file_limit: u64) -> Result<Vec<(String, u64)>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT f.current_path, f.size_bytes
                 FROM files f
                 WHERE f.sha256 IS NULL
                   AND f.location_status != 'quarantined'
                   AND (
                       f.size_bytes <= ?1
                       OR f.quick_hash IN (
                           SELECT quick_hash FROM files
                           WHERE quick_hash IS NOT NULL AND location_status != 'quarantined' AND size_bytes > 0
                           GROUP BY quick_hash HAVING COUNT(*) > 1
                       )
                   )",
            )
            .map_err(|e| format!("查询待全量哈希文件失败: {}", e))?;
        let rows = stmt
            .query_map(params![small_file_limit as i64], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
            })
            .map_err(|e| e.to_string())?;
        let mut res = Vec::new();
        for r in rows {
            res.push(r.map_err(|e| e.to_string())?);
        }
        Ok(res)
    }

    pub fn list_files_needing_content_index(&self) -> Result<Vec<(i64, String, String, u64)>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, current_path, extension, size_bytes FROM files
                 WHERE content_indexed = 0
                   AND location_status != 'quarantined'
                   AND extension IN ('txt','md','csv','tsv','json','xml','html','htm','log','yaml','yml','toml','ini','docx','xlsx','pptx','pdf')",
            )
            .map_err(|e| format!("查询待正文索引文件失败: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)? as u64,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut res = Vec::new();
        for r in rows {
            res.push(r.map_err(|e| e.to_string())?);
        }
        Ok(res)
    }

    pub fn list_all_active_files(&self) -> Result<Vec<FileRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, current_path, original_path, file_name, extension, category,
                        size_bytes, quick_hash, sha256, modified_at, created_at, location_status,
                        source_account, source_channel, source_label,
                        source_contact, source_chat_name, source_chat_type,
                        tags_json, content_text, archived_at, batch_id
                 FROM files WHERE location_status != 'quarantined'",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |row| map_file_row(row, None)).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn list_quarantined_files(&self) -> Result<Vec<FileRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, current_path, original_path, file_name, extension, category,
                        size_bytes, quick_hash, sha256, modified_at, created_at, location_status,
                        source_account, source_channel, source_label,
                        source_contact, source_chat_name, source_chat_type,
                        tags_json, content_text, archived_at, batch_id
                 FROM files WHERE location_status = 'quarantined' ORDER BY modified_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |row| map_file_row(row, None)).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn search_files(&self, filter: &SearchFilter) -> Result<SearchResult, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;

        let mut clauses: Vec<String> = Vec::new();
        let mut values: Vec<Box<dyn ToSql>> = Vec::new();
        let include_content = filter.search_content.unwrap_or(true);
        let trimmed_query = filter
            .query
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        if let Some(ref status) = filter.location_status {
            if !status.is_empty() && status != "all" {
                clauses.push("f.location_status = ?".to_string());
                values.push(Box::new(status.clone()));
            } else {
                clauses.push("f.location_status != 'quarantined'".to_string());
            }
        } else {
            clauses.push("f.location_status != 'quarantined'".to_string());
        }

        if let Some(ref q) = trimmed_query {
            let pattern = format!("%{}%", q);
            let char_len = q.chars().count();
            if include_content && char_len >= 3 {
                // Use FTS5 trigram index for blazing-fast CJK & ASCII substring search,
                // OR fallback LIKE on tags/extension/contact
                let fts_escaped = format!("\"{}\"", q.replace('"', "\"\""));
                clauses.push(
                    "(f.id IN (SELECT rowid FROM files_fts WHERE files_fts MATCH ?) OR f.file_name LIKE ? OR f.source_label LIKE ? OR f.tags_json LIKE ? OR f.extension LIKE ? OR IFNULL(f.source_chat_name,'') LIKE ? OR IFNULL(f.source_contact,'') LIKE ?)".to_string(),
                );
                values.push(Box::new(fts_escaped));
                for _ in 0..6 {
                    values.push(Box::new(pattern.clone()));
                }
            } else if include_content {
                clauses.push(
                    "(f.file_name LIKE ? OR f.source_label LIKE ? OR f.tags_json LIKE ? OR f.extension LIKE ? OR IFNULL(f.content_text,'') LIKE ? OR IFNULL(f.source_chat_name,'') LIKE ? OR IFNULL(f.source_contact,'') LIKE ?)".to_string(),
                );
                for _ in 0..7 {
                    values.push(Box::new(pattern.clone()));
                }
            } else {
                clauses.push(
                    "(f.file_name LIKE ? OR f.source_label LIKE ? OR f.tags_json LIKE ? OR f.extension LIKE ? OR IFNULL(f.source_chat_name,'') LIKE ? OR IFNULL(f.source_contact,'') LIKE ?)".to_string(),
                );
                for _ in 0..6 {
                    values.push(Box::new(pattern.clone()));
                }
            }
        }

        if let Some(ref cat) = filter.category {
            if !cat.is_empty() && cat != "all" {
                clauses.push("f.category = ?".to_string());
                values.push(Box::new(cat.clone()));
            }
        }

        if let Some(ref acc) = filter.source_account {
            if !acc.is_empty() && acc != "all" {
                clauses.push("f.source_account = ?".to_string());
                values.push(Box::new(acc.clone()));
            }
        }

        if let Some(ref ch) = filter.source_channel {
            if !ch.is_empty() && ch != "all" {
                clauses.push("f.source_channel = ?".to_string());
                values.push(Box::new(ch.clone()));
            }
        }

        if let Some(ref lbl) = filter.source_label {
            if !lbl.is_empty() && lbl != "all" {
                clauses.push("f.source_label = ?".to_string());
                values.push(Box::new(lbl.clone()));
            }
        }

        if let Some(ref tag) = filter.tag {
            let t = tag.trim();
            if !t.is_empty() && t != "all" {
                clauses.push("f.tags_json LIKE ?".to_string());
                values.push(Box::new(format!("%\"{}\"%", t)));
            }
        }

        if let Some(t_from) = filter.time_from {
            clauses.push("f.modified_at >= ?".to_string());
            values.push(Box::new(t_from));
        }

        if let Some(t_to) = filter.time_to {
            clauses.push("f.modified_at <= ?".to_string());
            values.push(Box::new(t_to));
        }

        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };

        let count_sql = format!(
            "SELECT COUNT(*), IFNULL(SUM(f.size_bytes), 0) FROM files f {}",
            where_sql
        );
        let param_refs: Vec<&dyn ToSql> = values.iter().map(|v| v.as_ref()).collect();
        let (total, total_size): (usize, u64) = conn
            .query_row(&count_sql, param_refs.as_slice(), |row| {
                Ok((row.get::<_, i64>(0)? as usize, row.get::<_, i64>(1)? as u64))
            })
            .map_err(|e| format!("统计查询结果失败: {}", e))?;

        let order_col = match filter.sort_by.as_deref() {
            Some("size_bytes") => "f.size_bytes",
            Some("file_name") => "f.file_name COLLATE NOCASE",
            _ => "f.modified_at",
        };
        let order_dir = match filter.sort_dir.as_deref() {
            Some("asc") => "ASC",
            _ => "DESC",
        };

        let limit = filter.limit.unwrap_or(100).min(1000) as i64;
        let offset = filter.offset.unwrap_or(0) as i64;

        let list_sql = format!(
            "SELECT f.id, f.current_path, f.original_path, f.file_name, f.extension, f.category,
                    f.size_bytes, f.quick_hash, f.sha256, f.modified_at, f.created_at, f.location_status,
                    f.source_account, f.source_channel, f.source_label,
                    f.source_contact, f.source_chat_name, f.source_chat_type,
                    f.tags_json, f.content_text, f.archived_at, f.batch_id
             FROM files f {} ORDER BY {} {} LIMIT ? OFFSET ?",
            where_sql, order_col, order_dir
        );

        let mut list_params: Vec<&dyn ToSql> = values.iter().map(|v| v.as_ref()).collect();
        list_params.push(&limit);
        list_params.push(&offset);

        let mut stmt = conn
            .prepare(&list_sql)
            .map_err(|e| format!("准备查询语句失败: {}", e))?;
        let q_ref = trimmed_query.as_deref();
        let rows = stmt
            .query_map(list_params.as_slice(), |row| map_file_row(row, q_ref))
            .map_err(|e| format!("查询文件列表失败: {}", e))?;

        let mut items = Vec::new();
        for r in rows {
            items.push(r.map_err(|e| e.to_string())?);
        }

        Ok(SearchResult {
            items,
            total,
            total_size,
        })
    }

    pub fn get_file_by_id(&self, id: i64) -> Result<Option<FileRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.query_row(
            "SELECT id, current_path, original_path, file_name, extension, category,
                    size_bytes, quick_hash, sha256, modified_at, created_at, location_status,
                    source_account, source_channel, source_label,
                    source_contact, source_chat_name, source_chat_type,
                    tags_json, content_text, archived_at, batch_id
             FROM files WHERE id = ?1",
            params![id],
            |row| map_file_row(row, None),
        )
        .optional()
        .map_err(|e| format!("查询文件详情失败: {}", e))
    }

    pub fn count_duplicates_for_hash(&self, sha256: &str) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let cnt: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM files WHERE sha256 = ?1 AND location_status IN ('wechat','archived')",
                params![sha256],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(cnt.saturating_sub(1) as usize)
    }

    pub fn get_source_facets(&self) -> Result<SourceFacets, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;

        let mut accounts = Vec::new();
        {
            let mut stmt = conn
                .prepare("SELECT DISTINCT source_account FROM files WHERE location_status != 'quarantined' ORDER BY source_account")
                .map_err(|e| e.to_string())?;
            for r in stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| e.to_string())?
            {
                accounts.push(r.map_err(|e| e.to_string())?);
            }
        }

        let mut labels = Vec::new();
        {
            let mut stmt = conn
                .prepare("SELECT DISTINCT source_label FROM files WHERE location_status != 'quarantined' ORDER BY source_label")
                .map_err(|e| e.to_string())?;
            for r in stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| e.to_string())?
            {
                labels.push(r.map_err(|e| e.to_string())?);
            }
        }

        let mut tag_set = std::collections::BTreeSet::new();
        {
            let mut stmt = conn
                .prepare("SELECT tags_json FROM files WHERE location_status != 'quarantined' AND tags_json != '[]'")
                .map_err(|e| e.to_string())?;
            for raw in stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| e.to_string())?
                .flatten()
            {
                if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&raw) {
                    for t in parsed {
                        if !t.trim().is_empty() {
                            tag_set.insert(t);
                        }
                    }
                }
            }
        }

        Ok(SourceFacets {
            accounts,
            labels,
            tags: tag_set.into_iter().collect(),
        })
    }

    pub fn update_file_metadata(
        &self,
        file_id: i64,
        source_label: Option<String>,
        tags: Option<Vec<String>>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        if let Some(label) = source_label {
            if !label.trim().is_empty() {
                conn.execute(
                    "UPDATE files SET source_label = ?1 WHERE id = ?2",
                    params![label.trim(), file_id],
                )
                .map_err(|e| format!("更新来源标签失败: {}", e))?;
            }
        }
        if let Some(tag_list) = tags {
            let mut cleaned: Vec<String> = Vec::new();
            for t in tag_list {
                let s = t.trim().to_string();
                if !s.is_empty() && !cleaned.contains(&s) {
                    cleaned.push(s);
                }
            }
            let json = serde_json::to_string(&cleaned).unwrap_or_else(|_| "[]".to_string());
            conn.execute(
                "UPDATE files SET tags_json = ?1 WHERE id = ?2",
                params![json, file_id],
            )
            .map_err(|e| format!("更新标签失败: {}", e))?;
        }
        Ok(())
    }

    pub fn batch_update_metadata(
        &self,
        file_ids: &[i64],
        source_label: Option<&str>,
        add_tags: &[String],
    ) -> Result<usize, String> {
        let mut updated = 0usize;
        for &fid in file_ids {
            if let Some(rec) = self.get_file_by_id(fid)? {
                let mut merged = rec.tags;
                for t in add_tags {
                    let s = t.trim().to_string();
                    if !s.is_empty() && !merged.contains(&s) {
                        merged.push(s);
                    }
                }
                let next_label = source_label
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                self.update_file_metadata(fid, next_label, Some(merged))?;
                updated += 1;
            }
        }
        Ok(updated)
    }

    pub fn list_overdue_wechat_files(
        &self,
        cutoff_ts: i64,
        include_videos: bool,
        account_filter: Option<&str>,
    ) -> Result<Vec<FileRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut sql = String::from(
            "SELECT id, current_path, original_path, file_name, extension, category,
                    size_bytes, quick_hash, sha256, modified_at, created_at, location_status,
                    source_account, source_channel, source_label,
                    source_contact, source_chat_name, source_chat_type,
                    tags_json, content_text, archived_at, batch_id
             FROM files
             WHERE location_status = 'wechat' AND modified_at <= ?",
        );
        let mut values: Vec<Box<dyn ToSql>> = vec![Box::new(cutoff_ts)];
        if !include_videos {
            sql.push_str(" AND source_channel != 'chat_video'");
        }
        if let Some(acc) = account_filter {
            if !acc.is_empty() && acc != "all" {
                sql.push_str(" AND source_account = ?");
                values.push(Box::new(acc.to_string()));
            }
        }
        sql.push_str(" ORDER BY modified_at ASC");

        let refs: Vec<&dyn ToSql> = values.iter().map(|v| v.as_ref()).collect();
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(refs.as_slice(), |row| map_file_row(row, None))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn find_archived_by_sha256(&self, sha256: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.query_row(
            "SELECT current_path FROM files WHERE location_status = 'archived' AND sha256 = ?1 LIMIT 1",
            params![sha256],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("查询归档去重失败: {}", e))
    }

    pub fn list_active_hashed_files(&self, scope: &str) -> Result<Vec<FileRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let status_clause = match scope {
            "wechat" => "location_status = 'wechat'",
            "archived" => "location_status = 'archived'",
            _ => "location_status IN ('wechat', 'archived')",
        };
        let sql = format!(
            "SELECT id, current_path, original_path, file_name, extension, category,
                    size_bytes, quick_hash, sha256, modified_at, created_at, location_status,
                    source_account, source_channel, source_label,
                    source_contact, source_chat_name, source_chat_type,
                    tags_json, content_text, archived_at, batch_id
             FROM files
             WHERE {} AND sha256 IS NOT NULL AND size_bytes > 0
             ORDER BY size_bytes DESC",
            status_clause
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| map_file_row(row, None))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn mark_file_moved_to_archive(
        &self,
        file_id: i64,
        new_path: &str,
        batch_id: &str,
        archived_at: i64,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "UPDATE files SET
                current_path = ?1,
                location_status = 'archived',
                archived_at = ?2,
                batch_id = ?3,
                last_seen_at = ?2
             WHERE id = ?4",
            params![new_path, archived_at, batch_id, file_id],
        )
        .map_err(|e| format!("更新归档记录失败: {}", e))?;
        Ok(())
    }

    pub fn insert_archived_copy_record(
        &self,
        src: &FileRecord,
        new_path: &str,
        batch_id: &str,
        archived_at: i64,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let tags_json = serde_json::to_string(&src.tags).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "INSERT OR REPLACE INTO files (
                current_path, original_path, file_name, extension, category,
                size_bytes, quick_hash, sha256, modified_at, created_at, location_status,
                source_account, source_channel, source_label,
                source_contact, source_chat_name, source_chat_type,
                tags_json, content_text, content_indexed, archived_at, batch_id, last_seen_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'archived', ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, 1, ?19, ?20, ?19)",
            params![
                new_path,
                src.original_path,
                src.file_name,
                src.extension,
                src.category,
                src.size_bytes as i64,
                src.quick_hash,
                src.sha256,
                src.modified_at,
                src.created_at,
                src.source_account,
                src.source_channel,
                src.source_label,
                src.source_contact,
                src.source_chat_name,
                src.source_chat_type,
                tags_json,
                src.content_snippet,
                archived_at,
                batch_id,
            ],
        )
        .map_err(|e| format!("写入复制归档记录失败: {}", e))?;
        Ok(())
    }

    pub fn mark_file_quarantined(&self, file_id: i64, quarantine_path: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "UPDATE files SET current_path = ?1, location_status = 'quarantined' WHERE id = ?2",
            params![quarantine_path, file_id],
        )
        .map_err(|e| format!("更新隔离状态失败: {}", e))?;
        Ok(())
    }

    pub fn delete_file_record(&self, file_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute("DELETE FROM files WHERE id = ?1", params![file_id])
            .map_err(|e| format!("删除索引记录失败: {}", e))?;
        Ok(())
    }

    pub fn mark_file_restored(&self, file_id: i64, restored_path: &str, status: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "UPDATE files SET
                current_path = ?1,
                location_status = ?2,
                archived_at = CASE WHEN ?2 = 'wechat' THEN NULL ELSE archived_at END,
                batch_id = CASE WHEN ?2 = 'wechat' THEN NULL ELSE batch_id END,
                last_seen_at = ?3
             WHERE id = ?4",
            params![restored_path, status, Utc::now().timestamp(), file_id],
        )
        .map_err(|e| format!("更新还原记录失败: {}", e))?;
        Ok(())
    }

    pub fn mark_file_restored_to_wechat(&self, file_id: i64, original_path: &str) -> Result<(), String> {
        self.mark_file_restored(file_id, original_path, "wechat")
    }

    pub fn create_migration_batch(&self, batch: &MigrationBatch) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "INSERT INTO migration_batches (
                batch_id, created_at, mode, trigger_source, overdue_days, target_root,
                moved_count, skipped_duplicate_count, failed_count, total_bytes, status
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                batch.batch_id,
                batch.created_at,
                batch.mode,
                batch.trigger_source,
                batch.overdue_days as i64,
                batch.target_root,
                batch.moved_count as i64,
                batch.skipped_duplicate_count as i64,
                batch.failed_count as i64,
                batch.total_bytes as i64,
                batch.status,
            ],
        )
        .map_err(|e| format!("创建迁移批次失败: {}", e))?;
        Ok(())
    }

    pub fn update_migration_batch_summary(&self, batch: &MigrationBatch) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "UPDATE migration_batches SET
                moved_count = ?1,
                skipped_duplicate_count = ?2,
                failed_count = ?3,
                total_bytes = ?4,
                status = ?5
             WHERE batch_id = ?6",
            params![
                batch.moved_count as i64,
                batch.skipped_duplicate_count as i64,
                batch.failed_count as i64,
                batch.total_bytes as i64,
                batch.status,
                batch.batch_id,
            ],
        )
        .map_err(|e| format!("更新迁移批次统计失败: {}", e))?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_migration_item(
        &self,
        batch_id: &str,
        file_id: Option<i64>,
        src_path: &str,
        dst_path: &str,
        size_bytes: u64,
        sha256: Option<&str>,
        action: &str,
        status: &str,
        error_msg: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "INSERT INTO migration_items (
                batch_id, file_id, src_path, dst_path, size_bytes, sha256, action, status, error_msg
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                batch_id,
                file_id,
                src_path,
                dst_path,
                size_bytes as i64,
                sha256,
                action,
                status,
                error_msg,
            ],
        )
        .map_err(|e| format!("记录迁移明细失败: {}", e))?;
        Ok(())
    }

    pub fn list_migration_batches(&self, limit: usize) -> Result<Vec<MigrationBatch>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT batch_id, created_at, mode, trigger_source, overdue_days, target_root,
                        moved_count, skipped_duplicate_count, failed_count, total_bytes, status
                 FROM migration_batches ORDER BY created_at DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(MigrationBatch {
                    batch_id: row.get(0)?,
                    created_at: row.get(1)?,
                    mode: row.get(2)?,
                    trigger_source: row.get(3)?,
                    overdue_days: row.get::<_, i64>(4)? as u32,
                    target_root: row.get(5)?,
                    moved_count: row.get::<_, i64>(6)? as usize,
                    skipped_duplicate_count: row.get::<_, i64>(7)? as usize,
                    failed_count: row.get::<_, i64>(8)? as usize,
                    total_bytes: row.get::<_, i64>(9)? as u64,
                    status: row.get(10)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn list_batch_items(&self, batch_id: &str) -> Result<Vec<MigrationItemRow>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, file_id, src_path, dst_path, action, status
                 FROM migration_items WHERE batch_id = ?1 ORDER BY id ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![batch_id], |row| {
                Ok(MigrationItemRow {
                    id: row.get(0)?,
                    file_id: row.get(1)?,
                    src_path: row.get(2)?,
                    dst_path: row.get(3)?,
                    action: row.get(4)?,
                    status: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn update_migration_item_status(&self, item_id: i64, status: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "UPDATE migration_items SET status = ?1 WHERE id = ?2",
            params![status, item_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn mark_batch_rolled_back(&self, batch_id: &str, status: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "UPDATE migration_batches SET status = ?1 WHERE batch_id = ?2",
            params![status, batch_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_dashboard_stats(
        &self,
        overdue_days: u32,
        include_videos: bool,
    ) -> Result<DashboardStats, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let cutoff_ts = Utc::now().timestamp() - (overdue_days as i64) * 86400;

        let (wechat_files, wechat_size): (usize, u64) = conn
            .query_row(
                "SELECT COUNT(*), IFNULL(SUM(size_bytes), 0) FROM files WHERE location_status = 'wechat'",
                [],
                |row| Ok((row.get::<_, i64>(0)? as usize, row.get::<_, i64>(1)? as u64)),
            )
            .map_err(|e| e.to_string())?;

        let (archived_files, archived_size): (usize, u64) = conn
            .query_row(
                "SELECT COUNT(*), IFNULL(SUM(size_bytes), 0) FROM files WHERE location_status = 'archived'",
                [],
                |row| Ok((row.get::<_, i64>(0)? as usize, row.get::<_, i64>(1)? as u64)),
            )
            .map_err(|e| e.to_string())?;

        let (quarantined_files, quarantined_size): (usize, u64) = conn
            .query_row(
                "SELECT COUNT(*), IFNULL(SUM(size_bytes), 0) FROM files WHERE location_status = 'quarantined'",
                [],
                |row| Ok((row.get::<_, i64>(0)? as usize, row.get::<_, i64>(1)? as u64)),
            )
            .map_err(|e| e.to_string())?;

        let content_indexed_files: usize = conn
            .query_row(
                "SELECT COUNT(*) FROM files WHERE content_text IS NOT NULL AND content_text != '' AND location_status != 'quarantined'",
                [],
                |row| Ok(row.get::<_, i64>(0)? as usize),
            )
            .map_err(|e| e.to_string())?;

        let overdue_sql = if include_videos {
            "SELECT COUNT(*), IFNULL(SUM(size_bytes), 0) FROM files WHERE location_status = 'wechat' AND modified_at <= ?1"
        } else {
            "SELECT COUNT(*), IFNULL(SUM(size_bytes), 0) FROM files WHERE location_status = 'wechat' AND source_channel != 'chat_video' AND modified_at <= ?1"
        };
        let (overdue_files, overdue_size): (usize, u64) = conn
            .query_row(overdue_sql, params![cutoff_ts], |row| {
                Ok((row.get::<_, i64>(0)? as usize, row.get::<_, i64>(1)? as u64))
            })
            .map_err(|e| e.to_string())?;

        let (duplicate_groups, duplicate_reclaimable_size): (usize, u64) = conn
            .query_row(
                "SELECT COUNT(*), IFNULL(SUM((cnt - 1) * sz), 0) FROM (
                    SELECT sha256, COUNT(*) AS cnt, MAX(size_bytes) AS sz
                    FROM files
                    WHERE location_status IN ('wechat', 'archived') AND sha256 IS NOT NULL AND size_bytes > 0
                    GROUP BY sha256
                    HAVING COUNT(*) > 1
                )",
                [],
                |row| Ok((row.get::<_, i64>(0)? as usize, row.get::<_, i64>(1)? as u64)),
            )
            .map_err(|e| e.to_string())?;

        let mut categories = Vec::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT category, COUNT(*), IFNULL(SUM(size_bytes), 0)
                     FROM files
                     WHERE location_status IN ('wechat', 'archived')
                     GROUP BY category
                     ORDER BY SUM(size_bytes) DESC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| {
                    let cat: String = row.get(0)?;
                    Ok(CategoryStat {
                        label: FileCategory::label_from_key(&cat).to_string(),
                        category: cat,
                        count: row.get::<_, i64>(1)? as usize,
                        total_size: row.get::<_, i64>(2)? as u64,
                    })
                })
                .map_err(|e| e.to_string())?;
            for r in rows {
                categories.push(r.map_err(|e| e.to_string())?);
            }
        }

        // Last 12 active months storage trend
        let mut monthly_trend = Vec::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT strftime('%Y-%m', modified_at, 'unixepoch', 'localtime') AS ym,
                            SUM(CASE WHEN location_status = 'wechat' THEN size_bytes ELSE 0 END) AS wb,
                            SUM(CASE WHEN location_status = 'archived' THEN size_bytes ELSE 0 END) AS ab,
                            COUNT(*) AS cnt
                     FROM files
                     WHERE location_status IN ('wechat', 'archived')
                     GROUP BY ym
                     ORDER BY ym DESC
                     LIMIT 12",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(MonthlyStat {
                        month: row
                            .get::<_, Option<String>>(0)?
                            .unwrap_or_else(|| "未知".to_string()),
                        wechat_bytes: row.get::<_, i64>(1)? as u64,
                        archived_bytes: row.get::<_, i64>(2)? as u64,
                        file_count: row.get::<_, i64>(3)? as usize,
                    })
                })
                .map_err(|e| e.to_string())?;
            for r in rows {
                monthly_trend.push(r.map_err(|e| e.to_string())?);
            }
        }
        monthly_trend.reverse();

        // Top 8 largest files for Dashboard "Big File Hunter"
        let mut top_largest_files = Vec::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT id, current_path, original_path, file_name, extension, category,
                            size_bytes, quick_hash, sha256, modified_at, created_at, location_status,
                            source_account, source_channel, source_label,
                            source_contact, source_chat_name, source_chat_type,
                            tags_json, content_text, archived_at, batch_id
                     FROM files
                     WHERE location_status IN ('wechat', 'archived')
                     ORDER BY size_bytes DESC
                     LIMIT 8",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| map_file_row(row, None))
                .map_err(|e| e.to_string())?;
            for r in rows {
                top_largest_files.push(r.map_err(|e| e.to_string())?);
            }
        }

        drop(conn);
        let last_scan_at = self.get_last_scan_at()?;
        let last_auto_archive_at = self.get_meta_i64("last_auto_archive_at")?;

        Ok(DashboardStats {
            total_files: wechat_files + archived_files,
            total_size: wechat_size + archived_size,
            wechat_files,
            wechat_size,
            archived_files,
            archived_size,
            quarantined_files,
            quarantined_size,
            overdue_files,
            overdue_size,
            duplicate_groups,
            duplicate_reclaimable_size,
            content_indexed_files,
            categories,
            monthly_trend,
            top_largest_files,
            last_scan_at,
            last_auto_archive_at,
        })
    }
}

fn ensure_column(conn: &Connection, table: &str, col: &str, col_def: &str) -> Result<(), String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({})", table))
        .map_err(|e| e.to_string())?;
    let cols: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    if !cols.iter().any(|c| c.eq_ignore_ascii_case(col)) {
        conn.execute(
            &format!("ALTER TABLE {} ADD COLUMN {} {}", table, col, col_def),
            [],
        )
        .map_err(|e| format!("迁移字段 {}.{} 失败: {}", table, col, e))?;
    }
    Ok(())
}

fn extract_match_snippet(content: Option<&str>, query: Option<&str>) -> Option<String> {
    let text = content?.trim();
    if text.is_empty() {
        return None;
    }
    let q = query?.trim();
    if q.is_empty() {
        return None;
    }
    let lower_text = text.to_lowercase();
    let lower_q = q.to_lowercase();
    let byte_pos = lower_text.find(&lower_q)?;

    // Always compute char index on `lower_text` (guaranteed valid UTF-8 boundary)
    let char_idx = lower_text[..byte_pos].chars().count();
    let chars: Vec<char> = text.chars().collect();
    let safe_idx = char_idx.min(chars.len());
    let start = safe_idx.saturating_sub(28);
    let end = (safe_idx + q.chars().count() + 48).min(chars.len());
    let mut snippet: String = chars[start..end].iter().collect();
    snippet = snippet.replace(['\r', '\n', '\t'], " ");
    let prefix = if start > 0 { "…" } else { "" };
    let suffix = if end < chars.len() { "…" } else { "" };
    Some(format!("{}{}{}", prefix, snippet.trim(), suffix))
}

fn map_file_row(row: &rusqlite::Row, query: Option<&str>) -> rusqlite::Result<FileRecord> {
    let tags_json: String = row.get(18)?;
    let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
    let full_content: Option<String> = row.get(19)?;
    let match_snippet = extract_match_snippet(full_content.as_deref(), query);
    let content_snippet = full_content.as_deref().map(|s| {
        let truncated: String = s.chars().take(180).collect();
        truncated.replace(['\r', '\n'], " ")
    });

    Ok(FileRecord {
        id: row.get(0)?,
        current_path: row.get(1)?,
        original_path: row.get(2)?,
        file_name: row.get(3)?,
        extension: row.get(4)?,
        category: row.get(5)?,
        size_bytes: row.get::<_, i64>(6)? as u64,
        quick_hash: row.get(7)?,
        sha256: row.get(8)?,
        modified_at: row.get(9)?,
        created_at: row.get(10)?,
        location_status: row.get(11)?,
        source_account: row.get(12)?,
        source_channel: row.get(13)?,
        source_label: row.get(14)?,
        source_contact: row.get(15)?,
        source_chat_name: row.get(16)?,
        source_chat_type: row.get(17)?,
        tags,
        content_snippet,
        match_snippet,
        archived_at: row.get(20)?,
        batch_id: row.get(21)?,
    })
}
