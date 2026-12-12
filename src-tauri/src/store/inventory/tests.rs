use super::*;
#[test]
fn stock_delta_handles_boundaries() {
    assert_eq!(stock_delta(3, "Stock out", 3).unwrap(), -3);
    assert_eq!(stock_delta(3, "Set count", 9).unwrap(), 6);
    assert_eq!(stock_delta(1, "Set count", 0).unwrap(), -1);
    assert!(stock_delta(0, "Stock out", 1).is_err());
    assert!(stock_delta(5, "Set count", 5).is_err());
    assert!(stock_delta(999999999, "Stock in", 1).is_err());
    assert!(stock_delta(5, "Stock in", i64::MAX).is_err());
}
#[test]
fn bundled_csv_round_trips_without_changing_codes() {
    let mut s = store();
    let data = include_str!("../demo.csv");
    assert_eq!(s.import_csv(data).unwrap(), 24);
    let first = s.export_csv().unwrap();
    s.import_csv(std::str::from_utf8(&first).unwrap()).unwrap();
    assert_eq!(s.export_csv().unwrap(), first);
    assert_eq!(
        s.catalog()
            .unwrap()
            .products
            .iter()
            .filter(|p| p.fields.stock <= p.fields.reorder)
            .count(),
        6
    );
    assert_eq!(s.history(1).unwrap().len(), 1);
    assert!(std::str::from_utf8(&first)
        .unwrap()
        .contains("0298641200013"));
}
#[test]
fn upgrade_preserves_existing_store() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite3");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(include_str!("../../../migrations/001_accounts.sql"))
        .unwrap();
    db.execute_batch("CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
 INSERT INTO schema_migrations(version) VALUES(1);").unwrap();
    let mut first = Store {
        demo: None,
        db,
        session: None,
        photos: dir.path().join("photos"),
    };
    first.create("Owner", "0012").unwrap();
    first.theme("dark").unwrap();
    drop(first);
    let mut next = Store::open(&path).unwrap();
    assert_eq!(next.login(1, "0012").unwrap().name, "Owner");
    assert_eq!(next.landing().unwrap().theme, "dark");
    add(&mut next).unwrap();
    drop(next);
    let mut reopened = Store::open(&path).unwrap();
    reopened.login(1, "0012").unwrap();
    assert_eq!(reopened.catalog().unwrap().products[0].fields.stock, 6);
}
fn store() -> Store {
    let mut s = Store::open(Path::new(":memory:")).unwrap();
    s.create("Admin", "1234").unwrap();
    s
}
fn item() -> Fields {
    Fields {
        name: "Milk, fresh".into(),
        sku: "0001".into(),
        barcode: "00123".into(),
        category: "Dairy".into(),
        cost: "2.5".into(),
        price: "3.05".into(),
        stock: 6,
        reorder: 3,
    }
}
fn add(s: &mut Store) -> Result<()> {
    s.change(Change::Save {
        id: None,
        fields: item(),
        photo: None,
    })
}
#[test]
fn amounts() {
    assert_eq!(cents("0.01").unwrap(), 1);
    assert_eq!(cents("12.3").unwrap(), 1230);
    for x in ["", "-1", "2.000", "1e3", "1,000", "9999999999"] {
        assert!(cents(x).is_err())
    }
}
#[test]
fn stock_and_archive() {
    let mut s = store();
    add(&mut s).unwrap();
    assert!(add(&mut s).is_err());
    let adjust = |mode: &str, qty, expected, reason: &str| Change::Adjust {
        id: 1,
        mode: mode.into(),
        qty,
        expected,
        reason: reason.into(),
    };
    assert!(s.change(adjust("Stock out", 7, 6, "Bad")).is_err());
    assert!(s.change(adjust("Stock in", 2, 6, " ")).is_err());
    s.change(adjust("Stock out", 3, 6, "Sold")).unwrap();
    assert!(s.change(adjust("Stock in", 1, 6, "Stale")).is_err());
    s.change(adjust("Stock in", 2, 3, "Delivery")).unwrap();
    s.change(adjust("Set count", 0, 5, "Damaged")).unwrap();
    assert_eq!(s.history(1).unwrap().len(), 4);
    assert_eq!(s.catalog().unwrap().products[0].fields.stock, 0);
    assert!(s.change(Change::RemoveCategory { id: 1 }).is_err());
    s.change(Change::Category {
        id: Some(1),
        name: "Fresh".into(),
    })
    .unwrap();
    assert_eq!(s.catalog().unwrap().products[0].fields.category, "Fresh");
    s.change(Change::Archive { id: 1 }).unwrap();
    s.change(Change::RemoveCategory { id: 1 }).unwrap();
    assert!(s.catalog().unwrap().products.is_empty());
    assert_eq!(s.history(1).unwrap().len(), 4);
    assert!(s.db.execute("DELETE FROM products", []).is_err());
}
#[test]
fn csv_atomic() {
    let mut s = store();
    add(&mut s).unwrap();
    let text = String::from_utf8(s.export_csv().unwrap()).unwrap();
    let mut other = store();
    other.import_csv(&text).unwrap();
    assert_eq!(other.export_csv().unwrap(), text.as_bytes());
    let update = text.replace(",6,3", ",2,3");
    let bad = format!("{update}Eggs,2,00123,,1,1,0,0\n");
    assert!(s.import_csv(&bad).unwrap_err().contains("Row 3"));
    assert_eq!(s.export_csv().unwrap(), text.as_bytes());
    s.import_csv(&update).unwrap();
    s.import_csv(&update).unwrap();
    assert_eq!(s.history(1).unwrap().len(), 2);
    assert_eq!(s.history(1).unwrap()[0].delta, -4);
}
#[test]
fn permissions() {
    let mut s = store();
    add(&mut s).unwrap();
    s.db.execute(
        "INSERT INTO users(display_name,role,pin_hash) VALUES('Clerk','cashier','unused')",
        [],
    )
    .unwrap();
    s.session = Some(2);
    assert!(s.catalog().is_ok());
    assert!(s.history(1).is_ok());
    assert!(s.change(Change::Archive { id: 1 }).is_err());
    assert!(s.export_csv().is_err());
    assert!(s.import_csv("").is_err());
    s.logout();
    assert!(s.catalog().is_err());
    assert!(s.history(1).is_err());
}
#[test]
fn photos() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = store();
    s.photos = dir.path().join("photos");
    let save = |id, data| Change::Save {
        id,
        fields: item(),
        photo: Some(data),
    };
    assert!(s.change(save(None, STANDARD.encode("fake"))).is_err());
    assert!(s.catalog().unwrap().products.is_empty());
    for format in [
        image::ImageFormat::Jpeg,
        image::ImageFormat::Png,
        image::ImageFormat::WebP,
    ] {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(1024, 512)
            .write_to(&mut bytes, format)
            .unwrap();
        s.change(save(
            if format == image::ImageFormat::Jpeg {
                None
            } else {
                Some(1)
            },
            STANDARD.encode(bytes.into_inner()),
        ))
        .unwrap();
        assert!(s.photo(1).unwrap().starts_with("data:image/png"));
        assert_eq!(fs::read_dir(&s.photos).unwrap().count(), 1);
        let name = active(&s.db, 1).unwrap().1.unwrap();
        assert_eq!(
            image::image_dimensions(s.photos.join(name)).unwrap(),
            (512, 256)
        );
    }
    s.change(save(Some(1), String::new())).unwrap();
    assert_eq!(fs::read_dir(&s.photos).unwrap().count(), 0);
}

