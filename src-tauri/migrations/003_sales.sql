CREATE TABLE held_carts (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 user_id INTEGER NOT NULL UNIQUE REFERENCES users(id),
 discount TEXT NOT NULL,
 held_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;
CREATE TABLE held_items (
 cart_id INTEGER NOT NULL REFERENCES held_carts(id) ON DELETE CASCADE,
 position INTEGER NOT NULL,
 product_id INTEGER NOT NULL REFERENCES products(id),
 qty INTEGER NOT NULL CHECK(qty>0),
 price INTEGER NOT NULL CHECK(price>=0),
 discount TEXT NOT NULL,
 PRIMARY KEY(cart_id,product_id)
) STRICT;
CREATE TABLE sales (
 id INTEGER PRIMARY KEY,
 request_id TEXT NOT NULL UNIQUE,
 cashier_id INTEGER NOT NULL REFERENCES users(id),
 sold_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 business_date TEXT NOT NULL DEFAULT (date('now','localtime')),
 currency TEXT NOT NULL,
 subtotal INTEGER NOT NULL,
 item_discount INTEGER NOT NULL,
 cart_discount INTEGER NOT NULL,
 tax_bps INTEGER NOT NULL,
 tax INTEGER NOT NULL,
 total INTEGER NOT NULL CHECK(total>=0),
 receipt TEXT NOT NULL
) STRICT;
CREATE INDEX sales_date ON sales(business_date,cashier_id);
CREATE TABLE sale_items (
 id INTEGER PRIMARY KEY,
 sale_id INTEGER NOT NULL REFERENCES sales(id),
 product_id INTEGER NOT NULL REFERENCES products(id),
 name TEXT NOT NULL,
 category TEXT NOT NULL,
 price INTEGER NOT NULL,
 cost INTEGER NOT NULL,
 qty INTEGER NOT NULL CHECK(qty>0),
 item_discount INTEGER NOT NULL,
 cart_discount INTEGER NOT NULL,
 tax INTEGER NOT NULL,
 total INTEGER NOT NULL,
 UNIQUE(sale_id,product_id)
) STRICT;
CREATE TABLE payments (
 sale_id INTEGER PRIMARY KEY REFERENCES sales(id),
 method TEXT NOT NULL CHECK(method IN ('Cash','E-wallet')),
 amount INTEGER NOT NULL CHECK(amount>=0),
 tendered INTEGER,
 change_due INTEGER,
 reference TEXT,
 CHECK ((method='Cash' AND tendered IS NOT NULL AND change_due IS NOT NULL AND tendered=amount+change_due AND change_due>=0 AND reference IS NULL)
 OR (method='E-wallet' AND length(trim(coalesce(reference,'')))>0 AND tendered IS NULL AND change_due IS NULL))
) STRICT;
ALTER TABLE stock_movements ADD COLUMN sale_item_id INTEGER REFERENCES sale_items(id);
CREATE UNIQUE INDEX one_sale_movement ON stock_movements(sale_item_id) WHERE kind='Sale';
CREATE TRIGGER keep_sale BEFORE DELETE ON sales BEGIN SELECT RAISE(ABORT,'Sales are permanent'); END;
