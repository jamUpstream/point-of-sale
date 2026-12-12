use super::*;
fn fresh() -> Store {
    Store::open(Path::new(":memory:")).unwrap()
}
#[test]
fn first_run() {
    let mut s = fresh();
    assert!(s.landing().unwrap().setup);
    assert!(s.create(" ", "1234").is_err());
    assert!(s.create("A", "1a34").is_err());
    let a = s.create(" Ann ", "0012").unwrap();
    assert_eq!(a.name, "Ann");
    assert!(s.create("B", "1111").is_err());
    assert!(s.authorize("Settings").is_ok());
    assert!(s.db.execute("UPDATE users SET active=0", []).is_err());
    let hash: String =
        s.db.query_row("SELECT pin_hash FROM users", [], |r| r.get(0))
            .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    s.logout();
    assert!(s.authorize("Sell").is_err());
    assert!(s.theme("dark").is_err());
    assert!(s.login(a.id, "0012").is_ok());
}
#[test]
fn restart_and_throttle() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let mut s = Store::open(&path).unwrap();
    s.create("Ann", "1234").unwrap();
    s.theme("dark").unwrap();
    assert!(s.theme("other").is_err());
    for _ in 0..5 {
        assert!(s.login(1, "0000").is_err())
    }
    drop(s);
    let mut s = Store::open(&path).unwrap();
    let l = s.landing().unwrap();
    assert_eq!(l.theme, "dark");
    assert!(!l.setup);
    assert_eq!(l.accounts.len(), 1);
    assert!(s.authorize("Reports").is_err());
    assert!(s.login(1, "1234").is_err());
    s.db.execute("UPDATE users SET locked_until=0", []).unwrap();
    assert!(s.login(1, "1234").is_ok());
    assert_eq!(
        s.db.query_row("SELECT paper_mm FROM store_settings", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        58
    );
}
#[test]
fn cashier_permissions() {
    let mut s = fresh();
    s.create("Admin", "4321").unwrap();
    s.db.execute("INSERT INTO users(display_name,role,pin_hash) SELECT 'Cashier','cashier',pin_hash FROM users",[]).unwrap();
    s.logout();
    s.login(2, "4321").unwrap();
    for p in ["Sell", "History", "Products"] {
        s.authorize(p).unwrap()
    }
    for p in ["Reports", "Settings", "unknown"] {
        assert!(s.authorize(p).is_err())
    }
    s.db.execute("UPDATE users SET active=0 WHERE id=2", [])
        .unwrap();
    assert!(s.authorize("Sell").is_err());
    assert!(s.login(2, "4321").is_err());
    assert_eq!(s.landing().unwrap().accounts.len(), 1);
}
#[test]
fn future_schema_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("future.db");
    Store::open(&path)
        .unwrap()
        .db
        .execute("INSERT INTO schema_migrations(version) VALUES (99)", [])
        .unwrap();
    assert!(Store::open(&path).is_err());
}
