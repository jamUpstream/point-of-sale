use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::OptionalExtension;
use serde::Deserialize;
use std::fs;
#[cfg(test)]
mod tests;
mod transfer;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Fields {
    name: String,
    sku: String,
    barcode: String,
    category: String,
    cost: String,
    price: String,
    stock: i64,
    reorder: i64,
}
#[derive(Serialize)]
pub struct Product {
    id: i64,
    #[serde(flatten)]
    fields: Fields,
    photo: bool,
}
#[derive(Serialize)]
struct Category {
    id: i64,
    name: String,
}
#[derive(Serialize)]
pub struct Catalog {
    total: i64,
    low: i64,
    products: Vec<Product>,
    categories: Vec<Category>,
    currency: String,
}
#[derive(Serialize)]
pub struct Movement {
    delta: i64,
    kind: String,
    reason: String,
    actor: String,
    time: String,
}

#[derive(Deserialize)]
#[serde(tag = "action")]
pub enum Change {
    Save {
        id: Option<i64>,
        fields: Fields,
        photo: Option<String>,
    },
    Archive {
        id: i64,
    },
    Category {
        id: Option<i64>,
        name: String,
    },
    RemoveCategory {
        id: i64,
    },
    Adjust {
        id: i64,
        mode: String,
        qty: i64,
        reason: String,
        expected: i64,
    },
}

