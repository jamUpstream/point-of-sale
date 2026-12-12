use super::*;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct Details {
    pub name: String,
    pub address: String,
    pub footer: String,
    pub currency: String,
    pub tax: String,
    pub paper: i64,
}
#[derive(Deserialize)]
pub struct UserEdit {
    pub id: Option<i64>,
    pub name: String,
    pub role: String,
    pub active: bool,
    pub pin: String,
}

fn text(s: &str, n: usize) -> bool {
    s.chars().count() <= n && !s.chars().any(char::is_control)
}
pub fn hash_pin(pin: &str) -> Result<String> {
    check_pin(pin)?;
    Argon2::default()
        .hash_password(pin.as_bytes(), &SaltString::generate(&mut OsRng))
        .map_err(|_| Error("Could not secure the PIN."))
        .map(|v| v.to_string())
}
impl Store {
    pub fn settings(&self) -> Result<Value> {
        self.admin()?;
        let users=self.db.prepare("SELECT id,display_name,role,active FROM users ORDER BY active DESC,id")?.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"role":r.get::<_,String>(2)?,"active":r.get::<_,bool>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let details=self.db.query_row("SELECT name,address,receipt_footer,currency,tax_bps,paper_mm,datetime(last_backup,'localtime') FROM store_settings",[],|r|Ok(json!({"name":r.get::<_,String>(0)?,"address":r.get::<_,String>(1)?,"footer":r.get::<_,String>(2)?,"currency":r.get::<_,String>(3)?,"tax":inventory::money(r.get(4)?),"paper":r.get::<_,i64>(5)?,"backup":r.get::<_,Option<String>>(6)?})))?;
        Ok(json!({"users":users,"details":details}))
    }
    pub fn save_details(&self, d: Details) -> Result<()> {
        self.admin()?;
        let tax = inventory::cents(&d.tax)?;
        if !text(&d.name, 100)
            || !text(&d.address, 240)
            || !text(&d.footer, 240)
            || !matches!(d.paper, 58 | 80)
            || !matches!(d.currency.as_str(), "PHP" | "USD" | "EUR")
            || tax > 10000
        {
            return Err(Error(
                "Check store details, currency, paper size and tax rate (0–100%).",
            ));
        }
        self.db.execute("UPDATE store_settings SET name=?,address=?,receipt_footer=?,currency=?,tax_bps=?,paper_mm=? WHERE id=1",params![d.name.trim(),d.address.trim(),d.footer.trim(),d.currency,tax,d.paper])?;
        Ok(())
    }
    pub fn save_user(&mut self, u: UserEdit) -> Result<Account> {
        let actor = self.admin()?;
        let name = u.name.trim();
        if name.is_empty() || !text(name, 60) || !matches!(u.role.as_str(), "admin" | "cashier") {
            return Err(Error("Enter a name and choose a valid role."));
        }
        if u.id == Some(actor) && (!u.active || u.role != "admin") {
            return Err(Error("Keep your signed-in administrator account active."));
        }
        let hash = if u.id.is_none() || !u.pin.is_empty() {
            Some(hash_pin(&u.pin)?)
        } else {
            None
        };
        let tx = self.db.transaction_with_behavior(Immediate)?;
        if tx.query_row("SELECT EXISTS(SELECT 1 FROM users WHERE display_name=? COLLATE NOCASE AND id!=coalesce(?,0))",params![name,u.id],|r|r.get::<_,bool>(0))?{return Err(Error("That account name is already in use."))}
        if let Some(id) = u.id {
            if tx.execute("UPDATE users SET display_name=?1,role=?2,active=?3,pin_hash=coalesce(?4,pin_hash),failures=CASE WHEN ?4 IS NULL THEN failures ELSE 0 END,locked_until=CASE WHEN ?4 IS NULL THEN locked_until ELSE 0 END,updated_at=CURRENT_TIMESTAMP WHERE id=?5",params![name,u.role,u.active,hash,id])?!=1{return Err(Error("Account not found."))}
        } else {
            if !u.active {
                return Err(Error("New accounts must be active."));
            }
            tx.execute(
                "INSERT INTO users(display_name,role,pin_hash) VALUES(?,?,?)",
                params![name, u.role, hash],
            )?;
        }
        tx.commit()?;
        self.current()
    }
    pub fn start_demo(&mut self) -> Result<()> {
        self.admin()?;
        if self.demo.is_some() {
            return Err(Error("Demo mode is already active."));
        }
        let dir = tempfile::Builder::new()
            .prefix("simple-pos-demo-")
            .tempdir()
            .map_err(|_| Error("Cannot create the demo store."))?;
        let mut demo = Self::open(&dir.path().join("demo.sqlite3"))?;
        demo.create("Demo Admin", "1234")?;
        demo.save_user(UserEdit {
            id: None,
            name: "Demo Cashier".into(),
            role: "cashier".into(),
            active: true,
            pin: "5678".into(),
        })?;
        demo.db.execute("UPDATE store_settings SET name='Demo Corner Store',receipt_footer='Demo sale only',theme=?",[self.landing()?.theme])?;
        demo.import_csv(include_str!("demo.csv"))
            .map_err(|_| Error("Cannot load sample products."))?;
        for (index, (id, qty, price, total, method, value)) in [
            (1, 2, "12.50", "25.00", "Cash", "50"),
            (2, 1, "20.00", "20.00", "E-wallet", "DEMO-002"),
            (5, 3, "22.50", "67.50", "Cash", "100"),
        ]
        .iter()
        .enumerate()
        {
            demo.session = Some(if index == 1 { 2 } else { 1 });
            let cart=serde_json::from_value(json!({"lines":[{"id":id,"qty":qty,"price":price,"discount":{"percent":true,"value":""}}],"discount":{"percent":true,"value":""},"held":null})).map_err(|_|Error("Invalid demo cart."))?;
            let pay=serde_json::from_value(json!({"method":method,"value":value,"request":format!("sample-transaction-{index}"),"expected":total})).map_err(|_|Error("Invalid demo payment."))?;
            demo.checkout(cart, pay)?;
        }
        demo.logout();
        self.logout();
        let live = std::mem::replace(self, demo);
        self.demo = Some((Box::new(live), dir));
        Ok(())
    }
    pub fn clear_demo(&mut self) -> Result<()> {
        self.admin()?;
        let (live, dir) = self.demo.take().ok_or(Error("No demo store is active."))?;
        *self = *live;
        drop(dir);
        Ok(())
    }
}
