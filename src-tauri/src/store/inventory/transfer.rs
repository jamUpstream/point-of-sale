use super::*;
use std::collections::HashSet;
const HEADERS: [&str; 8] = [
    "name", "sku", "barcode", "category", "cost", "price", "stock", "reorder",
];

fn protect(value: &mut String) {
    if value.starts_with(['=', '+', '-', '@', '\'']) {
        value.insert(0, '\'')
    }
}
impl Store {
    pub fn export_csv(&self) -> Result<Vec<u8>> {
        self.admin()?;
        let mut w = csv::WriterBuilder::new()
            .has_headers(false)
            .from_writer(Vec::new());
        let bad = || Error("Could not create CSV.");
        w.write_record(HEADERS).map_err(|_| bad())?;
        for p in self.catalog()?.products {
            let mut f = p.fields;
            for v in [&mut f.name, &mut f.sku, &mut f.barcode, &mut f.category] {
                protect(v)
            }
            w.serialize(f).map_err(|_| bad())?;
        }
        w.into_inner().map_err(|_| bad())
    }
    pub fn import_csv(&mut self, text: &str) -> std::result::Result<usize, String> {
        let actor = self.admin().map_err(|e| e.0)?;
        if text.len() > 8 * 1024 * 1024 {
            return Err("CSV exceeds 8 MB.".into());
        }
        let mut reader = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_reader(text.as_bytes());
        let header = "Expected columns: name,sku,barcode,category,cost,price,stock,reorder";
        if !reader.headers().map_err(|_| header)?.iter().eq(HEADERS) {
            return Err(header.into());
        }
        let tx = self
            .db
            .transaction_with_behavior(Immediate)
            .map_err(|_| "Database busy. Try again.")?;
        let mut seen = HashSet::new();
        for (i, row) in reader.deserialize::<Fields>().enumerate() {
            let line = i + 2;
            let mut f = row.map_err(|_| {
                format!("Row {line}: check column count and whole-number stock and reorder levels.")
            })?;
            for v in [&mut f.name, &mut f.sku, &mut f.barcode, &mut f.category] {
                if v.starts_with('\'') && v[1..].starts_with(['=', '+', '-', '@', '\'']) {
                    v.remove(0);
                }
            }
            if !seen.insert(f.sku.to_ascii_lowercase()) {
                return Err(format!("Row {line}: repeated SKU."));
            }
            let id = tx
                .query_row("SELECT id FROM products WHERE sku=?", [&f.sku], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(|_| "Cannot read products.")?;
            save(&tx, id, &f, actor, true).map_err(|e| format!("Row {line}: {}", e.0))?;
        }
        if seen.is_empty() {
            return Err("CSV contains no products.".into());
        }
        tx.commit().map_err(|_| "Could not save CSV changes.")?;
        Ok(seen.len())
    }
}
