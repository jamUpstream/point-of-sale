CREATE TABLE categories (
 id INTEGER PRIMARY KEY,
 name TEXT NOT NULL COLLATE NOCASE CHECK(length(name) BETWEEN 1 AND 80),
 archived_at TEXT
) STRICT;
CREATE UNIQUE INDEX active_category ON categories(name) WHERE archived_at IS NULL;

CREATE TABLE products (
 id INTEGER PRIMARY KEY,
 name TEXT NOT NULL CHECK(length(name) BETWEEN 1 AND 180),
 sku TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK(length(sku) BETWEEN 1 AND 80),
 barcode TEXT COLLATE NOCASE UNIQUE CHECK(length(barcode) BETWEEN 1 AND 80),
 category_id INTEGER REFERENCES categories(id),
 cost INTEGER NOT NULL CHECK(cost>=0),
 price INTEGER NOT NULL CHECK(price>=0),
 reorder_level INTEGER NOT NULL CHECK(reorder_level>=0),
 photo_path TEXT,
 archived_at TEXT
) STRICT;
CREATE INDEX product_category ON products(category_id);
CREATE TABLE stock_movements (
 id INTEGER PRIMARY KEY,
 product_id INTEGER NOT NULL REFERENCES products(id),
 quantity_delta INTEGER NOT NULL CHECK(quantity_delta!=0),
 kind TEXT NOT NULL,
 reason TEXT NOT NULL CHECK(length(trim(reason)) BETWEEN 1 AND 240),
 user_id INTEGER NOT NULL REFERENCES users(id),
 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;
CREATE INDEX product_history ON stock_movements(product_id,id DESC);
CREATE VIEW balances AS SELECT product_id, SUM(quantity_delta) AS stock FROM stock_movements GROUP BY product_id;
CREATE TRIGGER check_balance BEFORE INSERT ON stock_movements
WHEN NEW.quantity_delta + coalesce((SELECT stock FROM balances WHERE product_id=NEW.product_id),0) NOT BETWEEN 0 AND 999999999
BEGIN SELECT RAISE(ABORT,'Invalid stock balance'); END;
CREATE TRIGGER keep_product BEFORE DELETE ON products BEGIN SELECT RAISE(ABORT,'Archive products instead'); END;
CREATE TRIGGER keep_movement BEFORE DELETE ON stock_movements BEGIN SELECT RAISE(ABORT,'Stock history is permanent'); END;
CREATE TRIGGER immutable_movement BEFORE UPDATE ON stock_movements BEGIN SELECT RAISE(ABORT,'Stock history is permanent'); END;
