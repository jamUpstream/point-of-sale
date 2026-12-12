#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod store;
use std::sync::Mutex;
use store::{Account, Landing, Store};
use tauri::{Manager, State};

type Database = Mutex<store::Result<Store>>;
fn access<T>(db: &Database, f: impl FnOnce(&mut Store) -> store::Result<T>) -> Result<T, String> {
    let mut guard = db.lock().map_err(|_| "Restart Simple POS.")?;
    let s = guard.as_mut().map_err(|e| e.0)?;
    f(s).map_err(|e| e.0.to_owned())
}
#[tauri::command]
fn landing(db: State<Database>) -> Result<Landing, String> {
    access(&db, |s| {
        // A webview reload returns to the PIN screen while the native process stays alive.
        s.logout();
        s.landing()
    })
}
#[tauri::command]
async fn create_admin(
    db: State<'_, Database>,
    name: String,
    pin: String,
) -> Result<Account, String> {
    access(&db, |s| s.create(&name, &pin))
}
#[tauri::command]
async fn login(db: State<'_, Database>, id: i64, pin: String) -> Result<Account, String> {
    access(&db, |s| s.login(id, &pin))
}
#[tauri::command]
fn logout(db: State<Database>) -> Result<(), String> {
    access(&db, |s| {
        s.logout();
        Ok(())
    })
}
#[tauri::command]
fn navigate(db: State<Database>, page: String) -> Result<(), String> {
    access(&db, |s| s.authorize(&page))
}
#[tauri::command]
fn set_theme(db: State<Database>, theme: String) -> Result<(), String> {
    access(&db, |s| s.theme(&theme))
}
use store::inventory::{Catalog, Change, Movement};
#[tauri::command]
async fn catalog(db: State<'_, Database>) -> Result<Catalog, String> {
    access(&db, |s| s.catalog())
}
#[tauri::command]
async fn product_list(
    db: State<'_, Database>,
    query: String,
    only: bool,
    page: u32,
    size: u32,
) -> Result<Catalog, String> {
    access(&db, |s| s.product_list(&query, only, Some((page, size))))
}
#[tauri::command]
async fn history(
    db: State<'_, Database>,
    id: i64,
    page: u32,
    size: u32,
) -> Result<(Vec<Movement>, i64), String> {
    access(&db, |s| s.movement_page(id, page, size))
}
#[tauri::command]
async fn product_photo(db: State<'_, Database>, id: i64) -> Result<String, String> {
    access(&db, |s| s.photo(id))
}
#[tauri::command]
async fn change_inventory(db: State<'_, Database>, change: Change) -> Result<(), String> {
    access(&db, |s| s.change(change))
}
#[tauri::command]
async fn import_csv(db: State<'_, Database>, text: String) -> Result<usize, String> {
    access(&db, |s| Ok(s.import_csv(&text)))?
}
#[tauri::command]
async fn export_csv(db: State<'_, Database>) -> Result<bool, String> {
    let bytes = access(&db, |s| s.export_csv())?;
    save_csv(bytes, "products.csv").await
}
async fn save_csv(bytes: Vec<u8>, name: &str) -> Result<bool, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name(name)
        .save_file()
        .await
    else {
        return Ok(false);
    };
    if !file
        .path()
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("csv"))
    {
        return Err("Choose a .csv file.".into());
    }
    file.write(&bytes)
        .await
        .map_err(|_| "Could not write CSV. Check file permissions.")?;
    Ok(true)
}
use serde_json::Value;
use store::sales::{Cart, Payment};
#[tauri::command]
async fn preview(db: State<'_, Database>, cart: Cart) -> Result<Value, String> {
    access(&db, |s| s.preview(cart))
}
#[tauri::command]
async fn held(db: State<'_, Database>) -> Result<Option<Cart>, String> {
    access(&db, |s| s.held())
}
#[tauri::command]
async fn hold(db: State<'_, Database>, cart: Cart) -> Result<(), String> {
    access(&db, |s| s.hold(cart))
}
#[tauri::command]
async fn discard(db: State<'_, Database>, id: i64) -> Result<(), String> {
    access(&db, |s| s.discard(id))
}
#[tauri::command]
async fn checkout(db: State<'_, Database>, cart: Cart, pay: Payment) -> Result<Value, String> {
    access(&db, |s| s.checkout(cart, pay))
}
#[tauri::command]
async fn save_pdf(db: State<'_, Database>, number: String, data: String) -> Result<bool, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    access(&db, |s| s.authorize("Sell"))?;
    if !number.bytes().all(|b| b.is_ascii_digit()) || number.len() > 20 {
        return Err("Invalid receipt number.".into());
    }
    let bytes = STANDARD.decode(data).map_err(|_| "Invalid PDF.")?;
    if !bytes.starts_with(b"%PDF-") {
        return Err("Invalid PDF.".into());
    }
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("PDF", &["pdf"])
        .set_file_name(format!("Receipt-{number}.pdf"))
        .save_file()
        .await
    else {
        return Ok(false);
    };
    if !file
        .path()
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
    {
        return Err("Choose a .pdf file.".into());
    }
    file.write(&bytes)
        .await
        .map_err(|_| "Could not save PDF. Check folder permissions.")?;
    Ok(true)
}
#[tauri::command]
async fn sales_list(
    db: State<'_, Database>,
    filters: store::history::Filters,
) -> Result<Value, String> {
    access(&db, |s| s.sales_list(filters))
}
#[tauri::command]
async fn sale_detail(db: State<'_, Database>, id: i64) -> Result<Value, String> {
    access(&db, |s| s.sale_detail(id))
}
#[tauri::command]
async fn reverse_sale(
    db: State<'_, Database>,
    id: i64,
    kind: String,
    reason: String,
) -> Result<(), String> {
    access(&db, |s| s.reverse_sale(id, &kind, &reason))
}
use store::reports::{Count, Period, Report};
#[tauri::command]
async fn report_data(db: State<'_, Database>, period: Period) -> Result<Report, String> {
    access(&db, |s| s.report(period))
}
#[tauri::command]
async fn record_count(db: State<'_, Database>, count: Count) -> Result<(), String> {
    access(&db, |s| s.record_count(count))
}
#[tauri::command]
async fn export_report(db: State<'_, Database>, period: Period) -> Result<bool, String> {
    let report = access(&db, |s| s.report(period))?;
    let bytes = report.csv().map_err(|e| e.0)?;
    save_csv(bytes, &format!("Sales-{}-{}.csv", report.from, report.to)).await
}
#[tauri::command]
async fn settings(db: State<'_, Database>) -> Result<Value, String> {
    access(&db, |s| s.settings())
}
#[tauri::command]
async fn save_details(
    db: State<'_, Database>,
    details: store::settings::Details,
) -> Result<(), String> {
    access(&db, |s| s.save_details(details))
}
#[tauri::command]
async fn save_user(
    db: State<'_, Database>,
    user: store::settings::UserEdit,
) -> Result<Account, String> {
    access(&db, |s| s.save_user(user))
}
#[tauri::command]
async fn demo_mode(db: State<'_, Database>, enable: bool) -> Result<(), String> {
    access(&db, |s| {
        if enable {
            s.start_demo()
        } else {
            s.clear_demo()
        }
    })
}
#[tauri::command]
async fn backup_store(db: State<'_, Database>) -> Result<bool, String> {
    access(&db, |s| s.backup_access())?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Simple POS backup", &["posbak"])
        .set_file_name("Simple-POS.posbak")
        .save_file()
        .await
    else {
        return Ok(false);
    };
    access(&db, |s| s.backup(file.path()))?;
    Ok(true)
}
#[tauri::command]
async fn restore_store(db: State<'_, Database>) -> Result<Option<String>, String> {
    access(&db, |s| s.backup_access())?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Simple POS backup", &["posbak"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let recovery = access(&db, |s| s.restore(file.path()))?;
    Ok(Some(recovery.display().to_string()))
}
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let path = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&path)?;
            app.manage(Mutex::new(Store::open(&path.join("store.sqlite3"))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            landing,
            settings,
            save_details,
            save_user,
            demo_mode,
            backup_store,
            restore_store,
            report_data,
            record_count,
            export_report,
            sales_list,
            sale_detail,
            reverse_sale,
            preview,
            held,
            hold,
            discard,
            checkout,
            save_pdf,
            create_admin,
            login,
            logout,
            navigate,
            set_theme,
            catalog,
            product_list,
            history,
            product_photo,
            change_inventory,
            import_csv,
            export_csv
        ])
        .run(tauri::generate_context!())
        .expect("Unable to start Simple POS");
}
