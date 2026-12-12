use super::*;
#[test]
fn totals_match_allocated_lines_and_stock() {
    let mut s = setup(Path::new(":memory:"));
    s.import_csv("name,sku,barcode,category,cost,price,stock,reorder\nCoffee,2,,Drinks,1,2.50,2,1")
        .unwrap();
    s.db.execute("UPDATE store_settings SET tax_bps=1200", [])
        .unwrap();
    let mut c = cart();
    let mut second = c.lines[0].clone();
    second.id = 2;
    c.lines.push(second);
    c.discount = Discount {
        percent: false,
        value: "0.01".into(),
    };
    let mut p = pay(1);
    p.value = "12".into();
    p.expected = "11.19".into();
    let r = s.checkout(c, p).unwrap();
    assert_eq!(r["lines"][0]["discount"], "0.01");
    assert_eq!(r["lines"][1]["discount"], "0.00");
    assert_eq!(r["tax"], "1.20");
    assert_eq!(r["header"]["change"], "0.81");
    let sums =
        s.db.query_row(
            "SELECT sum(total),sum(tax),sum(cart_discount) FROM sale_items",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(sums, (1119, 120, 1));
    assert_eq!(
        s.db.query_row("SELECT sum(stock) FROM balances", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}
fn setup(path: &Path) -> Store {
    let mut s = Store::open(path).unwrap();
    s.create("Owner", "1234").unwrap();
    s.import_csv("name,sku,barcode,category,cost,price,stock,reorder\nTea,1,,Drinks,1,2.50,3,1")
        .unwrap();
    s
}
fn cart() -> Cart {
    Cart {
        lines: vec![Line {
            id: 1,
            qty: 2,
            price: "2.50".into(),
            discount: Discount::default(),
        }],
        discount: Discount::default(),
        held: None,
    }
}
fn pay(n: i64) -> Payment {
    Payment {
        method: "Cash".into(),
        value: "10".into(),
        request: format!("receipt-number-{n}"),
        expected: "5.00".into(),
    }
}
#[test]
fn allocation_rounding_and_change() {
    assert_eq!(allocate(2, &[1, 1, 1]), vec![1, 1, 0]);
    assert_eq!(allocate(3, &[1, 4]), vec![1, 2]);
    assert_eq!(rate(5, 1000), 1);
    assert_eq!(cash_change(999, 1000).unwrap(), 1);
    assert!(cash_change(100, 99).is_err());
    let mut c = cart();
    c.lines[0].discount = Discount {
        percent: true,
        value: "10".into(),
    };
    c.discount = Discount {
        percent: false,
        value: "0.50".into(),
    };
    let stock = Stock {
        name: "".into(),
        category: "".into(),
        price: 250,
        cost: 0,
        available: 3,
    };
    let t = calculate(&c, &[stock], 1200).unwrap();
    assert_eq!((t.items, t.cart, t.tax, t.total), (50, 50, 48, 448));
    assert_eq!(t.lines[0].total, 448);
    assert!(discount(1, &c.discount).is_err());
}
#[test]
fn atomic_and_idempotent() {
    let mut s = setup(Path::new(":memory:"));
    s.hold(cart()).unwrap();
    let held = s.held().unwrap().unwrap();
    s.db.execute_batch("CREATE TRIGGER reject BEFORE INSERT ON payments BEGIN SELECT RAISE(ABORT,'test failure'); END;").unwrap();
    assert!(s.checkout(held.clone(), pay(1)).is_err());
    assert!(s.held().unwrap().is_some());
    assert_eq!(
        s.db.query_row("SELECT count(*) FROM sales", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(s.history(1).unwrap().len(), 1);
    s.db.execute_batch("DROP TRIGGER reject").unwrap();
    let receipt = s.checkout(held.clone(), pay(1)).unwrap();
    assert_eq!(receipt["header"]["change"], "5.00");
    assert!(s.held().unwrap().is_none());
    s.db.execute("UPDATE products SET name='Other',price=222,cost=777", [])
        .unwrap();
    assert_eq!(s.checkout(held, pay(1)).unwrap(), receipt);
    assert_eq!(
        s.db.query_row("SELECT name,cost,price FROM sale_items", [], |r| Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?
        )))
        .unwrap(),
        ("Tea".into(), 100, 250)
    );
    assert_eq!(s.history(1).unwrap().len(), 2);
}
#[test]
fn competing_checkouts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let mut s = setup(&path);
    let mut other = Store::open(&path).unwrap();
    other.login(1, "1234").unwrap();
    let a = std::thread::spawn(move || s.checkout(cart(), pay(1)).is_ok());
    let b = other.checkout(cart(), pay(2)).is_ok();
    assert_ne!(a.join().unwrap(), b);
    assert_eq!(
        other
            .db
            .query_row("SELECT stock FROM balances", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}
#[test]
fn hold_restart_and_wallet() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let mut s = setup(&path);
    s.hold(cart()).unwrap();
    assert!(s.hold(cart()).is_err());
    drop(s);
    let mut s = Store::open(&path).unwrap();
    s.login(1, "1234").unwrap();
    let h = s.held().unwrap().unwrap();
    s.db.execute(
        "INSERT INTO users(display_name,role,pin_hash) VALUES('Clerk','cashier','unused')",
        [],
    )
    .unwrap();
    s.session = Some(2);
    assert!(s.held().unwrap().is_none());
    assert!(s.discard(h.held.unwrap()).is_err());
    assert!(s.checkout(h, pay(1)).is_err());
    let mut p = pay(1);
    p.method = "E-wallet".into();
    p.value = " ".into();
    assert!(s.checkout(cart(), p).is_err());
    let mut p = pay(1);
    p.method = "E-wallet".into();
    p.value = "000123".into();
    assert_eq!(
        s.checkout(cart(), p).unwrap()["header"]["reference"],
        "000123"
    );
    s.session = Some(1);
    assert!(s.held().unwrap().is_some());
    assert!(s.checkout(cart(), pay(2)).is_err());
}
#[test]
fn rejects_stale_or_invalid() {
    let mut s = setup(Path::new(":memory:"));
    let mut c = cart();
    c.lines.push(c.lines[0].clone());
    assert!(s.checkout(c, pay(1)).is_err());
    let mut c = cart();
    c.lines[0].price = "1".into();
    assert!(s.checkout(c, pay(1)).is_err());
    let mut p = pay(1);
    p.value = "4.99".into();
    assert!(s.checkout(cart(), p).is_err());
    s.db.execute("UPDATE store_settings SET tax_bps=1200", [])
        .unwrap();
    assert!(s.checkout(cart(), pay(1)).is_err());
    assert_eq!(s.preview(cart()).unwrap()["total"], "5.60");
    assert_eq!(s.history(1).unwrap().len(), 1);
}

use crate::store::history::Filters;
#[test]
fn cashier_history_is_scoped_on_both_endpoints() {
    let mut s = setup(Path::new(":memory:"));
    s.checkout(cart(), pay(1)).unwrap();
    s.db.execute(
        "INSERT INTO users(display_name,role,pin_hash) VALUES ('Clerk','cashier','unused')",
        [],
    )
    .unwrap();
    s.session = Some(2);
    assert!(s.sale_detail(1).is_err());
    let mut c = cart();
    c.lines[0].qty = 1;
    let mut p = pay(2);
    p.expected = "2.50".into();
    s.checkout(c, p).unwrap();
    let list = s
        .sales_list(Filters {
            cashier: Some(1),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(list["sales"].as_array().unwrap().len(), 1);
    assert_eq!(list["sales"][0]["id"], 2);
    assert_eq!(list["total"], 1);
    assert_eq!(list["cashiers"], json!([]));
    assert!(s.sale_detail(2).is_ok());
    assert!(s.reverse_sale(2, "Void", "Error").is_err());
    s.session = Some(1);
    let list = s
        .sales_list(Filters {
            cashier: Some(2),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(list["sales"].as_array().unwrap().len(), 1);
    assert_eq!(list["cashiers"].as_array().unwrap().len(), 2);
    s.logout();
    assert!(s.sales_list(Filters::default()).is_err());
    assert!(s.sale_detail(1).is_err());
}
#[test]
fn void_preserves_receipt_and_restores_archived_stock_once() {
    let mut s = setup(Path::new(":memory:"));
    let original = s.checkout(cart(), pay(1)).unwrap();
    s.db.execute(
        "UPDATE products SET name='Changed',price=500,archived_at=CURRENT_TIMESTAMP",
        [],
    )
    .unwrap();
    assert!(s.reverse_sale(1, "Void", "  ").is_err());
    assert!(s.reverse_sale(1, "Partial", "Duplicate").is_err());
    s.reverse_sale(1, "Void", " Duplicate ").unwrap();
    assert!(s.reverse_sale(1, "Refund", "Again").is_err());
    assert!(s.reverse_sale(1, "Void", "Again").is_err());
    let detail = s.sale_detail(1).unwrap();
    assert_eq!(detail["receipt"], original);
    assert_eq!(detail["reversal"]["reason"], "Duplicate");
    assert_eq!(detail["reversal"]["kind"], "Void");
    assert_eq!(
        s.db.query_row("SELECT stock FROM balances", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        3
    );
    assert_eq!(s.history(1).unwrap().len(), 3);
}
#[test]
fn refund_filters_and_business_dates() {
    let mut s = setup(Path::new(":memory:"));
    let mut p = pay(1);
    p.method = "E-wallet".into();
    p.value = "abc".into();
    s.checkout(cart(), p).unwrap();
    s.db.execute("UPDATE sales SET business_date='2020-01-02'", [])
        .unwrap();
    s.reverse_sale(1, "Refund", "Return").unwrap();
    let list = s
        .sales_list(Filters {
            from: "2020-01-02".into(),
            to: "2020-01-02".into(),
            method: "E-wallet".into(),
            status: "Refund".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(list["sales"][0]["kind"], "Refund");
    for f in [
        Filters {
            method: "Cash".into(),
            ..Default::default()
        },
        Filters {
            status: "Void".into(),
            ..Default::default()
        },
        Filters {
            from: "2020-01-03".into(),
            ..Default::default()
        },
    ] {
        assert_eq!(s.sales_list(f).unwrap()["sales"], json!([]));
    }
    assert!(s
        .sales_list(Filters {
            to: "2026-02-30".into(),
            ..Default::default()
        })
        .is_err());
    assert_eq!(s.db.query_row("SELECT amount FROM reversals WHERE business_date=date('now','localtime') AND method='E-wallet'",[],|r|r.get::<_,i64>(0)).unwrap(),500);
}
#[test]
fn failed_restoration_rolls_back_all_products() {
    let mut s = setup(Path::new(":memory:"));
    s.import_csv("name,sku,barcode,category,cost,price,stock,reorder\nCoffee,2,,Drinks,1,2.50,2,1")
        .unwrap();
    let mut c = cart();
    let mut l = c.lines[0].clone();
    l.id = 2;
    c.lines.push(l);
    let mut p = pay(1);
    p.expected = "10.00".into();
    s.checkout(c, p).unwrap();
    s.db.execute_batch("CREATE TRIGGER fail_second BEFORE INSERT ON stock_movements WHEN NEW.product_id=2 BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert!(s.reverse_sale(1, "Refund", "Return").is_err());
    assert!(s.sale_detail(1).unwrap()["reversal"].is_null());
    assert_eq!(s.history(1).unwrap().len(), 2);
    s.db.execute_batch("DROP TRIGGER fail_second").unwrap();
    s.reverse_sale(1, "Refund", "Return").unwrap();
    assert_eq!(
        s.db.query_row("SELECT sum(stock) FROM balances", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        5
    );
}

use crate::store::reports::{Count, Period};
fn period(from: &str, to: &str) -> Period {
    Period {
        currency: None,
        days: 0,
        from: from.into(),
        to: to.into(),
    }
}
fn today_report() -> Period {
    Period {
        days: 1,
        ..period("", "")
    }
}
#[test]
fn report_preserves_snapshot_across_reversal_dates() {
    let mut s = setup(Path::new(":memory:"));
    s.db.execute("UPDATE store_settings SET tax_bps=1200", [])
        .unwrap();
    let mut c = cart();
    c.lines[0].discount = Discount {
        percent: true,
        value: "10".into(),
    };
    c.discount = Discount {
        percent: false,
        value: "0.50".into(),
    };
    let mut p = pay(1);
    p.expected = "4.48".into();
    s.checkout(c, p).unwrap();
    s.db.execute("UPDATE sales SET business_date='2024-02-29'", [])
        .unwrap();
    s.db.execute("UPDATE products SET price=999,cost=800,name='New'", [])
        .unwrap();
    s.reverse_sale(1, "Refund", "Returned").unwrap();
    s.db.execute("UPDATE reversals SET business_date='2024-03-01'", [])
        .unwrap_err();
    let r = s.report(period("2024-02-29", "2024-02-29")).unwrap();
    assert_eq!(r.profit, "2.00");
    assert_eq!(r.sales, "4.48");
    assert_eq!(r.tax, "0.48");
    assert_eq!(r.discounts, "1.00");
    assert_eq!(r.best, vec![("Tea".into(), 2)]);
    assert_eq!(r.categories, vec![("Drinks".into(), "4.48".into())]);
    assert_eq!(r.chart.len(), 7);
    assert_eq!(r.chart[6].1, "4.48");
    let t = s.report(today_report()).unwrap();
    assert_eq!(t.sales, "-4.48");
    assert_eq!(t.profit, "-2.00");
    assert_eq!(t.drawer, "-4.48");
    assert_eq!(t.transactions, 0);
    assert_eq!(t.reversals, 1);
    let all = s.report(period("2024-02-29", &t.today)).unwrap();
    assert_eq!(all.sales, "0.00");
    assert_eq!(all.profit, "0.00");
    assert!(all.best.is_empty());
    assert!(s.report(period("2024-02-30", "2024-03-02")).is_err());
    assert!(s.report(period("2024-03-01", "2024-02-29")).is_err());
}
#[test]
fn cash_counts_and_exports() {
    let mut s = setup(Path::new(":memory:"));
    let r = s.report(today_report()).unwrap();
    let count = |expected: &str, actual: &str, prior| Count {
        currency: None,
        day: r.today.clone(),
        opening: "100".into(),
        actual: actual.into(),
        expected: expected.into(),
        prior,
    };
    s.checkout(cart(), pay(1)).unwrap();
    assert!(s.record_count(count("100.00", "105", None)).is_err());
    let mut p = pay(2);
    p.method = "E-wallet".into();
    p.value = "R1".into();
    p.expected = "2.50".into();
    let mut c = cart();
    c.lines[0].qty = 1;
    s.checkout(c, p).unwrap();
    s.record_count(count("105.00", "104.50", None)).unwrap();
    let r = s.report(today_report()).unwrap();
    assert_eq!(r.sales, "7.50");
    assert_eq!(r.cash, "5.00");
    assert_eq!(r.wallet, "2.50");
    assert_eq!(r.low, 1);
    assert_eq!(r.counts[0].difference, "-0.50");
    assert!(s.record_count(count("105.00", "105", None)).is_err());
    s.record_count(count("105.00", "105.25", Some(r.counts[0].id)))
        .unwrap();
    let r = s.report(today_report()).unwrap();
    assert_eq!(r.counts.len(), 2);
    assert_eq!(r.counts[0].difference, "0.25");
    let csv = String::from_utf8(r.csv().unwrap()).unwrap();
    assert!(csv.contains("Net sales,7.50,PHP"));
    assert!(csv.contains("Difference,-0.50,PHP"));
    assert!(csv.contains("Drinks,7.50,PHP"));
    s.reverse_sale(1, "Void", "Mistake").unwrap();
    let r = s.report(today_report()).unwrap();
    assert_eq!(r.sales, "2.50");
    assert_eq!(r.drawer, "0.00");
    assert_eq!(r.counts[0].expected, "105.00");
}
#[test]
fn report_access_and_periods() {
    let mut s = setup(Path::new(":memory:"));
    for days in [1, 7, 30] {
        let r = s
            .report(Period {
                days,
                ..today_report()
            })
            .unwrap();
        assert_eq!(r.sales, "0.00");
        assert_eq!(r.chart.len(), 7);
        assert_eq!(
            s.db.query_row(
                "SELECT CAST(julianday(?)-julianday(?) AS INTEGER)+1",
                params![r.to, r.from],
                |row| row.get::<_, u8>(0)
            )
            .unwrap(),
            days
        );
    }
    s.db.execute(
        "INSERT INTO users(display_name,role,pin_hash) VALUES('Clerk','cashier','unused')",
        [],
    )
    .unwrap();
    s.session = Some(2);
    assert!(s.report(today_report()).is_err());
    assert!(s
        .record_count(Count {
            currency: None,
            day: "2024-03-01".into(),
            opening: "0".into(),
            actual: "0".into(),
            expected: "0.00".into(),
            prior: None
        })
        .is_err());
}

use crate::store::settings::{Details, UserEdit};
fn edit(id: Option<i64>, active: bool, pin: &str) -> UserEdit {
    UserEdit {
        id,
        active,
        name: "Clerk".into(),
        role: "cashier".into(),
        pin: pin.into(),
    }
}
#[test]
fn manage_users_and_session_roles() {
    let mut s = setup(Path::new(":memory:"));
    assert!(s.save_user(edit(Some(1), false, "")).is_err());
    assert!(s.save_user(edit(Some(1), true, "")).is_err());
    assert!(s.save_user(edit(None, true, "abc")).is_err());
    s.save_user(edit(None, true, "0001")).unwrap();
    assert!(s.save_user(edit(None, true, "1234")).is_err());
    s.login(2, "0001").unwrap();
    assert!(s.settings().is_err());
    assert!(s.backup_access().is_err());
    assert!(s.start_demo().is_err());
    assert!(s.save_user(edit(Some(2), true, "2222")).is_err());
    s.login(1, "1234").unwrap();
    s.save_user(edit(Some(2), false, "")).unwrap();
    assert!(s.login(2, "0001").is_err());
    s.login(1, "1234").unwrap();
    s.save_user(edit(Some(2), true, "4321")).unwrap();
    assert!(s.login(2, "0001").is_err());
    s.login(2, "4321").unwrap();
}
#[test]
fn settings_receipt_and_currencies() {
    let mut s = setup(Path::new(":memory:"));
    s.checkout(cart(), pay(1)).unwrap();
    s.reverse_sale(1, "Void", "Mistake").unwrap();
    let details = |tax: &str| Details {
        name: "New store".into(),
        address: "Main St".into(),
        footer: "Thanks".into(),
        tax: tax.into(),
        currency: "EUR".into(),
        paper: 80,
    };
    assert!(s.save_details(details("100.01")).is_err());
    s.save_details(details("12")).unwrap();
    let mut p = pay(2);
    p.expected = "5.60".into();
    let r = s.checkout(cart(), p).unwrap();
    assert_eq!(r["header"]["store"], "New store");
    assert_eq!(r["header"]["paper"], 80);
    assert_eq!(r["tax"], "0.60");
    assert_eq!(
        s.sale_detail(1).unwrap()["receipt"]["header"]["currency"],
        "PHP"
    );
    let report = s.report(today_report()).unwrap();
    assert_eq!(report.currency, "EUR");
    assert_eq!(report.sales, "5.60");
    assert_eq!(report.drawer, "5.60");
    let old = s
        .report(Period {
            currency: Some("PHP".into()),
            ..today_report()
        })
        .unwrap();
    assert_eq!(old.sales, "0.00");
    assert_eq!(old.transactions, 1);
}
#[test]
fn demo_isolation() {
    let mut s = setup(Path::new(":memory:"));
    let original = s.export_csv().unwrap();
    s.start_demo().unwrap();
    assert!(s.landing().unwrap().demo);
    s.login(2, "5678").unwrap();
    assert!(s.clear_demo().is_err());
    s.login(1, "1234").unwrap();
    assert!(s.backup_access().is_err());
    assert_eq!(s.export_csv().unwrap().split(|b| *b == b'\n').count(), 26);
    assert_eq!(s.report(today_report()).unwrap().transactions, 3);
    let path = s.photos.parent().unwrap().to_owned();
    s.clear_demo().unwrap();
    assert!(!path.exists());
    assert!(!s.landing().unwrap().demo);
    assert!(s.current().is_err());
    s.login(1, "1234").unwrap();
    assert_eq!(s.export_csv().unwrap(), original);
    assert_eq!(s.report(today_report()).unwrap().transactions, 0);
}
#[test]
fn backup_photos_sales_and_pre_restore_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite3");
    let backup = dir.path().join("test.posbak");
    let mut s = setup(&path);
    s.checkout(cart(), pay(1)).unwrap();
    std::fs::create_dir_all(&s.photos).unwrap();
    let name = "0123456789abcdef0123456789abcdef.png";
    image::DynamicImage::new_rgb8(12, 9)
        .save(s.photos.join(name))
        .unwrap();
    s.db.execute("UPDATE products SET photo_path=?", [name])
        .unwrap();
    let photo = s.photo(1).unwrap();
    s.backup(&backup).unwrap();
    assert!(s.settings().unwrap()["details"]["backup"].is_string());
    s.reverse_sale(1, "Void", "Mistake").unwrap();
    s.db.execute("UPDATE products SET photo_path=NULL", [])
        .unwrap();
    std::fs::remove_file(s.photos.join(name)).unwrap();
    let mut bytes = std::fs::read(&backup).unwrap();
    let bad = dir.path().join("corrupt.posbak");
    bytes[120] ^= 1;
    std::fs::write(&bad, bytes).unwrap();
    assert!(s.restore(&bad).is_err());
    assert_eq!(s.sale_detail(1).unwrap()["reversal"]["kind"], "Void");
    let recovery = s.restore(&backup).unwrap();
    assert!(s.current().is_err());
    drop(s);
    let mut s = Store::open(&path).unwrap();
    s.login(1, "1234").unwrap();
    assert_eq!(photo, s.photo(1).unwrap());
    assert!(s.settings().unwrap()["details"]["backup"].is_string());
    assert!(s.sale_detail(1).unwrap()["reversal"].is_null());
    s.restore(&recovery).unwrap();
    s.login(1, "1234").unwrap();
    assert_eq!(s.sale_detail(1).unwrap()["reversal"]["kind"], "Void");
}

#[test]
fn paged_sales_and_movements_keep_filtered_totals() {
    let mut s = setup(Path::new(":memory:"));
    s.import_csv("name,sku,barcode,category,cost,price,stock,reorder\nTea,1,,Drinks,1,2.50,60,1")
        .unwrap();
    for n in 1..=21 {
        s.checkout(cart(), pay(n)).unwrap();
    }
    let list = s
        .sales_list(Filters {
            size: Some(10),
            page: 1,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(list["total"], 21);
    assert_eq!(list["sales"][0]["id"], 11);
    assert_eq!(list["sales"].as_array().unwrap().len(), 10);
    let empty = s
        .sales_list(Filters {
            size: Some(25),
            method: "E-wallet".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(empty["total"], 0);
    let (rows, total) = s.movement_page(1, 2, 10).unwrap();
    assert_eq!(total, 23);
    assert_eq!(rows.len(), 3);
    assert!(s.movement_page(1, 0, 1000).is_err());
}
