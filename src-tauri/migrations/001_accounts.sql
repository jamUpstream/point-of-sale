CREATE TABLE store_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  name TEXT NOT NULL DEFAULT '',
  address TEXT NOT NULL DEFAULT '',
  receipt_footer TEXT NOT NULL DEFAULT '',
  currency TEXT NOT NULL DEFAULT 'PHP',
  tax_bps INTEGER NOT NULL DEFAULT 0 CHECK(tax_bps BETWEEN 0 AND 10000),
  paper_mm INTEGER NOT NULL DEFAULT 58 CHECK(paper_mm IN (58,80)),
  theme TEXT NOT NULL DEFAULT 'light' CHECK(theme IN ('light','dark'))
) STRICT;
INSERT INTO store_settings(id) VALUES(1);

CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  display_name TEXT NOT NULL CHECK(length(trim(display_name)) BETWEEN 1 AND 60),
  role TEXT NOT NULL CHECK(role IN ('admin','cashier')),
  pin_hash TEXT NOT NULL,
  active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
  failures INTEGER NOT NULL DEFAULT 0,
  locked_until INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;

CREATE TRIGGER preserve_admin BEFORE UPDATE OF active, role ON users
WHEN OLD.active=1 AND OLD.role='admin' AND (NEW.active=0 OR NEW.role!='admin')
AND NOT EXISTS(SELECT 1 FROM users WHERE active=1 AND role='admin' AND id!=OLD.id)
BEGIN SELECT RAISE(ABORT,'Keep one active admin'); END;
CREATE TRIGGER retain_users BEFORE DELETE ON users
BEGIN SELECT RAISE(ABORT,'Deactivate users instead'); END;
