ALTER TABLE store_settings ADD COLUMN last_backup TEXT;
DROP INDEX initial_cash_count;
DROP INDEX counts_by_date;
CREATE UNIQUE INDEX initial_cash_count ON cash_counts(business_date,currency) WHERE prior_id IS NULL;
CREATE INDEX counts_by_date ON cash_counts(business_date,currency,id DESC);
