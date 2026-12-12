use argon2::{password_hash::SaltString, Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use rand_core::OsRng;
use rusqlite::{params, Connection, TransactionBehavior::Immediate};
use serde::Serialize;
use std::path::Path;
mod backup;
pub mod history;
pub mod inventory;
pub mod reports;
pub mod sales;
pub mod settings;

#[derive(Debug)]
pub struct Error(pub &'static str);
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        eprintln!("SQLite: {e}");
        Self("Could not access the store database. Please retry.")
    }
}
fn page_bounds(total: i64, page: u32, size: u32) -> Result<(i64, i64)> {
    if !matches!(size, 10 | 25 | 50 | 100) {
        return Err(Error("Invalid page size."));
    }
    let limit = i64::from(size);
    let last = (total - 1).max(0) / limit;
    Ok((limit, last.min(i64::from(page)) * limit))
}

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Serialize)]
pub struct Account {
    pub id: i64,
    name: String,
    role: String,
}
#[derive(Serialize)]
pub struct Landing {
    demo: bool,
    accounts: Vec<Account>,
    theme: String,
    setup: bool,
}
pub struct Store {
    demo: Option<(Box<Store>, tempfile::TempDir)>,
    photos: std::path::PathBuf,
    db: Connection,
    session: Option<i64>,
}

fn check_pin(pin: &str) -> Result<()> {
    if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error("Enter a four-digit PIN."));
    }
    Ok(())
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.pragma_update(None, "foreign_keys", true)?;
        // SQLite's built-in lower() only folds ASCII.
        db.create_scalar_function(
            "pos_lower",
            1,
            rusqlite::functions::FunctionFlags::SQLITE_UTF8
                | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
            |ctx| Ok(ctx.get::<String>(0)?.to_lowercase()),
        )?;
        let tx = db.transaction_with_behavior(Immediate)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP)")?;
        let version: i64 = tx.query_row(
            "SELECT coalesce(max(version),0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )?;
        let migrations = [
            include_str!("../migrations/001_accounts.sql"),
            include_str!("../migrations/002_inventory.sql"),
            include_str!("../migrations/003_sales.sql"),
            include_str!("../migrations/004_history.sql"),
            include_str!("../migrations/005_reports.sql"),
            include_str!("../migrations/006_settings.sql"),
        ];
        if version > migrations.len() as i64 {
            return Err(Error("This database needs a newer version of Simple POS."));
        }
        for (idx, sql) in migrations.iter().enumerate().skip(version as usize) {
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO schema_migrations(version) VALUES (?)",
                [idx + 1],
            )?;
        }
        tx.commit()?;
        Ok(Self {
            demo: None,
            db,
            session: None,
            photos: path.with_file_name("photos"),
        })
    }
    pub fn landing(&self) -> Result<Landing> {
        let mut stmt = self
            .db
            .prepare("SELECT id,display_name,role FROM users WHERE active=1 ORDER BY id")?;
        let accounts = stmt
            .query_map([], |r| {
                Ok(Account {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    role: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let theme = self
            .db
            .query_row("SELECT theme FROM store_settings WHERE id=1", [], |r| {
                r.get(0)
            })?;
        let setup = self
            .db
            .query_row("SELECT NOT EXISTS(SELECT 1 FROM users)", [], |r| r.get(0))?;
        Ok(Landing {
            demo: self.demo.is_some(),
            accounts,
            theme,
            setup,
        })
    }
    pub fn create(&mut self, name: &str, pin: &str) -> Result<Account> {
        let name = name.trim();
        if !(1..=60).contains(&name.chars().count()) || name.chars().any(char::is_control) {
            return Err(Error("Enter a name of 1 to 60 characters."));
        }
        check_pin(pin)?;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        if tx.query_row("SELECT EXISTS(SELECT 1 FROM users)", [], |r| {
            r.get::<_, bool>(0)
        })? {
            return Err(Error("Setup is complete. Restart to sign in."));
        }
        let hash = settings::hash_pin(pin)?;
        tx.execute(
            "INSERT INTO users(display_name,role,pin_hash) VALUES (?,'admin',?)",
            params![name, hash],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        self.session = Some(id);
        self.current()
    }
    pub fn login(&mut self, id: i64, pin: &str) -> Result<Account> {
        self.logout();
        check_pin(pin)?;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        let (hash, locked): (String, bool) = tx
            .query_row(
                "SELECT pin_hash,locked_until>unixepoch() FROM users WHERE id=? AND active=1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| Error("Account unavailable. Refresh and try again."))?;
        let wait = Error("Too many attempts. Try again in 30 seconds.");
        if locked {
            return Err(wait);
        }
        let parsed = PasswordHash::new(&hash).map_err(|_| Error("Invalid account record."))?;
        if Argon2::default()
            .verify_password(pin.as_bytes(), &parsed)
            .is_err()
        {
            let locked:bool=tx.query_row("UPDATE users SET failures=(failures+1)%5,locked_until=CASE WHEN failures>=4 THEN unixepoch()+30 ELSE 0 END WHERE id=? RETURNING locked_until>0",[id],|r|r.get(0))?;
            tx.commit()?;
            return Err(if locked {
                wait
            } else {
                Error("Wrong PIN. Try again.")
            });
        }
        tx.execute(
            "UPDATE users SET failures=0,locked_until=0 WHERE id=?",
            [id],
        )?;
        tx.commit()?;
        self.session = Some(id);
        self.current()
    }
    fn current(&self) -> Result<Account> {
        let id = self.session.ok_or(Error("Sign in first."))?;
        self.db
            .query_row(
                "SELECT display_name,role FROM users WHERE id=? AND active=1",
                [id],
                |r| {
                    Ok(Account {
                        id,
                        name: r.get(0)?,
                        role: r.get(1)?,
                    })
                },
            )
            .map_err(|_| Error("Account unavailable. Log out and try again."))
    }
    pub fn authorize(&self, page: &str) -> Result<()> {
        let user = self.current()?;
        match page {
            "Sell" | "Products" | "History" => Ok(()),
            "Settings" | "Reports" if user.role == "admin" => Ok(()),
            _ => Err(Error("Access denied.")),
        }
    }
    pub fn theme(&self, theme: &str) -> Result<()> {
        self.current()?;
        if !matches!(theme, "light" | "dark") {
            return Err(Error("Invalid theme."));
        }
        self.db
            .execute("UPDATE store_settings SET theme=? WHERE id=1", [theme])?;
        Ok(())
    }
    pub fn logout(&mut self) {
        self.session = None;
    }
}
#[cfg(test)]
mod tests;
