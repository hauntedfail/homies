//! Encrypted local SQLite index store with HMX1 ChaCha20-Poly1305 column sealing,
//! `PRAGMA secure_delete=ON`, and automatic `PRAGMA quick_check` corruption salvage.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use directories::ProjectDirs;
use homies_hermes::AgentEndpoint;
use homies_security::{open_column, seal_column, DerivedWrap, MasterKey};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::dto::ChatSummary;
use crate::error::{CoreError, CoreResult};

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS accounts (
    account_id TEXT PRIMARY KEY,
    payload_hmx1 BLOB NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS chat_index (
    account_id TEXT NOT NULL,
    chat_id INTEGER NOT NULL,
    payload_hmx1 BLOB NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (account_id, chat_id)
);
CREATE TABLE IF NOT EXISTS draft_cache (
    account_id TEXT NOT NULL,
    chat_id INTEGER NOT NULL,
    thread_id INTEGER NOT NULL,
    payload_hmx1 BLOB NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (account_id, chat_id, thread_id)
);
CREATE TABLE IF NOT EXISTS agent_endpoints (
    agent_id TEXT PRIMARY KEY,
    payload_hmx1 BLOB NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS app_meta (
    meta_key TEXT PRIMARY KEY,
    payload_hmx1 BLOB NOT NULL,
    updated_at INTEGER NOT NULL
);
";

/// Persisted account metadata sealed inside the encrypted `accounts` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAccount {
    /// Stable local account identifier.
    pub id: String,
    /// Human-readable display label.
    pub display_name: String,
    /// Optional phone hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_hint: Option<String>,
}

/// Encrypted SQLite index store backed by bundled `rusqlite`.
pub struct LocalIndexStore {
    conn: Connection,
    key: MasterKey,
    path: PathBuf,
    salvaged_from_corruption: bool,
}

impl LocalIndexStore {
    /// Resolves the cross-platform application data path via `directories::ProjectDirs`.
    pub fn default_db_path() -> CoreResult<PathBuf> {
        let proj = ProjectDirs::from("fail", "haunted", "homies").ok_or_else(|| {
            CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "could not resolve platform application data directory",
            ))
        })?;
        let dir = proj.data_local_dir();
        fs::create_dir_all(dir)?;
        Ok(dir.join("index.sqlite3"))
    }

    /// Opens or initializes the default cross-platform encrypted index database.
    pub fn open_default(key: MasterKey) -> CoreResult<Self> {
        let path = Self::default_db_path()?;
        Self::open_at(path, key)
    }

    /// Opens or initializes an encrypted index database at an explicit filesystem path.
    ///
    /// Runs `PRAGMA quick_check` on open. If the database is corrupt or unreadable, all SQLite
    /// handles are dropped before removing/truncating the corrupt file (Windows-safe), the schema
    /// is freshly initialized, and `salvaged_from_corruption` is set to `true`.
    pub fn open_at(path: impl AsRef<Path>, key: MasterKey) -> CoreResult<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        match try_open_and_verify(&path) {
            Ok(conn) => Ok(Self {
                conn,
                key,
                path,
                salvaged_from_corruption: false,
            }),
            Err(first_err) => {
                tracing::warn!(
                    path = %path.display(),
                    error = %first_err,
                    "SQLite local index failed integrity check; salvaging database"
                );
                remove_corrupt_sqlite_files(&path)?;
                let conn = try_open_and_verify(&path)?;
                Ok(Self {
                    conn,
                    key,
                    path,
                    salvaged_from_corruption: true,
                })
            }
        }
    }

    /// Returns true if the index database was rebuilt after detecting corruption on open.
    pub fn salvaged_from_corruption(&self) -> bool {
        self.salvaged_from_corruption
    }

    /// Returns the filesystem path of this SQLite database.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns `(journal_mode, secure_delete_enabled, foreign_keys_enabled)` from live PRAGMAs.
    pub fn verify_pragmas(&self) -> CoreResult<(String, bool, bool)> {
        let journal: String = self
            .conn
            .query_row("PRAGMA journal_mode;", [], |row| row.get(0))?;
        let secure_delete: i64 = self
            .conn
            .query_row("PRAGMA secure_delete;", [], |row| row.get(0))?;
        let foreign_keys: i64 = self
            .conn
            .query_row("PRAGMA foreign_keys;", [], |row| row.get(0))?;
        Ok((journal.to_ascii_lowercase(), secure_delete != 0, foreign_keys != 0))
    }

    /// Forces a WAL checkpoint so pending encrypted pages flush cleanly to the main DB file.
    pub fn checkpoint(&self) -> CoreResult<()> {
        let _ = self
            .conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        Ok(())
    }

    /// Saves or updates an encrypted account record.
    pub fn save_account(&self, record: &StoredAccount) -> CoreResult<()> {
        let aad = account_aad(&record.id);
        let sealed = self.seal_json(&aad, record)?;
        self.conn.execute(
            "INSERT INTO accounts (account_id, payload_hmx1, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(account_id) DO UPDATE SET
                payload_hmx1 = excluded.payload_hmx1,
                updated_at = excluded.updated_at",
            params![&record.id, sealed, now_unix_secs()],
        )?;
        Ok(())
    }

    /// Loads and decrypts all saved account records.
    pub fn load_accounts(&self) -> CoreResult<Vec<StoredAccount>> {
        let mut stmt = self
            .conn
            .prepare("SELECT account_id, payload_hmx1 FROM accounts ORDER BY account_id ASC")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((id, blob))
        })?;

        let mut out = Vec::new();
        for row in rows {
            let (id, blob) = row?;
            let aad = account_aad(&id);
            out.push(self.open_json(&aad, &blob)?);
        }
        Ok(out)
    }

    /// Removes an account record and its associated encrypted chats and drafts.
    pub fn delete_account(&self, account_id: &str) -> CoreResult<()> {
        self.conn.execute(
            "DELETE FROM draft_cache WHERE account_id = ?1",
            params![account_id],
        )?;
        self.conn.execute(
            "DELETE FROM chat_index WHERE account_id = ?1",
            params![account_id],
        )?;
        self.conn.execute(
            "DELETE FROM accounts WHERE account_id = ?1",
            params![account_id],
        )?;
        Ok(())
    }

    /// Saves or updates an encrypted chat summary bound to `(account_id, chat_id)` AAD.
    pub fn save_chat(&self, account_id: &str, chat: &ChatSummary) -> CoreResult<()> {
        let aad = chat_aad(account_id, chat.id);
        let sealed = self.seal_json(&aad, chat)?;
        self.conn.execute(
            "INSERT INTO chat_index (account_id, chat_id, payload_hmx1, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(account_id, chat_id) DO UPDATE SET
                payload_hmx1 = excluded.payload_hmx1,
                updated_at = excluded.updated_at",
            params![account_id, chat.id, sealed, now_unix_secs()],
        )?;
        Ok(())
    }

    /// Loads and decrypts all cached chat summaries for `account_id`.
    pub fn load_chats(&self, account_id: &str) -> CoreResult<Vec<ChatSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT chat_id, payload_hmx1 FROM chat_index
             WHERE account_id = ?1 ORDER BY chat_id ASC",
        )?;
        let rows = stmt.query_map(params![account_id], |row| {
            let chat_id: i64 = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((chat_id, blob))
        })?;

        let mut out = Vec::new();
        for row in rows {
            let (chat_id, blob) = row?;
            let aad = chat_aad(account_id, chat_id);
            out.push(self.open_json(&aad, &blob)?);
        }
        Ok(out)
    }

    /// Saves or updates an encrypted composer draft bound to `(account_id, chat_id, thread_id)` AAD.
    pub fn save_draft(
        &self,
        account_id: &str,
        chat_id: i64,
        thread_id: i64,
        draft_text: &str,
    ) -> CoreResult<()> {
        let aad = draft_aad(account_id, chat_id, thread_id);
        let sealed = seal_column(&self.key, &aad, draft_text.as_bytes())?;
        self.conn.execute(
            "INSERT INTO draft_cache (account_id, chat_id, thread_id, payload_hmx1, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(account_id, chat_id, thread_id) DO UPDATE SET
                payload_hmx1 = excluded.payload_hmx1,
                updated_at = excluded.updated_at",
            params![account_id, chat_id, thread_id, sealed, now_unix_secs()],
        )?;
        Ok(())
    }

    /// Loads and decrypts a composer draft for `(account_id, chat_id, thread_id)`.
    pub fn load_draft(
        &self,
        account_id: &str,
        chat_id: i64,
        thread_id: i64,
    ) -> CoreResult<Option<String>> {
        let blob: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT payload_hmx1 FROM draft_cache
                 WHERE account_id = ?1 AND chat_id = ?2 AND thread_id = ?3",
                params![account_id, chat_id, thread_id],
                |row| row.get(0),
            )
            .optional()?;
        match blob {
            Some(bytes) => {
                let aad = draft_aad(account_id, chat_id, thread_id);
                let plaintext = open_column(&self.key, &aad, &bytes)?;
                let text = String::from_utf8(plaintext).map_err(|err| {
                    CoreError::InvalidCommand(format!("decrypted draft is not valid UTF-8: {err}"))
                })?;
                Ok(Some(text))
            }
            None => Ok(None),
        }
    }

    /// Deletes a cached draft entry.
    pub fn delete_draft(&self, account_id: &str, chat_id: i64, thread_id: i64) -> CoreResult<()> {
        self.conn.execute(
            "DELETE FROM draft_cache WHERE account_id = ?1 AND chat_id = ?2 AND thread_id = ?3",
            params![account_id, chat_id, thread_id],
        )?;
        Ok(())
    }

    /// Saves or updates an encrypted Hermes Agent endpoint (never contains raw session tokens).
    pub fn save_agent_endpoint(&self, endpoint: &AgentEndpoint) -> CoreResult<()> {
        let aad = agent_aad(&endpoint.id);
        let sealed = self.seal_json(&aad, endpoint)?;
        self.conn.execute(
            "INSERT INTO agent_endpoints (agent_id, payload_hmx1, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(agent_id) DO UPDATE SET
                payload_hmx1 = excluded.payload_hmx1,
                updated_at = excluded.updated_at",
            params![&endpoint.id, sealed, now_unix_secs()],
        )?;
        Ok(())
    }

    /// Loads and decrypts all persisted Hermes Agent endpoints.
    pub fn load_agent_endpoints(&self) -> CoreResult<Vec<AgentEndpoint>> {
        let mut stmt = self
            .conn
            .prepare("SELECT agent_id, payload_hmx1 FROM agent_endpoints ORDER BY agent_id ASC")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((id, blob))
        })?;

        let mut out = Vec::new();
        for row in rows {
            let (id, blob) = row?;
            let aad = agent_aad(&id);
            out.push(self.open_json(&aad, &blob)?);
        }
        Ok(out)
    }

    /// Removes a persisted Hermes Agent endpoint.
    pub fn delete_agent_endpoint(&self, agent_id: &str) -> CoreResult<()> {
        self.conn.execute(
            "DELETE FROM agent_endpoints WHERE agent_id = ?1",
            params![agent_id],
        )?;
        Ok(())
    }

    /// Persists the Argon2id passcode wrap envelope sealed with HMX1 + AAD.
    pub fn save_passcode_wrap(&self, wrap: &DerivedWrap) -> CoreResult<()> {
        let sealed = self.seal_json(b"homies:index:v1:app_meta:passcode_wrap", wrap)?;
        self.conn.execute(
            "INSERT INTO app_meta (meta_key, payload_hmx1, updated_at) VALUES ('passcode_wrap', ?1, ?2)
             ON CONFLICT(meta_key) DO UPDATE SET payload_hmx1 = excluded.payload_hmx1, updated_at = excluded.updated_at",
            params![sealed, now_unix_secs()],
        )?;
        Ok(())
    }

    /// Loads the persisted Argon2id passcode wrap envelope, if enrolled.
    pub fn load_passcode_wrap(&self) -> CoreResult<Option<DerivedWrap>> {
        let blob: Option<Vec<u8>> = self
            .conn
            .query_row("SELECT payload_hmx1 FROM app_meta WHERE meta_key = 'passcode_wrap'", [], |r| r.get(0))
            .optional()?;
        blob.map(|b| self.open_json(b"homies:index:v1:app_meta:passcode_wrap", &b)).transpose()
    }

    fn seal_json<T: Serialize>(&self, aad: &[u8], value: &T) -> CoreResult<Vec<u8>> {
        let bytes = serde_json::to_vec(value)?;
        Ok(seal_column(&self.key, aad, &bytes)?)
    }

    fn open_json<T: DeserializeOwned>(&self, aad: &[u8], blob: &[u8]) -> CoreResult<T> {
        let plaintext = open_column(&self.key, aad, blob)?;
        Ok(serde_json::from_slice(&plaintext)?)
    }
}

