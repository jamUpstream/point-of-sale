# Simple POS user and developer guide

An offline Windows checkout and inventory app for a single retail store. Sales, stock movements, users and settings stay on the computer. No server, cloud account or internet connection is required to run the installed app.

![Simple POS with a four-item cart in the light theme](./screenshots/sell.png)

## Try the demo

Use **Refresh products** on Sell to reload stock while staying signed in. A full window reload returns to the PIN screen and discards unsaved cart changes. Use **Hold** first to save an unfinished sale.

1. Close any older copy of Simple POS. Run the Windows x64 setup executable, or [build from source](#build-from-source). The installer includes the offline WebView2 runtime.
2. On first launch, create a local administrator with a four-digit PIN. Remember it. There is no online account recovery.
3. Open **Settings → Load demo data → Start demo**. Choose **Demo Admin** with PIN `1234` or **Demo Cashier** with PIN `5678`. These PINs only work in the demo.
4. Try a sale. Press **F2**, enter `0298641200013` and press Enter. Add a second bottle, press **F9**, and enter **50** in cash. With the default demo prices, the total and change should both be **₱25.00**.
5. Complete the sale and preview the receipt. Open **History** to reprint it or use an administrator account to void the practice sale.

The temporary demo starts with 24 products, six categories and three sales. **Settings → Clear demo data** or restarting the app returns you to live sign-in. Changes made in demo mode do not affect the live store. Hold or finish your live cart before switching.

## Features

| Screen | What you can do |
| --- | --- |
| Sell | Search names, SKUs and barcodes, filter by category, adjust quantities, apply fixed or percentage discounts, hold a sale and take cash or record an e-wallet reference. |
| Products | Manage categories and products, attach JPG, PNG or WebP photos, adjust stock with a reason, inspect movement history, filter low stock, and import or export CSV. |
| History | Filter by date, payment, cashier or status. Review saved receipts, print again, or reverse an entire sale once with a reason. |
| Reports | Review net sales, gross profit, checkout counts, current low stock, best sellers, sales by category and a seven-day chart. Count the drawer, retain corrections and export CSV. |
| Settings | Manage users, theme, store details, PHP/USD/EUR, optional tax, receipt footer, paper width, backups and demo data. |

Cashiers can sell, view products, and view and reprint only their own sales. Admins manage inventory, users, reports, settings and reversals. The Rust backend enforces permissions.

| Products | History |
| --- | --- |
| ![Product list with a low-stock filter](./screenshots/products.png) | ![Sale and saved receipt details](./screenshots/history.png) |
| **Reports** | **Settings** |
| ![Daily reports and cash count](./screenshots/reports.png) | ![Store and account settings](./screenshots/settings.png) |

[Dark checkout](./screenshots/sell-dark.png) · [Demo login](./screenshots/login.png)

Screenshots show the React interface at 1366 × 768 with demo fixtures. The Windows minimum is 760 × 600. Navigation compacts on smaller displays. Use the **Dark mode** switch in the sidebar or Settings. Motion follows the system reduced-motion preference. See the [0.1.1 UI audit](./UI-AUDIT.md) for tested sizes and remaining hardware checks.

## Browsing records

Use **Rows** to show 10, 25, 50 or 100 records per page. The range shows how many records match. Use the arrows or numbered buttons to change pages. Changing the page size, product search or sales filters returns to page 1.

Products starts at 25 rows and Sales History at 50. Stock history, categories, users, sales by category and saved cash counts start at 10. Sell keeps the full scrollable catalog for scanning. CSV exports include the full catalog or report for the selected period.

## At the register

| Key | Action |
| --- | --- |
| F2 | Focus search. Keyboard-style scanners can send a barcode followed by Enter. |
| F4 | Hold the active cart or resume your held cart when the register is empty. |
| F9 | Open payment. |
| Esc | Dismiss a dialog, clear a search or request sale cancellation. |

Each user can hold one cart across restarts. A hold does not reserve stock. Checkout checks quantities and prices again. Money is stored as integer centavos. Item discounts apply before the cart discount, then optional tax applies to the discounted amount. A single SQLite transaction records the sale, payment, receipt, items and stock movements.

Receipts default to **58 mm** and also support **80 mm**. Choose the matching paper in the printer dialog. Save PDF writes a receipt at the selected width. Historical receipts retain the original sale details.

**Receipts are for store records only. Simple POS does not issue official tax or BIR-accredited receipts.** E-wallet references are recorded locally. Confirm payment externally. Voids and full refunds restore stock and reverse the recorded amount. Staff must handle any actual return of funds.

## Import products

Use [the sample CSV](../Simple-POS-Test-Products.csv) or export the current catalog for a template. Import UTF-8 text up to 8 MB with these headers in order.

```csv
name,sku,barcode,category,cost,price,stock,reorder
Bottled Water 500 mL,TEST-POS-001,0298641200013,Drinks,8.00,12.50,24,6
```

Keep SKU and barcode columns as text to preserve leading zeros. Stock and reorder levels are whole units. Matching SKUs update product details and **replace the stock count**. Differences create stock movements. Photos and unlisted products stay unchanged. A rejected row rolls back the import. Importing sample products into a live store makes persistent changes, so use demo mode for practice.

## Reports and drawer counts

Reports use the PC's local business date. Transactions count completed checkouts. Net sales include tax and subtract reversals on the day recorded. Gross profit excludes tax and uses the original item costs. The chart ends on the selected end date. The low-stock count reflects current inventory.

Drawer counts apply to the **last day** of the selected period. Expected cash equals opening cash plus cash payments less cash reversals. E-wallet payments are excluded. Corrections keep the earlier counts. Currency changes retain the numeric catalog prices without conversion. Select a currency in Reports to view its history separately.

## Storage and recovery

The Windows data directory is `%LOCALAPPDATA%\com.jamupstream.simplepos`. It contains `store.sqlite3`, the `photos` directory and any pre-restore recovery copies in `backups`. Never commit these files.

- **Settings → Back up now** saves a versioned `.posbak` file with the database and referenced photos. Backups are **unencrypted**. Keep a private copy on separate storage.
- **Settings → Restore from backup** replaces the store, including user accounts. Use a trusted, compatible backup. The app checks the checksum, schema, database integrity and photos, then creates a recovery copy before restoring. Sign in with an account from the restored backup.
- PINs are hashed with Argon2id. Five incorrect attempts trigger a 30-second cooldown. Protect the Windows account and backup storage separately.

## Build from source

Use Windows x64 with Node.js 24 and npm, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools with the Windows SDK, and WebView2 for development. The first build needs network access to download dependencies and installer tools. The application bundles Inter and its runtime assets.

From the project root in PowerShell, run

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

The Tauri command starts the React development server and desktop backend together. Close the development app before packaging. To test and build, run

```powershell
npm.cmd test
npm.cmd run build
npm.cmd run tauri -- build --ci --bundles nsis
```

The release executable is `src-tauri\target\release\simple-pos.exe`. The per-user installer is under `src-tauri\target\release\bundle\nsis\`. The larger installer includes WebView2 for offline installation. The standalone executable needs an existing WebView2 runtime.

[Windows CI](../.github/workflows/windows.yml) runs formatting, Clippy, tests, the release build and an installer check on a disposable Windows runner. Download the setup file and SHA-256 checksum from the workflow artifacts. The workflow does not publish a public release.

## Project layout

- `src/` contains the React and strict TypeScript screens and receipt renderer.
- `src-tauri/src/main.rs` exposes Tauri commands. `src-tauri/src/store/` contains business logic, SQLite operations and tests.
- `src-tauri/migrations/` contains ordered SQLite migrations. Keep existing migrations unchanged when adding new ones.
- [PLAN.md](../PLAN.md) records development milestones and verification limits.

## License

[MIT](../LICENSE). Bundled fonts and frontend libraries retain their [respective licenses](../public/frontend-notices.txt).
