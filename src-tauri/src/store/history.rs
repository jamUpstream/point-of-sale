use super::*;
use inventory::money;
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, Default)]
pub struct Filters {
    pub from: String,
    pub to: String,
    pub cashier: Option<i64>,
    pub method: String,
    pub status: String,
    pub page: u32,
    pub size: Option<u32>,
}
const UNAVAILABLE: Error = Error("Sale unavailable.");
impl Store {
    pub fn sales_list(&self, f: Filters) -> Result<Value> {
        let user = self.current()?;
        for date in [&f.from, &f.to] {
            if !date.is_empty()
                && (date.len() != 10
                    || !self
                        .db
                        .query_row("SELECT date(?1,'+0 days') IS ?1", [date], |r| {
                            r.get::<_, bool>(0)
                        })?)
            {
                return Err(Error("Choose a valid date."));
            }
        }
        if !f.to.is_empty() && f.from > f.to {
            return Err(Error("Start date must be on or before end date."));
        }
        if !matches!(f.method.as_str(), "" | "Cash" | "E-wallet")
            || !matches!(f.status.as_str(), "" | "Void" | "Refund")
        {
            return Err(Error("Invalid history filter."));
        }
        let mut cashiers = Vec::new();
        let cashier = if user.role == "admin" {
            cashiers=self.db.prepare("SELECT id,display_name FROM users WHERE EXISTS (SELECT 1 FROM sales WHERE cashier_id=users.id) ORDER BY display_name,id")?.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?})))?.collect::<rusqlite::Result<_>>()?;
            f.cashier
        } else {
            Some(user.id)
        };
        let source=" FROM sales s JOIN payments p ON p.sale_id=s.id LEFT JOIN reversals r ON r.sale_id=s.id
 WHERE (?1 IS NULL OR s.cashier_id=?1) AND s.business_date>=?2 AND (?3='' OR s.business_date<=?3)
 AND (?4='' OR p.method=?4) AND (?5='' OR r.kind=?5)";
        let total = self.db.query_row(
            &format!("SELECT count(*) {source}"),
            params![cashier, f.from, f.to, f.method, f.status],
            |r| r.get(0),
        )?;
        let (limit, offset) = page_bounds(total, f.page, f.size.unwrap_or(50))?;
        let mut stmt=self.db.prepare(&format!("SELECT s.id,json_extract(s.receipt,'$.header.time'),json_extract(s.receipt,'$.header.cashier'),p.method,s.total,s.currency,r.kind {source} ORDER BY s.id DESC LIMIT ?6 OFFSET ?7"))?;
        let mut rows = stmt.query(params![
            cashier, f.from, f.to, f.method, f.status, limit, offset
        ])?;
        let mut sales = Vec::new();
        while let Some(row) = rows.next()? {
            let id: i64 = row.get(0)?;
            sales.push(json!({"id":id,"number":format!("{id:06}"),"time":row.get::<_,String>(1)?,"cashier":row.get::<_,String>(2)?,"method":row.get::<_,String>(3)?,"total":money(row.get(4)?),"currency":row.get::<_,String>(5)?,"kind":row.get::<_,Option<String>>(6)?}))
        }
        Ok(json!({"sales":sales,"cashiers":cashiers,"total":total}))
    }
    pub fn sale_detail(&self, id: i64) -> Result<Value> {
        let user = self.current()?;
        let text: String = self
            .db
            .query_row(
                "SELECT receipt FROM sales WHERE id=? AND (cashier_id=? OR ?='admin')",
                params![id, user.id, user.role],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(UNAVAILABLE)?;
        let receipt: Value =
            serde_json::from_str(&text).map_err(|_| Error("Could not read the saved receipt."))?;
        let reversal=self.db.query_row("SELECT r.kind,r.reason,u.display_name,datetime(r.created_at,'localtime') FROM reversals r JOIN users u ON u.id=r.admin_id WHERE r.sale_id=?",[id],|r|Ok(json!({"kind":r.get::<_,String>(0)?,"reason":r.get::<_,String>(1)?,"admin":r.get::<_,String>(2)?,"time":r.get::<_,String>(3)?}))).optional()?;
        Ok(json!({"receipt":receipt,"reversal":reversal}))
    }
    pub fn reverse_sale(&mut self, id: i64, kind: &str, reason: &str) -> Result<()> {
        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > 240 || reason.chars().any(char::is_control)
        {
            return Err(Error("Enter a reason of 1 to 240 characters."));
        }
        if !matches!(kind, "Void" | "Refund") {
            return Err(Error("Choose Void or Refund."));
        }
        let actor = self.session.ok_or(Error("Sign in first."))?;
        let tx = self.db.transaction_with_behavior(Immediate)?;
        if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE id=? AND active=1 AND role='admin')",
            [actor],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error("Administrator access required."));
        }
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM reversals WHERE sale_id=?)",
            [id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error(
                "This sale has already been voided or refunded. Refresh History.",
            ));
        }
        let reversal = tx
            .query_row(
                "INSERT INTO reversals(sale_id,kind,admin_id,reason,amount,method)
 SELECT s.id,?1,?2,?3,p.amount,p.method FROM sales s JOIN payments p ON s.id=p.sale_id
 WHERE s.id=?4 AND s.total=p.amount RETURNING id",
                params![kind, actor, reason, id],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .ok_or(UNAVAILABLE)?;
        let count: usize = tx.query_row(
            "SELECT count(*) FROM sale_items WHERE sale_id=?",
            [id],
            |r| r.get(0),
        )?;
        let restored=tx.execute("INSERT INTO stock_movements(product_id,quantity_delta,kind,reason,user_id,sale_item_id,reversal_id)
 SELECT m.product_id,-m.quantity_delta,?1,?2,?3,i.id,?4 FROM sale_items i
 JOIN stock_movements m ON m.sale_item_id=i.id AND m.kind='Sale' AND m.product_id=i.product_id AND m.quantity_delta=-i.qty
 WHERE i.sale_id=?5",params![kind,reason,actor,reversal,id]).map_err(|_|Error("Stock could not be restored. Check inventory limits. No changes were made."))?;
        if count == 0 || restored != count {
            return Err(Error(
                "Stock records do not match this sale. No changes were made.",
            ));
        }
        tx.commit()?;
        Ok(())
    }
}
