CREATE TABLE cash_counts (
 id INTEGER PRIMARY KEY,
 business_date TEXT NOT NULL,
 currency TEXT NOT NULL,
 opening INTEGER NOT NULL CHECK(opening>=0),
 expected INTEGER NOT NULL,
 actual INTEGER NOT NULL CHECK(actual>=0),
 difference INTEGER NOT NULL CHECK(difference=actual-expected),
 admin_id INTEGER NOT NULL REFERENCES users(id),
 counted_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 prior_id INTEGER UNIQUE REFERENCES cash_counts(id)
) STRICT;
CREATE UNIQUE INDEX initial_cash_count ON cash_counts(business_date) WHERE prior_id IS NULL;
CREATE INDEX counts_by_date ON cash_counts(business_date,id DESC);
CREATE TRIGGER keep_count BEFORE DELETE ON cash_counts BEGIN SELECT RAISE(ABORT,'Keep prior counts'); END;
CREATE TRIGGER immutable_count BEFORE UPDATE ON cash_counts BEGIN SELECT RAISE(ABORT,'Record a correction instead'); END;

CREATE VIEW report_events AS
 SELECT s.id sale_id, s.business_date day, s.currency, p.method, p.amount, 1 direction
 FROM sales s JOIN payments p ON p.sale_id=s.id
 UNION ALL
 SELECT r.sale_id,r.business_date,s.currency,r.method,-r.amount,-1
 FROM reversals r JOIN sales s ON s.id=r.sale_id;
