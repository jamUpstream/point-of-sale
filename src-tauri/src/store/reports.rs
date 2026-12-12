use super::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Clone)]
pub struct Period {
    pub currency: Option<String>,
    pub days: u8,
    pub from: String,
    pub to: String,
}
#[derive(Deserialize)]
pub struct Count {
    pub currency: Option<String>,
    pub day: String,
    pub opening: String,
    pub actual: String,
    pub expected: String,
    pub prior: Option<i64>,
}
#[derive(Serialize)]
pub struct Saved {
    pub id: i64,
    pub opening: String,
    pub expected: String,
    pub actual: String,
    pub difference: String,
    pub admin: String,
    pub time: String,
}
#[derive(Serialize)]
pub struct Report {
    pub currencies: Vec<String>,
    pub from: String,
    pub to: String,
    pub today: String,
    pub currency: String,
    pub sales: String,
    pub transactions: i64,
    pub reversals: i64,
    pub profit: String,
    pub low: i64,
    pub tax: String,
    pub discounts: String,
    pub cash: String,
    pub wallet: String,
    pub chart: Vec<(String, String)>,
    pub categories: Vec<(String, String)>,
    pub best: Vec<(String, i64)>,
    pub drawer: String,
    pub counts: Vec<Saved>,
}
fn amount(v: i128) -> String {
    let n = v.unsigned_abs();
    format!("{}{}.{:02}", if v < 0 { "-" } else { "" }, n / 100, n % 100)
}
fn validate(db: &Connection, date: &str) -> Result<()> {
    if date.len()!=10||!db.query_row("SELECT date(?1,'+0 days') IS ?1 AND ?1 BETWEEN '0001-01-01' AND date('now','localtime')",[date],|r|r.get::<_,bool>(0))?{
 return Err(Error("Choose a valid business date through today."))
 }
    Ok(())
}
fn drawer_net(db: &Connection, day: &str, currency: &str) -> Result<i64> {
    Ok(db.query_row("SELECT coalesce(sum(amount),0) FROM report_events WHERE day=?1 AND method='Cash' AND currency=?2",params![day,currency],|r|r.get(0))?)
}
fn currencies(db: &Connection) -> Result<Vec<String>> {
    let mut stmt=db.prepare("SELECT currency FROM store_settings UNION SELECT currency FROM sales UNION SELECT currency FROM cash_counts")?;
    let all = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(all)
}
impl Store {
    pub fn record_count(&mut self, c: Count) -> Result<()> {
        let admin = self.admin()?;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        validate(&tx, &c.day)?;
        let opening = inventory::decimal_cents(&c.opening, 17)?;
        let actual = inventory::decimal_cents(&c.actual, 17)?;
        let currency: String =
            tx.query_row("SELECT currency FROM store_settings", [], |r| r.get(0))?;
        let currency = c.currency.unwrap_or(currency);
        if !currencies(&tx)?.contains(&currency) {
            return Err(Error("Invalid currency."));
        }
        let net = drawer_net(&tx, &c.day, &currency)?;
        const TOO_LARGE: Error = Error("Cash count exceeds the supported amount.");
        let expected = opening.checked_add(net).ok_or(TOO_LARGE)?;
        let difference = actual.checked_sub(expected).ok_or(TOO_LARGE)?;
        let prior: Option<i64> = tx.query_row(
            "SELECT max(id) FROM cash_counts WHERE business_date=? AND currency=?",
            params![c.day, currency],
            |r| r.get(0),
        )?;
        if prior != c.prior || amount(expected.into()) != c.expected {
            return Err(Error(
                "Cash activity or the saved count changed. Refresh Reports and check again.",
            ));
        }
        tx.execute("INSERT INTO cash_counts(business_date,currency,opening,expected,actual,difference,admin_id,prior_id) VALUES(?,?,?,?,?,?,?,?)",params![c.day,currency,opening,expected,actual,difference,admin,prior])?;
        tx.commit()?;
        Ok(())
    }
    pub fn report(&mut self, p: Period) -> Result<Report> {
        self.admin()?;
        let tx = self.db.transaction()?;
        let (today, currency): (String, String) = tx.query_row(
            "SELECT date('now','localtime'),currency FROM store_settings",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let currencies = currencies(&tx)?;
        let currency = p.currency.unwrap_or(currency);
        if !currencies.contains(&currency) {
            return Err(Error("Invalid currency."));
        }
        let (from, to) = match p.days {
            1 | 7 | 30 => (
                tx.query_row(
                    "SELECT date(?1,?2)",
                    params![today, format!("-{} days", p.days - 1)],
                    |r| r.get(0),
                )?,
                today.clone(),
            ),
            0 => {
                validate(&tx, &p.from)?;
                validate(&tx, &p.to)?;
                if p.from > p.to {
                    return Err(Error("Start date must be on or before end date."));
                }
                (p.from, p.to)
            }
            _ => return Err(Error("Invalid report period.")),
        };
        let mut days = BTreeMap::<String, i128>::new();
        for i in 0..7 {
            let date: String = tx.query_row(
                "SELECT date(?1,?2)",
                params![to, format!("-{i} days")],
                |r| r.get(0),
            )?;
            days.insert(date, 0);
        }
        let (mut cash, mut wallet) = (0i128, 0i128);
        let (mut transactions, mut reversals) = (0, 0);
        {
            let mut stmt=tx.prepare("SELECT day,method,amount,direction,currency FROM report_events WHERE day BETWEEN ? AND ?")?;
            let mut rows =
                stmt.query(params![from.as_str().min(days.keys().next().unwrap()), to])?;
            while let Some(row) = rows.next()? {
                let date: String = row.get(0)?;
                let value = i128::from(row.get::<_, i64>(2)?);
                if row.get::<_, String>(4)? != currency {
                    continue;
                }
                if let Some(v) = days.get_mut(&date) {
                    *v += value
                }
                if date < from {
                    continue;
                }
                if row.get::<_, i64>(3)? > 0 {
                    transactions += 1
                } else {
                    reversals += 1
                }
                if row.get::<_, String>(1)? == "Cash" {
                    cash += value
                } else {
                    wallet += value
                }
            }
        }
        let mut groups = BTreeMap::<String, i128>::new();
        let mut products = BTreeMap::<i64, (String, i64)>::new();
        let (mut profit, mut discounts, mut tax) = (0i128, 0i128, 0i128);
        {
            let mut stmt=tx.prepare("SELECT e.direction,i.product_id,i.name,i.category,i.qty,i.total,i.tax,i.cost,i.item_discount,i.cart_discount
 FROM report_events e JOIN sale_items i ON i.sale_id=e.sale_id WHERE day BETWEEN ? AND ? AND e.currency=? ORDER BY i.id")?;
            let mut rows = stmt.query(params![from, to, currency])?;
            while let Some(row) = rows.next()? {
                let sign: i64 = row.get(0)?;
                let qty = row.get::<_, i64>(4)? * sign;
                let signed = |i: usize| -> Result<i128> {
                    Ok(i128::from(row.get::<_, i64>(i)?) * i128::from(sign))
                };
                let total = signed(5)?;
                tax += signed(6)?;
                discounts += signed(8)? + signed(9)?;
                profit += total - signed(6)? - i128::from(row.get::<_, i64>(7)?) * i128::from(qty);
                let cat: String = row.get(3)?;
                *groups
                    .entry(if cat.is_empty() {
                        "Uncategorized".into()
                    } else {
                        cat
                    })
                    .or_default() += total;
                let item = products.entry(row.get(1)?).or_default();
                item.0 = row.get(2)?;
                item.1 += qty;
            }
        }
        let mut best: Vec<_> = products.into_values().filter(|(_, qty)| *qty > 0).collect();
        best.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        best.truncate(5);
        let low=tx.query_row("SELECT count(*) FROM products p LEFT JOIN balances b ON b.product_id=p.id WHERE archived_at IS NULL AND coalesce(stock,0)<=reorder_level",[],|r|r.get(0))?;
        let counts=tx.prepare("SELECT c.id,opening,expected,actual,difference,u.display_name,datetime(counted_at,'localtime') FROM cash_counts c JOIN users u ON u.id=c.admin_id WHERE business_date=? AND c.currency=? ORDER BY c.id DESC")?
 .query_map(params![to,currency],|r|{
 let fmt=|i:usize|->rusqlite::Result<String>{Ok(amount(r.get::<_,i64>(i)?.into()))};
 Ok(Saved{id:r.get(0)?,opening:fmt(1)?,expected:fmt(2)?,actual:fmt(3)?,difference:fmt(4)?,admin:r.get(5)?,time:r.get(6)?})
 })?.collect::<rusqlite::Result<_>>()?;
        let drawer = amount(drawer_net(&tx, &to, &currency)?.into());
        let format_rows =
            |map: BTreeMap<String, i128>| map.into_iter().map(|(k, v)| (k, amount(v))).collect();
        Ok(Report {
            currencies,
            from,
            to,
            today,
            currency,
            sales: amount(cash + wallet),
            transactions,
            reversals,
            profit: amount(profit),
            low,
            tax: amount(tax),
            discounts: amount(discounts),
            cash: amount(cash),
            wallet: amount(wallet),
            chart: format_rows(days),
            categories: format_rows(groups),
            best,
            drawer,
            counts,
        })
    }
}
impl Report {
    pub fn csv(&self) -> Result<Vec<u8>> {
        let bad = || Error("Could not generate report CSV.");
        let mut w = csv::Writer::from_writer(Vec::new());
        w.write_record(["section", "from", "to", "label", "value", "unit"])
            .map_err(|_| bad())?;
        let mut write =
            |section: &str, start: &str, label: &str, value: &str, unit: &str| -> Result<()> {
                let label = if label.trim_start().starts_with(['=', '+', '-', '@']) {
                    format!("'{label}")
                } else {
                    label.to_string()
                };
                w.write_record([
                    section,
                    start,
                    if matches!(section, "Summary" | "Category" | "Best sellers") {
                        &self.to
                    } else {
                        start
                    },
                    &label,
                    value,
                    unit,
                ])
                .map_err(|_| bad())
            };
        let cur = &self.currency;
        for (key, value) in [
            ("Net sales", &self.sales),
            ("Gross profit", &self.profit),
            ("Tax", &self.tax),
            ("Discounts", &self.discounts),
            ("Cash", &self.cash),
            ("E-wallet", &self.wallet),
        ] {
            write("Summary", &self.from, key, value, cur)?
        }
        write(
            "Summary",
            &self.from,
            "Transactions",
            &self.transactions.to_string(),
            "sales",
        )?;
        write(
            "Summary",
            &self.from,
            "Reversals",
            &self.reversals.to_string(),
            "sales",
        )?;
        write(
            "Inventory",
            &self.today,
            "Low or out of stock",
            &self.low.to_string(),
            "products",
        )?;
        for (date, v) in &self.chart {
            write("Seven-day chart", date, "Net sales", v, cur)?
        }
        for (name, v) in &self.categories {
            write("Category", &self.from, name, v, cur)?
        }
        for (name, v) in &self.best {
            write("Best sellers", &self.from, name, &v.to_string(), "units")?
        }
        write("Drawer", &self.to, "Net cash activity", &self.drawer, cur)?;
        for c in &self.counts {
            let section = format!("Count #{} {} {}", c.id, c.time, c.admin);
            for (name, v) in [
                ("Opening", &c.opening),
                ("Expected", &c.expected),
                ("Actual", &c.actual),
                ("Difference", &c.difference),
            ] {
                write(&section, &self.to, name, v, cur)?
            }
        }
        w.into_inner().map_err(|_| bad())
    }
}
