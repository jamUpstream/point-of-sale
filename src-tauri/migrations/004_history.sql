CREATE TABLE reversals (
 id INTEGER PRIMARY KEY,
 sale_id INTEGER NOT NULL UNIQUE REFERENCES sales(id),
 kind TEXT NOT NULL CHECK(kind IN ('Void','Refund')),
 admin_id INTEGER NOT NULL REFERENCES users(id),
 reason TEXT NOT NULL CHECK(length(trim(reason)) BETWEEN 1 AND 240),
 amount INTEGER NOT NULL CHECK(amount>=0),
 method TEXT NOT NULL CHECK(method IN ('Cash','E-wallet')),
 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 business_date TEXT NOT NULL DEFAULT (date('now','localtime'))
) STRICT;
CREATE INDEX reversals_date ON reversals(business_date);
CREATE INDEX cashier_sales ON sales(cashier_id,id DESC);
ALTER TABLE stock_movements ADD COLUMN reversal_id INTEGER REFERENCES reversals(id);
CREATE UNIQUE INDEX one_return_per_line ON stock_movements(sale_item_id) WHERE reversal_id IS NOT NULL;
CREATE TRIGGER immutable_reversal BEFORE UPDATE ON reversals BEGIN SELECT RAISE(ABORT,'Reversals are permanent'); END;
CREATE TRIGGER keep_reversal BEFORE DELETE ON reversals BEGIN SELECT RAISE(ABORT,'Reversals are permanent'); END;
