use super::*;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Seek, Write},
    path::PathBuf,
};
use tempfile::NamedTempFile;

const MAGIC: &[u8] = b"SimplePOS-Backup-v1\n";
const INVALID: Error = Error("Invalid or incompatible backup. The current store was not replaced.");
const IO_ERROR: Error =
    Error("Could not read or write the backup. Check storage and folder permissions.");
const EXTRAS: &str = "CREATE TABLE backup_manifest(version INTEGER,created TEXT,photos INTEGER);
 CREATE TABLE backup_photos(name TEXT PRIMARY KEY,data BLOB NOT NULL);";
impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        IO_ERROR
    }
}
fn hash(file: &mut File) -> Result<[u8; 32]> {
    file.rewind()?;
    let mut hasher = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().into())
}
fn names(db: &Connection) -> Result<Vec<String>> {
    let mut q = db.prepare(
        "SELECT DISTINCT photo_path FROM products WHERE photo_path IS NOT NULL ORDER BY photo_path",
    )?;
    let names = q
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(names)
}
fn schema(db: &Connection) -> Result<Vec<String>> {
    let mut q=db.prepare("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL AND name NOT GLOB 'sqlite_*' ORDER BY type,name")?;
    let statements = q
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(statements)
}
fn validate(db: &Connection) -> Result<()> {
    db.pragma_update(None, "trusted_schema", false)?;
    let model = Store::open(Path::new(":memory:"))?;
    model.db.execute_batch(EXTRAS)?;
    if schema(db)? != schema(&model.db)? {
        return Err(INVALID);
    }
    let version: i64 =
        model
            .db
            .query_row("SELECT max(version) FROM schema_migrations", [], |r| {
                r.get(0)
            })?;
    let ok:bool=db.query_row("SELECT (SELECT integrity_check FROM pragma_integrity_check LIMIT 1)='ok'
 AND NOT EXISTS (SELECT 1 FROM pragma_foreign_key_check)
 AND (SELECT count(*) FROM schema_migrations)=?1
 AND (SELECT min(version) FROM schema_migrations)=1
 AND (SELECT max(version) FROM schema_migrations)=?1
 AND EXISTS (SELECT 1 FROM users WHERE active=1 AND role='admin')
 AND EXISTS (SELECT 1 FROM store_settings WHERE id=1 AND currency IN ('PHP','USD','EUR'))
 AND (SELECT count(*) FROM backup_manifest)=1
 AND (SELECT count(*) FROM backup_manifest WHERE version=1 AND photos=(SELECT count(*) FROM backup_photos))=1
 AND NOT EXISTS (SELECT 1 FROM sales WHERE NOT json_valid(receipt))",[version],|r|r.get(0))?;
    if !ok {
        return Err(INVALID);
    }
    Ok(())
}
fn verify_photo(bytes: &[u8]) -> Result<()> {
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|_| INVALID)?;
    Ok(())
}
impl Store {
    pub fn backup_access(&self) -> Result<()> {
        self.admin()?;
        if self.demo.is_some() {
            return Err(Error("Return to the live store to use backup and restore."));
        }
        Ok(())
    }
    fn snapshot(&self, path: &Path) -> Result<()> {
        let dir = path.parent().ok_or(IO_ERROR)?;
        let mut snapshot = NamedTempFile::new_in(dir)?;
        self.db.backup(rusqlite::MAIN_DB, snapshot.path(), None)?;
        {
            let mut db = Connection::open(snapshot.path())?;
            let tx = db.transaction()?;
            tx.execute_batch(EXTRAS)?;
            let list = names(&tx)?;
            tx.execute(
                "INSERT INTO backup_manifest VALUES(1,CURRENT_TIMESTAMP,?)",
                [list.len()],
            )?;
            for name in list {
                let data = fs::read(inventory::photo_file(&self.photos, &name)?).map_err(|_| {
                    Error("A referenced product photo is missing. Repair it before backing up.")
                })?;
                verify_photo(&data)?;
                tx.execute("INSERT INTO backup_photos VALUES(?,?)", params![name, data])?;
            }
            tx.commit()?;
            validate(&db)?;
        }
        let digest = hash(snapshot.as_file_mut())?;
        let mut out = NamedTempFile::new_in(dir)?;
        out.write_all(MAGIC)?;
        out.write_all(&digest)?;
        snapshot.rewind()?;
        std::io::copy(&mut snapshot, &mut out)?;
        out.as_file().sync_all()?;
        out.persist(path).map_err(|_| IO_ERROR)?;
        Ok(())
    }
    pub fn backup(&self, path: &Path) -> Result<()> {
        self.backup_access()?;
        if !path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("posbak"))
        {
            return Err(Error("Choose a .posbak backup file."));
        }
        self.snapshot(path)?;
        self.db.execute(
            "UPDATE store_settings SET last_backup=CURRENT_TIMESTAMP",
            [],
        )?;
        Ok(())
    }
    pub fn restore(&mut self, path: &Path) -> Result<PathBuf> {
        self.backup_access()?;
        let root = self.photos.parent().ok_or(IO_ERROR)?;
        let mut src = File::open(path)?;
        let mut signature = vec![0; MAGIC.len()];
        let mut digest = [0; 32];
        src.read_exact(&mut signature).map_err(|_| INVALID)?;
        src.read_exact(&mut digest).map_err(|_| INVALID)?;
        if signature != MAGIC {
            return Err(INVALID);
        }
        let mut stage = NamedTempFile::new_in(root)?;
        std::io::copy(&mut src, &mut stage)?;
        if hash(stage.as_file_mut())? != digest {
            return Err(INVALID);
        }
        let mut staged = Connection::open(stage.path()).map_err(|_| INVALID)?;
        validate(&staged).map_err(|_| INVALID)?;
        let list = names(&staged)?;
        if list.len()
            != staged.query_row("SELECT photos FROM backup_manifest", [], |r| {
                r.get::<_, usize>(0)
            })?
        {
            return Err(INVALID);
        }
        fs::create_dir_all(&self.photos)?;
        let mut pending = Vec::new();
        for name in list {
            let target = inventory::photo_file(&self.photos, &name)?;
            let data: Vec<u8> = staged
                .query_row(
                    "SELECT data FROM backup_photos WHERE name=? AND length(data)<=8388608",
                    [name],
                    |r| r.get(0),
                )
                .map_err(|_| INVALID)?;
            verify_photo(&data)?;
            if target.exists() {
                if fs::read(target)? != data {
                    return Err(Error(
                        "A local photo conflicts with this backup. No store data was replaced.",
                    ));
                }
            } else {
                let mut tmp = NamedTempFile::new_in(&self.photos)?;
                tmp.write_all(&data)?;
                tmp.as_file().sync_all()?;
                pending.push((tmp, target));
            }
        }
        let tx = staged.transaction()?;
        tx.execute_batch(
            "UPDATE store_settings SET last_backup=(SELECT created FROM backup_manifest);
            DROP TABLE backup_photos;
            DROP TABLE backup_manifest;",
        )?;
        tx.commit()?;
        staged.execute_batch("VACUUM")?;
        drop(staged);
        let recovery_dir = root.join("backups");
        fs::create_dir_all(&recovery_dir)?;
        let file = tempfile::Builder::new()
            .prefix("before-restore-")
            .suffix(".posbak")
            .tempfile_in(&recovery_dir)?;
        let recovery = file.path().to_owned();
        drop(file);
        self.snapshot(&recovery)?;
        // Each immutable photo is published before the database references it.
        for (tmp, target) in pending {
            tmp.persist_noclobber(target).map_err(|_| IO_ERROR)?;
        }
        self.db.restore(
            rusqlite::MAIN_DB,
            stage.path(),
            None::<fn(rusqlite::backup::Progress)>,
        )?;
        self.logout();
        Ok(recovery)
    }
}
