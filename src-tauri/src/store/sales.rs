use super::inventory::{cents, money};
use super::*;
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
#[cfg(test)]
mod tests;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Discount {
    percent: bool,
    value: String,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Line {
    id: i64,
    qty: i64,
    price: String,
    discount: Discount,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Cart {
    lines: Vec<Line>,
    discount: Discount,
    held: Option<i64>,
}
#[derive(Deserialize)]
pub struct Payment {
    method: String,
    value: String,
    request: String,
    expected: String,
}
struct Stock {
    name: String,
    category: String,
    price: i64,
    cost: i64,
    available: i64,
}
struct Totals {
    subtotal: i64,
    items: i64,
    cart: i64,
    tax: i64,
    total: i64,
    lines: Vec<Amounts>,
}
struct Amounts {
    item: i64,
    cart: i64,
    tax: i64,
    total: i64,
}
const TOO_LARGE: Error = Error("Sale amount is too large.");
const INVALID: Error = Error("Invalid cart. Review the items and quantities.");
const STALE: Error = Error("The held sale changed. Refresh before continuing.");
fn rate(base: i64, bps: i64) -> i64 {
    ((base as i128 * bps as i128 + 5000) / 10000) as i64
}
fn discount(base: i64, d: &Discount) -> Result<i64> {
    if d.value.is_empty() {
        return Ok(0);
    }
    let v = cents(&d.value)?;
    if d.percent {
        if v > 10000 {
            return Err(Error("Discount cannot exceed 100%."));
        }
        Ok(rate(base, v))
    } else if v > base {
        Err(Error("Discount exceeds the amount available."))
    } else {
        Ok(v)
    }
}
// Use integer remainders so allocated lines sum exactly to the receipt.
fn allocate(amount: i64, weights: &[i64]) -> Vec<i64> {
    let sum = weights.iter().sum::<i64>() as i128;
    if sum == 0 || amount == 0 {
        return vec![0; weights.len()];
    }
    let mut ranked = Vec::new();
    let mut out = Vec::new();
    for (i, w) in weights.iter().enumerate() {
        let product = *w as i128 * amount as i128;
        out.push((product / sum) as i64);
        ranked.push((-(product % sum), i));
    }
    ranked.sort_unstable();
    for (_, i) in ranked
        .into_iter()
        .take((amount - out.iter().sum::<i64>()) as usize)
    {
        out[i] += 1
    }
    out
}
fn calculate(cart: &Cart, stocks: &[Stock], bps: i64) -> Result<Totals> {
    if cart.lines.is_empty() || cart.lines.len() != stocks.len() {
        return Err(INVALID);
    }
    let mut ids = HashSet::new();
    let mut subtotal = 0i64;
    let mut items = 0;
    let mut lines = vec![];
    let mut weights = vec![];
    for (l, s) in cart.lines.iter().zip(stocks) {
        if !ids.insert(l.id) || l.qty <= 0 {
            return Err(INVALID);
        }
        if l.qty > s.available {
            return Err(Error("Insufficient stock. Refresh and review quantities."));
        }
        if cents(&l.price)? != s.price {
            return Err(Error("A price changed. Refresh the cart before paying."));
        }
        let gross = s.price.checked_mul(l.qty).ok_or(TOO_LARGE)?;
        subtotal = subtotal.checked_add(gross).ok_or(TOO_LARGE)?;
        s.cost.checked_mul(l.qty).ok_or(TOO_LARGE)?;
        let item = discount(gross, &l.discount)?;
        items += item;
        weights.push(gross - item);
        lines.push(Amounts {
            item,
            cart: 0,
            tax: 0,
            total: 0,
        });
    }
    let cart = discount(subtotal - items, &cart.discount)?;
    let net = subtotal - items - cart;
    let tax = rate(net, bps);
    let total = net.checked_add(tax).ok_or(TOO_LARGE)?;
    let shares = allocate(cart, &weights);
    for ((l, w), share) in lines.iter_mut().zip(&mut weights).zip(shares) {
        l.cart = share;
        *w -= share;
    }
    for ((l, w), share) in lines.iter_mut().zip(&weights).zip(allocate(tax, &weights)) {
        l.tax = share;
        l.total = w + share;
    }
    Ok(Totals {
        subtotal,
        items,
        cart,
        tax,
        total,
        lines,
    })
}
fn quote(db: &Connection, cart: &Cart) -> Result<(Vec<Stock>, Totals, i64)> {
    let bps = db.query_row("SELECT tax_bps FROM store_settings", [], |r| r.get(0))?;
    let mut stmt=db.prepare("SELECT p.name,coalesce(c.name,''),p.price,p.cost,coalesce((SELECT sum(quantity_delta) FROM stock_movements WHERE product_id=p.id),0) FROM products p LEFT JOIN categories c ON c.id=p.category_id WHERE p.id=? AND p.archived_at IS NULL")?;
    let mut stocks = vec![];
    for l in &cart.lines {
        stocks.push(
            stmt.query_row([l.id], |r| {
                Ok(Stock {
                    name: r.get(0)?,
                    category: r.get(1)?,
                    price: r.get(2)?,
                    cost: r.get(3)?,
                    available: r.get(4)?,
                })
            })
            .optional()?
            .ok_or(Error("An item is no longer available. Refresh the cart."))?,
        );
    }
    let amounts = calculate(cart, &stocks, bps)?;
    Ok((stocks, amounts, bps))
}
impl Totals {
    fn view(&self) -> Value {
        json!({"subtotal":money(self.subtotal),"items":money(self.items),"cart":money(self.cart),"tax":money(self.tax),"total":money(self.total),
 "lines":self.lines.iter().map(|l|json!({"total":money(l.total),"discount":money(l.cart+l.item),"tax":money(l.tax)})).collect::<Vec<_>>()})
    }
}
fn remove_hold(db: &Connection, user: i64, id: i64) -> Result<()> {
    if db.execute(
        "DELETE FROM held_carts WHERE id=? AND user_id=?",
        params![id, user],
    )? != 1
    {
        return Err(STALE);
    }
    Ok(())
}
fn decode(value: String) -> Result<Discount> {
    serde_json::from_str(&value).map_err(|_| INVALID)
}
fn encode(d: &Discount) -> Result<String> {
    serde_json::to_string(d).map_err(|_| INVALID)
}
fn cash_change(total: i64, received: i64) -> Result<i64> {
    if received < total {
        return Err(Error("Cash received is below the total."));
    }
    Ok(received - total)
}
impl Store {
    pub fn preview(&self, cart: Cart) -> Result<Value> {
        self.current()?;
        Ok(quote(&self.db, &cart)?.1.view())
    }
    pub fn held(&self) -> Result<Option<Cart>> {
        let user = self.current()?.id;
        let row = self
            .db
            .query_row(
                "SELECT id,discount FROM held_carts WHERE user_id=?",
                [user],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?;
        let Some((id, d)) = row else { return Ok(None) };
        let mut stmt=self.db.prepare("SELECT product_id,qty,price,discount FROM held_items WHERE cart_id=? ORDER BY position")?;
        let mut rows = stmt.query([id])?;
        let mut lines = vec![];
        while let Some(r) = rows.next()? {
            lines.push(Line {
                id: r.get(0)?,
                qty: r.get(1)?,
                price: money(r.get(2)?),
                discount: decode(r.get(3)?)?,
            })
        }
        Ok(Some(Cart {
            lines,
            discount: decode(d)?,
            held: Some(id),
        }))
    }
    pub fn hold(&mut self, cart: Cart) -> Result<()> {
        let user = self.current()?.id;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        quote(&tx, &cart)?;
        if let Some(id) = cart.held {
            remove_hold(&tx, user, id)?
        }
        if tx.execute(
            "INSERT OR IGNORE INTO held_carts(user_id,discount) VALUES(?,?)",
            params![user, encode(&cart.discount)?],
        )? != 1
        {
            return Err(Error("Resume or cancel the existing held sale first."));
        }
        let id = tx.last_insert_rowid();
        for (i, l) in cart.lines.iter().enumerate() {
            tx.execute("INSERT INTO held_items(cart_id,position,product_id,qty,price,discount) VALUES(?,?,?,?,?,?)",params![id,i,l.id,l.qty,cents(&l.price)?,encode(&l.discount)?])?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn discard(&self, id: i64) -> Result<()> {
        remove_hold(&self.db, self.current()?.id, id)
    }
    pub fn checkout(&mut self, cart: Cart, pay: Payment) -> Result<Value> {
        let user = self.current()?;
        if !(16..=80).contains(&pay.request.len())
            || !pay
                .request
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(INVALID);
        }
        let tx = self.db.transaction_with_behavior(Immediate)?;
        if let Some(data) = tx
            .query_row(
                "SELECT receipt FROM sales WHERE request_id=? AND cashier_id=?",
                params![pay.request, user.id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return serde_json::from_str(&data).map_err(|_| Error("Cannot load saved receipt."));
        }
        let (stocks, t, bps) = quote(&tx, &cart)?;
        if money(t.total) != pay.expected {
            return Err(Error("Total changed. Review before paying."));
        }
        let (cash, change, reference) = match pay.method.as_str() {
            "Cash" => {
                let received = inventory::decimal_cents(&pay.value, 17)?;
                (Some(received), Some(cash_change(t.total, received)?), None)
            }
            "E-wallet"
                if !pay.value.trim().is_empty()
                    && pay.value.len() <= 120
                    && !pay.value.chars().any(char::is_control) =>
            {
                (None, None, Some(pay.value.trim()))
            }
            _ => return Err(Error("Enter a valid e-wallet reference.")),
        };
        if let Some(id) = cart.held {
            remove_hold(&tx, user.id, id)?
        }
        let (store, address, footer, currency, paper): (String, String, String, String, i64) = tx
            .query_row(
            "SELECT name,address,receipt_footer,currency,paper_mm FROM store_settings",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        let (sale,stamp):(i64,String)=tx.query_row("INSERT INTO sales(request_id,cashier_id,currency,subtotal,item_discount,cart_discount,tax_bps,tax,total,receipt) VALUES(?,?,?,?,?,?,?,?,?,'') RETURNING id,datetime(sold_at,'localtime')",params![pay.request,user.id,currency,t.subtotal,t.items,t.cart,bps,t.tax,t.total],|r|Ok((r.get(0)?,r.get(1)?)))?;
        let mut receipt = t.view();
        for (i, ((l, s), a)) in cart.lines.iter().zip(&stocks).zip(&t.lines).enumerate() {
            tx.execute("INSERT INTO sale_items(sale_id,product_id,name,category,price,cost,qty,item_discount,cart_discount,tax,total) VALUES(?,?,?,?,?,?,?,?,?,?,?)",params![sale,l.id,s.name,s.category,s.price,s.cost,l.qty,a.item,a.cart,a.tax,a.total])?;
            let item = tx.last_insert_rowid();
            tx.execute("INSERT INTO stock_movements(product_id,quantity_delta,kind,reason,user_id,sale_item_id) VALUES(?,?,'Sale',?,?,?)",params![l.id,-l.qty,format!("Sale #{sale:06}"),user.id,item])?;
            let row = &mut receipt["lines"][i];
            row["name"] = json!(s.name);
            row["qty"] = json!(l.qty);
            row["price"] = json!(money(s.price));
        }
        tx.execute("INSERT INTO payments(sale_id,method,amount,tendered,change_due,reference) VALUES(?,?,?,?,?,?)",params![sale,pay.method,t.total,cash,change,reference])?;
        receipt["header"] = json!({"number":format!("{sale:06}"),"store":store,"address":address,"footer":footer,"currency":currency,"paper":paper,"time":stamp,"cashier":user.name,"method":pay.method,"cash":cash.map(money),"change":change.map(money),"reference":reference});
        tx.execute(
            "UPDATE sales SET receipt=? WHERE id=?",
            params![receipt.to_string(), sale],
        )?;
        tx.commit()?;
        Ok(receipt)
    }
}