#[test]
fn catalog_paging_search_and_last_page() {
    let mut s = store();
    let mut csv = String::from("name,sku,barcode,category,cost,price,stock,reorder\n");
    for n in 0..101 {
        csv.push_str(&format!(
            "Café {n:03},A{n:03},000{n:03},Beans,1,2,{},1\n",
            n % 4
        ));
    }
    s.import_csv(&csv).unwrap();
    for size in [10, 25, 50, 100] {
        let first = s.product_list(" CAFÉ ", false, Some((0, size))).unwrap();
        assert_eq!(
            (first.total, first.low, first.products.len()),
            (101, 51, size as usize)
        );
        let last = s.product_list("", false, Some((999, size))).unwrap();
        assert_eq!(last.products.len(), 1);
        assert_eq!(last.products[0].fields.sku, "A100");
    }
    assert_eq!(
        s.product_list("000099", false, Some((0, 10)))
            .unwrap()
            .total,
        1
    );
    assert_eq!(
        s.product_list("a099", true, Some((0, 10))).unwrap().total,
        0
    );
    assert_eq!(s.product_list("%", false, Some((0, 10))).unwrap().total, 0);
    assert!(s.product_list("", false, Some((0, 0))).is_err());
    assert_eq!(s.catalog().unwrap().products.len(), 101);
    assert_eq!(
        String::from_utf8(s.export_csv().unwrap())
            .unwrap()
            .lines()
            .count(),
        102
    );
    s.change(Change::Archive { id: 101 }).unwrap();
    let last = s.product_list("", false, Some((4, 25))).unwrap();
    assert_eq!((last.total, last.products.len()), (100, 25));
}
