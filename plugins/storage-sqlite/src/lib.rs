//! Embedded records provider. Each instance owns a dedicated private directory.
use hexu_plugin_api::host::{Context, Exports, Plugin};
use hexu_storage_api::{Partition, RECORDS, Record, Records};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{
    collections::BTreeMap,
    fs::{DirBuilder, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// The host provisions trusted paths independently of deployment input.
pub struct SqlitePlugin(pub BTreeMap<String, PathBuf>);

impl Plugin for SqlitePlugin {
    fn id(&self) -> &'static str {
        "storage-sqlite"
    }
    fn mount(&self, context: Context<'_>) -> io::Result<Exports> {
        let dir = self.0.get(&context.instance.id).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "no storage directory assigned")
        })?;
        let mut exports = Exports::default();
        exports.provide(RECORDS, Arc::new(Embedded::open(dir)?))?;
        Ok(exports)
    }
}

struct Embedded {
    connection: Mutex<Connection>,
    // Release the cooperative writer lock only after closing SQLite.
    _lock: File,
}

impl Embedded {
    fn open(dir: &Path) -> io::Result<Self> {
        let mut builder = DirBuilder::new();
        let mut options = OpenOptions::new();
        builder.recursive(true);
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
            builder.mode(0o700);
            options.mode(0o600);
        }
        builder.create(dir)?;
        let lock = options.open(dir.join("records.lock"))?;
        lock.try_lock()?;
        let path = dir.join("records.sqlite");
        let new = match options.create_new(true).open(&path) {
            Ok(_) => true,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => false,
            Err(e) => return Err(e),
        };
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .map_err(io::Error::other)?;
        if new {
            db.execute_batch(
                "BEGIN IMMEDIATE;
                PRAGMA application_id=0x48585552;
                PRAGMA user_version=1;
                CREATE TABLE records(
                    tenant TEXT NOT NULL, namespace TEXT NOT NULL, key TEXT NOT NULL,
                    value BLOB NOT NULL, PRIMARY KEY(tenant, namespace, key)
                ) WITHOUT ROWID;
                COMMIT;",
            )
            .map_err(io::Error::other)?;
        } else {
            let header = db.query_row(
                "SELECT application_id, user_version FROM pragma_application_id, pragma_user_version",
                [],
                |row| Ok((row.get::<_, i32>(0)?, row.get::<_, i32>(1)?)),
            ).map_err(io::Error::other)?;
            if header != (0x48585552, 1) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "unknown record store or schema version",
                ));
            }
            db.prepare("SELECT tenant,namespace,key,value FROM records LIMIT 0")
                .map_err(io::Error::other)?;
        }
        Ok(Self {
            connection: Mutex::new(db),
            _lock: lock,
        })
    }
    fn run<T>(&self, op: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> io::Result<T> {
        let db = self
            .connection
            .lock()
            .map_err(|_| io::Error::other("storage unavailable"))?;
        op(&db).map_err(io::Error::other)
    }
}

impl Records for Embedded {
    fn insert_once(&self, p: &Partition, key: &str, value: &[u8]) -> io::Result<bool> {
        self.run(|db| {
            db.execute(
                "INSERT INTO records(tenant,namespace,key,value) VALUES(?1,?2,?3,?4)
             ON CONFLICT(tenant,namespace,key) DO NOTHING",
                params![p.tenant, p.namespace, key, value],
            )
            .map(|count| count == 1)
        })
    }
    fn put(&self, p: &Partition, key: &str, value: &[u8]) -> io::Result<()> {
        self.run(|db| {
            db.execute(
                "INSERT INTO records(tenant,namespace,key,value) VALUES(?1,?2,?3,?4)
                 ON CONFLICT(tenant,namespace,key) DO UPDATE SET value=excluded.value",
                params![p.tenant, p.namespace, key, value],
            )
            .map(|_| ())
        })
    }
    fn get(&self, p: &Partition, key: &str) -> io::Result<Option<Vec<u8>>> {
        self.run(|db| {
            db.query_row(
                "SELECT value FROM records WHERE tenant=?1 AND namespace=?2 AND key=?3",
                params![p.tenant, p.namespace, key],
                |row| row.get(0),
            )
            .optional()
        })
    }
    fn remove(&self, p: &Partition, key: &str) -> io::Result<()> {
        self.run(|db| {
            db.execute(
                "DELETE FROM records WHERE tenant=?1 AND namespace=?2 AND key=?3",
                params![p.tenant, p.namespace, key],
            )
            .map(|_| ())
        })
    }
    fn scan(&self, p: &Partition, after: Option<&str>, limit: usize) -> io::Result<Vec<Record>> {
        self.run(|db|{
            let sql=if after.is_some(){
                "SELECT key,value FROM records WHERE tenant=?1 AND namespace=?2 AND key>?3 ORDER BY key LIMIT ?4"
            }else{
                "SELECT key,value FROM records WHERE tenant=?1 AND namespace=?2 AND key>=?3 ORDER BY key LIMIT ?4"
            };
            let mut query=db.prepare_cached(sql)?;
            let limit = i64::try_from(limit).unwrap_or(i64::MAX);
            let args = params![p.tenant, p.namespace, after.unwrap_or(""), limit];
            query.query_map(args, |row| Ok(Record{
                key:row.get(0)?,
                value:row.get(1)?,
            }))?.collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_other_databases_and_newer_schemas() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("records.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE other(x);").unwrap();
        assert!(Embedded::open(temp.path()).is_err());
        assert!(!db.table_exists(None, "records").unwrap());
        db.execute_batch("PRAGMA application_id=0x48585552; PRAGMA user_version=2;")
            .unwrap();
        assert!(Embedded::open(temp.path()).is_err());
    }

    #[test]
    fn writer_lock_across_processes() {
        const CHILD: &str = "HEXU_RECORD_LOCK_TEST_CHILD";
        if let Some(dir) = std::env::var_os(CHILD) {
            assert!(
                matches!(Embedded::open(Path::new(&dir)), Err(e) if e.kind()==io::ErrorKind::WouldBlock)
            );
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let owner = Embedded::open(temp.path()).unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::writer_lock_across_processes"])
            .env(CHILD, temp.path())
            .status()
            .unwrap();
        assert!(status.success());
        drop(owner);
        Embedded::open(temp.path()).unwrap();
    }

    #[test]
    fn partitions_and_keyset_pages() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let db = Embedded::open(tmp.path())?;
        let a = Partition {
            tenant: "a".into(),
            namespace: "b:c".into(),
        };
        let b = Partition {
            tenant: "a:b".into(),
            namespace: "c".into(),
        };
        for key in ["β", "a", "", "a\0x"] {
            db.put(&a, key, &[0, 255])?;
        }
        db.put(&b, "a", b"other")?;
        db.put(&a, "a", b"updated")?;
        assert_eq!(db.get(&a, "a")?.unwrap(), b"updated");
        assert!(db.scan(&a, None, 0)?.is_empty());
        assert_eq!(db.scan(&a, None, 1)?[0].key, "");
        assert_eq!(
            db.scan(&a, Some("a"), usize::MAX)?
                .iter()
                .map(|r| &*r.key)
                .collect::<Vec<_>>(),
            ["a\0x", "β"]
        );
        db.remove(&a, "a")?;
        db.remove(&a, "a")?;
        assert!(db.get(&a, "a")?.is_none());
        assert_eq!(db.get(&b, "a")?.unwrap(), b"other");
        Ok(())
    }
}