pub(super) fn money(n: i64) -> String {
    format!("{}.{:02}", n / 100, n % 100)
}
pub(super) fn cents(value: &str) -> Result<i64> {
    decimal_cents(value, 9)
}
pub(super) fn decimal_cents(value: &str, digits: usize) -> Result<i64> {
    let bad = || Error("Enter a nonnegative amount with at most two decimal places.");
    let (whole, part) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || whole.len() > digits
        || part.len() > 2
        || !whole
            .bytes()
            .chain(part.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(bad());
    }
    format!("{whole}{part:0<2}").parse().map_err(|_| bad())
}
fn validate(s: &str, max: usize) -> Result<()> {
    if s.trim().is_empty() || s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(Error(
            "Check required fields, text lengths and special characters.",
        ));
    }
    Ok(())
}
fn category(db: &Connection, name: &str) -> Result<Option<i64>> {
    if name.is_empty() {
        return Ok(None);
    }
    validate(name, 80)?;
    db.execute(
        "INSERT INTO categories(name) VALUES(?) ON CONFLICT DO NOTHING",
        [name],
    )?;
    Ok(Some(db.query_row(
        "SELECT id FROM categories WHERE name=? AND archived_at IS NULL",
        [name],
        |r| r.get(0),
    )?))
}
fn active(db: &Connection, id: i64) -> Result<(i64, Option<String>)> {
    db.query_row("SELECT coalesce(stock,0),photo_path FROM products p LEFT JOIN balances ON p.id=product_id WHERE p.id=? AND archived_at IS NULL",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or(Error("Product is unavailable. Refresh the catalog."))
}
fn movement(
    db: &Connection,
    id: i64,
    actor: i64,
    delta: i64,
    kind: &str,
    reason: &str,
) -> Result<()> {
    validate(reason, 240)?;
    db.execute("INSERT INTO stock_movements(product_id,user_id,quantity_delta,kind,reason) VALUES(?,?,?,?,?)",params![id,actor,delta,kind,reason.trim()])?;
    Ok(())
}
fn quantity(q: i64) -> Result<i64> {
    if !(0..=999999999).contains(&q) {
        return Err(Error("Stock must be between 0 and 999,999,999."));
    }
    Ok(q)
}
fn stock_delta(before: i64, mode: &str, qty: i64) -> Result<i64> {
    quantity(before)?;
    quantity(qty)?;
    let delta = match mode {
        "Stock in" => qty,
        "Stock out" => -qty,
        "Set count" => qty - before,
        _ => return Err(Error("Choose a valid adjustment.")),
    };
    if delta == 0 {
        return Err(Error("Enter a quantity that changes the balance."));
    }
    if before + delta < 0 {
        return Err(Error("Insufficient stock."));
    }
    quantity(before + delta)?;
    Ok(delta)
}
fn save(db: &Connection, id: Option<i64>, f: &Fields, actor: i64, import: bool) -> Result<i64> {
    let (name, sku, barcode) = (f.name.trim(), f.sku.trim(), f.barcode.trim());
    validate(name, 180)?;
    validate(sku, 80)?;
    if !barcode.is_empty() {
        validate(barcode, 80)?
    }
    let barcode = (!barcode.is_empty()).then_some(barcode);
    if db.query_row("SELECT EXISTS(SELECT 1 FROM products WHERE id!=coalesce(?1,0) AND (sku IN (?2,?3) OR barcode IN (?2,?3)))",params![id,sku,barcode],|r|r.get::<_,bool>(0))?{return Err(Error("SKU or barcode already belongs to another product, possibly archived."))}
    let cat = category(db, f.category.trim())?;
    let (cost, price) = (cents(&f.cost)?, cents(&f.price)?);
    quantity(f.reorder)?;
    quantity(f.stock)?;
    let (product, previous) = if let Some(id) = id {
        let (previous, _) = active(db, id)?;
        db.execute("UPDATE products SET name=?,sku=?,barcode=?,category_id=?,cost=?,price=?,reorder_level=? WHERE id=?",params![name,sku,barcode,cat,cost,price,f.reorder,id])?;
        (id, previous)
    } else {
        db.execute("INSERT INTO products(name,sku,barcode,category_id,cost,price,reorder_level) VALUES (?,?,?,?,?,?,?)",params![name,sku,barcode,cat,cost,price,f.reorder])?;
        (db.last_insert_rowid(), 0)
    };
    if (id.is_none() || import) && previous != f.stock {
        let reason = if import {
            "CSV import"
        } else {
            "Opening stock"
        };
        movement(db, product, actor, f.stock - previous, reason, reason)?;
    }
    Ok(product)
}

impl Store {
    pub(super) fn admin(&self) -> Result<i64> {
        let a = self.current()?;
        if a.role != "admin" {
            return Err(Error("Administrator access required."));
        }
        Ok(a.id)
    }
    pub fn catalog(&self) -> Result<Catalog> {
        self.product_list("", false, None)
    }
    pub fn product_list(
        &self,
        query: &str,
        only: bool,
        paging: Option<(u32, u32)>,
    ) -> Result<Catalog> {
        self.current()?;
        let term = query.trim().to_lowercase();
        let source = "FROM products p LEFT JOIN categories c ON c.id=p.category_id
          LEFT JOIN balances b ON p.id=b.product_id WHERE p.archived_at IS NULL";
        let filter="AND (NOT ?1 OR coalesce(stock,0)<=reorder_level)
          AND (?2='' OR instr(pos_lower(p.name),?2) OR instr(pos_lower(sku),?2) OR instr(pos_lower(coalesce(barcode,'')),?2))";
        let (total, low, limit, offset) = if let Some((page, size)) = paging {
            let total = self.db.query_row(
                &format!("SELECT count(*) {source} {filter}"),
                params![only, term],
                |r| r.get(0),
            )?;
            let low = self.db.query_row(
                &format!("SELECT count(*) {source} AND coalesce(stock,0)<=reorder_level"),
                [],
                |r| r.get(0),
            )?;
            let (limit, offset) = page_bounds(total, page, size)?;
            (total, low, limit, offset)
        } else {
            (0, 0, -1, 0)
        };
        let products:Vec<Product>=self.db.prepare(&format!("SELECT p.id,p.name,sku,coalesce(barcode,''),coalesce(c.name,''),cost,price,coalesce(stock,0),reorder_level,photo_path IS NOT NULL {source} {filter} ORDER BY p.name COLLATE NOCASE,p.id LIMIT ?3 OFFSET ?4"))?.query_map(params![only,term,limit,offset],|r|Ok(Product{id:r.get(0)?,fields:Fields{name:r.get(1)?,sku:r.get(2)?,barcode:r.get(3)?,category:r.get(4)?,cost:money(r.get(5)?),price:money(r.get(6)?),stock:r.get(7)?,reorder:r.get(8)?},photo:r.get(9)?}))?.collect::<rusqlite::Result<_>>()?;
        let (total, low) = if paging.is_none() {
            (
                products.len() as i64,
                products
                    .iter()
                    .filter(|p| p.fields.stock <= p.fields.reorder)
                    .count() as i64,
            )
        } else {
            (total, low)
        };
        let categories = self
            .db
            .prepare("SELECT id,name FROM categories WHERE archived_at IS NULL ORDER BY name")?
            .query_map([], |r| {
                Ok(Category {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let currency = self
            .db
            .query_row("SELECT currency FROM store_settings", [], |r| r.get(0))?;
        Ok(Catalog {
            total,
            low,
            products,
            categories,
            currency,
        })
    }
    #[cfg(test)]
    pub fn history(&self, id: i64) -> Result<Vec<Movement>> {
        Ok(self.movement_page(id, 0, 100)?.0)
    }
    pub fn movement_page(&self, id: i64, page: u32, size: u32) -> Result<(Vec<Movement>, i64)> {
        self.current()?;
        let total = self.db.query_row(
            "SELECT count(*) FROM stock_movements WHERE product_id=?",
            [id],
            |r| r.get(0),
        )?;
        let (limit, offset) = page_bounds(total, page, size)?;
        let rows=self.db.prepare("SELECT quantity_delta,kind,reason,display_name,m.created_at FROM stock_movements m JOIN users u ON u.id=m.user_id WHERE product_id=? ORDER BY m.id DESC LIMIT ? OFFSET ?")?.query_map([id,limit,offset],|r|Ok(Movement{delta:r.get(0)?,kind:r.get(1)?,reason:r.get(2)?,actor:r.get(3)?,time:r.get(4)?}))?.collect::<rusqlite::Result<_>>()?;
        Ok((rows, total))
    }
    pub fn photo(&self, id: i64) -> Result<String> {
        self.current()?;
        let name = active(&self.db, id)?.1.ok_or(Error("No product photo."))?;
        let data = fs::read(photo_file(&self.photos, &name)?)
            .map_err(|_| Error("Product photo is unavailable."))?;
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(data)))
    }
    pub fn change(&mut self, change: Change) -> Result<()> {
        let actor = self.admin()?;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        let mut old = None;
        let mut new = None;
        match change {
            Change::Save { id, fields, photo } => {
                let product = save(&tx, id, &fields, actor, false)?;
                if let Some(data) = photo {
                    old = active(&tx, product)?.1;
                    if !data.is_empty() {
                        new = Some(write_photo(&self.photos, &data)?);
                    }
                    if let Err(e) = tx.execute(
                        "UPDATE products SET photo_path=? WHERE id=?",
                        params![new, product],
                    ) {
                        cleanup(&self.photos, new);
                        return Err(e.into());
                    }
                }
            }
            Change::Archive { id } => {
                active(&tx, id)?;
                tx.execute(
                    "UPDATE products SET archived_at=CURRENT_TIMESTAMP WHERE id=?",
                    [id],
                )?;
            }
            Change::Category { id, name } => {
                let name = name.trim();
                validate(name, 80)?;
                if tx.query_row("SELECT EXISTS(SELECT 1 FROM categories WHERE name=? AND id!=coalesce(?,0) AND archived_at IS NULL)",params![name,id],|r|r.get::<_,bool>(0))?{return Err(Error("Category already exists."))}
                if let Some(id) = id {
                    if tx.execute(
                        "UPDATE categories SET name=? WHERE id=? AND archived_at IS NULL",
                        params![name, id],
                    )? == 0
                    {
                        return Err(Error("Category unavailable."));
                    }
                } else {
                    category(&tx, name)?;
                }
            }
            Change::RemoveCategory { id } => {
                if tx.query_row("SELECT EXISTS(SELECT 1 FROM products WHERE category_id=? AND archived_at IS NULL)",[id],|r|r.get::<_,bool>(0))?{return Err(Error("Reassign active products before archiving this category."))}
                tx.execute(
                    "UPDATE categories SET archived_at=CURRENT_TIMESTAMP WHERE id=?",
                    [id],
                )?;
            }
            Change::Adjust {
                id,
                mode,
                qty,
                reason,
                expected,
            } => {
                let (before, _) = active(&tx, id)?;
                if before != expected {
                    return Err(Error("Stock changed. Reopen the product before adjusting."));
                }
                let delta = stock_delta(before, &mode, qty)?;
                movement(&tx, id, actor, delta, &mode, &reason)?;
            }
        }
        if let Err(e) = tx.commit() {
            cleanup(&self.photos, new);
            return Err(e.into());
        }
        cleanup(&self.photos, old);
        Ok(())
    }
}

pub(super) fn photo_file(dir: &Path, name: &str) -> Result<std::path::PathBuf> {
    if name.len() != 36
        || !name.ends_with(".png")
        || !name.bytes().take(32).all(|b| b.is_ascii_hexdigit())
    {
        return Err(Error("Invalid photo path."));
    }
    Ok(dir.join(name))
}
fn cleanup(dir: &Path, name: Option<String>) {
    if let Some(path) = name.and_then(|n| photo_file(dir, &n).ok()) {
        let _ = fs::remove_file(path);
    }
}
fn write_photo(dir: &Path, data: &str) -> Result<String> {
    use image::{ImageFormat, ImageReader, Limits};
    let bad = || Error("Choose a valid JPG, PNG or WebP up to 8 MB and 6000 px per side.");
    if data.len() > 11200000 {
        return Err(bad());
    }
    let bytes = STANDARD.decode(data).map_err(|_| bad())?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(bad());
    }
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| bad())?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)
    ) {
        return Err(bad());
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|_| bad())?;
    let img = if img.width() > 512 || img.height() > 512 {
        img.thumbnail(512, 512)
    } else {
        img
    };
    let mut random = [0u8; 16];
    rand_core::RngCore::fill_bytes(&mut OsRng, &mut random);
    let name = format!("{:032x}.png", u128::from_le_bytes(random));
    let io = || Error("Could not save photo. Check storage and folder permissions.");
    fs::create_dir_all(dir).map_err(|_| io())?;
    let path = photo_file(dir, &name)?;
    if img.save(&path).is_err() {
        let _ = fs::remove_file(path);
        return Err(io());
    }
    Ok(name)
}