fn try_open_and_verify(path: &Path) -> CoreResult<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA secure_delete=ON;
         PRAGMA foreign_keys=ON;",
    )?;

    let mut stmt = conn.prepare("PRAGMA quick_check;")?;
    let checks: Vec<String> = stmt
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let ok = !checks.is_empty() && checks.iter().all(|row| row.eq_ignore_ascii_case("ok"));
    if !ok {
        return Err(CoreError::InvalidCommand(format!(
            "PRAGMA quick_check failed: {}",
            checks.join("; ")
        )));
    }

    conn.execute_batch(SCHEMA_SQL)?;
    Ok(conn)
}

fn remove_corrupt_sqlite_files(path: &Path) -> CoreResult<()> {
    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{suffix}", path.display()));
        if sidecar.exists() {
            let _ = fs::remove_file(&sidecar);
        }
    }
    if path.exists() && fs::remove_file(path).is_err() {
        // Fall back to truncating in place if the OS delays unlink briefly.
        let _ = File::create(path)?;
    }
    Ok(())
}

fn account_aad(account_id: &str) -> Vec<u8> {
    format!("homies:index:v1:accounts:{account_id}").into_bytes()
}

fn chat_aad(account_id: &str, chat_id: i64) -> Vec<u8> {
    format!("homies:index:v1:chat_index:{account_id}:{chat_id}").into_bytes()
}

fn draft_aad(account_id: &str, chat_id: i64, thread_id: i64) -> Vec<u8> {
    format!("homies:index:v1:draft_cache:{account_id}:{chat_id}:{thread_id}").into_bytes()
}

fn agent_aad(agent_id: &str) -> Vec<u8> {
    format!("homies:index:v1:agent_endpoints:{agent_id}").into_bytes()
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
