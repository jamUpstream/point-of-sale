# Simple POS implementation plan

**Milestones A–G implemented** · Windows x64 · 58 mm default receipt · 80 mm optional

## Milestone G release checks

Version 0.1.0 includes a per-user NSIS installer with the offline WebView2 runtime, a standalone executable, SHA-256 checksums, README screenshots, MIT license and Windows CI. The build outputs are local and excluded from version control.

- A clean source copy installed locked npm dependencies, passed strict TypeScript, Rust formatting, Clippy and 29 Rust tests, and produced an optimized Windows build using cached Rust dependencies.
- Browser checks covered both themes at 1366 × 768 with demo fixtures. Long tile names now expand their row and cart discount controls have room for the label.
- The isolated Windows test build loaded the production frontend, upgraded a test store, and exercised user roles, demo switching, backup, restore, tax and receipt preview. The test redirected file dialogs to temporary paths.
- The installer was extracted locally. The app binary matched the build after accounting for Tauri's NSIS marker, and the embedded WebView2 installer had a valid Microsoft signature.
- The hosted workflow and its silent install and first-launch steps have not run. Physical printer, scanner, touch input and native dialogs remain unverified. The local release is unsigned.

From the project root, run `npm ci` for a fresh checkout, then `npm run tauri dev` for the desktop app. Run `npm test` for the Rust tests. Account setup, sign-in, Sell, Products, History, Reports and Settings are available.

Settings controls users, receipt details, tax, currency, theme, backups and demo mode. Changing currency keeps catalog prices and costs numerically unchanged. Historical reports and drawer counts are separated by currency.

Backups use the unencrypted `.posbak` format. Store files privately. Restore checks the checksum, database schema, integrity and photos, creates a local recovery copy in the app data backups folder and returns to sign-in. Use an account from the restored backup.

Demo mode creates a temporary store with 24 products and three sales. Initial demo PINs are 1234 for Demo Admin and 5678 for Demo Cashier. Clear the demo in Settings or restart to return to the live store.

Milestone F passed 27 Rust tests and a Windows workflow on a copy of the Milestone E test database. The workflow used temporary backup paths and verified an 80 mm receipt preview. Native file dialogs, physical printing, scanner and touch hardware remain unverified.

Reports count completed checkouts and show reversals separately. Net sales include tax and deduct reversals on their business date. Gross profit excludes tax. Low stock reflects current inventory. The chart ends on the selected end date, and the drawer count applies only to that day. Corrections preserve earlier counts.

Milestone E passed 23 Rust tests and a Windows workflow on a copy of the Milestone D test store. Verified date filters, drawer discrepancies, corrections after login and exported CSV contents. The test bypassed the native save dialog.

On Sell, use F2 to focus search and Enter to add an exact barcode or SKU. F4 holds or resumes one sale per user. F9 opens payment. Escape clears a search, closes a dialog or asks to cancel the sale. E-wallet payments require external confirmation.

History filters by original sale date. Cashiers can view and reprint their own receipts. Admins can void or refund a full sale once, with a reason. The app restores stock and records the reversal on the current business date. Staff handle money transfers separately. Reprints preserve the original receipt.

Milestone D passed 20 Rust tests and a Windows workflow using a copy of the Milestone C test store. The rendered 58 mm reprint matched the original. Native dialogs and physical printing remain unverified.

Milestone C checks passed on a separate Windows test store, including keyboard simulation and PDF output at both widths. Physical scanner, printer, native print and save dialogs still need manual verification.

Export Products to get the CSV template. Import matches SKUs case-insensitively for ASCII, replaces the listed stock counts through movements and retains existing photos. Each file is applied in one transaction. Keep SKU and barcode columns formatted as text when editing a CSV to preserve leading zeros.

Build a single-store desktop app that works offline, including login, sales, reporting and printing. A fresh clone must run with local demo data and no online account. Use Tauri, strict TypeScript, React, Rust and SQLite.

## Decisions for review

Windows and 58 mm are confirmed. The following are proposed defaults for the first release.

- Default to PHP and no tax. Apply item discounts first, then the cart discount, then optional tax on the discounted subtotal. Accept fixed amounts or percentages. Round half up to a centavo at each step and allocate shared discounts and tax across lines by largest remainder, breaking ties by line order. Reject negative totals.
- Use whole units for inventory. Each cashier can hold one cart across restarts, matching the v3 Hold/Resume control. Holding does not reserve stock. Show price or availability changes on resume and recheck at checkout.
- A void cancels a mistaken sale. A refund records a return of the entire sale. Both require an admin and a reason, return stock once and reverse the original payment method in the records. Staff handle any actual money transfer separately.
- Use the PC's local business date. Record reversals on the date performed. Expected cash equals opening cash plus net cash sales less cash reversals, excluding e-wallet payments. Default opening cash to zero. Count the store drawer once per day and retain corrections.

## Architecture and data

React renders screens and calls typed Tauri commands. Rust owns the authenticated session, permissions, validation, calculations and transaction boundaries. Keep calculations independent of UI and storage. SQLite repositories use parameterized queries, foreign keys and numbered migrations. Bundle Inter and all runtime assets. Store the database and processed photos under the Windows app data directory.

### SQLite schema

Use integer primary keys unless a natural key is specified. References to other records use foreign keys. Store money as integer centavos and rates as integer basis points. Use checked integer arithmetic and pass large monetary values across the UI boundary as decimal strings. Store UTC timestamps and retain the local business date for reporting.

| Tables | Main fields and constraints |
| --- | --- |
| schema_migrations | version primary key, applied_at |
| store_settings | singleton ID, name, address, receipt_footer, currency, tax_bps, paper_mm (58 or 80), theme |
| users | id, display_name, role (admin or cashier), salted PIN hash, active, created_at, updated_at. Preserve at least one active admin. |
| categories | id, unique name, archived_at |
| products | id, name, unique SKU, optional unique barcode, category_id, cost, price, reorder_level, relative photo_path, archived_at. Keep codes as text to preserve leading zeros. |
| stock_movements | id, product_id, signed quantity_delta, kind, reason, user_id, optional sale_item_id and reversal_id, created_at. Sum deltas by product for available stock. |
| held_carts, held_items | cart ID, unique user_id, cart discount type and value, held_at. Lines reference cart and product and retain quantity, displayed price and item discount. |
| sales | id, unique receipt number, unique checkout request ID, cashier_id, sold_at, business_date, currency, subtotal, item and cart discounts, tax rate and amount, total, receipt header and footer snapshots |
| sale_items | id, sale_id, product_id, name, category, unit price and cost snapshots, positive quantity, item discount, allocated cart discount, tax and line total |
| payments | id, unique sale_id, method, amount, cash tendered and change or e-wallet reference |
| reversals | id, unique sale_id, kind (void or refund), admin_id, reason, amount, created_at, business_date |
| cash_counts | id, business_date, opening amount, expected, actual, difference, admin_id, counted_at, optional prior count ID |

Index movement history by product and time, sales by date and cashier, sale items by sale, and reversals by date. Never hard delete products or sales. Use a separate demo database and photo directory so clearing demo data leaves live records intact.

### Transaction rules

1. Open a write transaction before checking stock. Authenticate the operator, aggregate quantities per product, read current product records and recompute totals. Reject inactive products, insufficient stock, invalid discounts, underpayment or missing wallet references.
2. Commit the sale, immutable item snapshots, payment, stock movements and removal of any associated hold together. A retry with the same request ID returns the original receipt. Print after commit so printer failure cannot duplicate a sale.
3. For reversals, verify admin access and reason, insert one reversal and offset the original stock movements in one transaction. Derive status from the reversal. Preserve the original receipt.
4. Record opening inventory, CSV stock changes and manual corrections as movements with an actor and reason. Reject negative balances. Validate imports before writing and report row errors.

## Screens and access

Follow DESIGN_BRIEF.md, design-tokens.css and both mockups in mockups/v3. Use the mockups as visual references only. Match the 184 px sidebar, 320 px cart, 150 px minimum tile width, 44 px minimum controls and 56 px Pay button. Verify at 1366 × 768 and larger in both themes. Keep the theme toggle, current user and logout at the bottom of the sidebar.

| Screen | Behavior |
| --- | --- |
| First launch and Login | Create the first admin only on an uninitialized store. Choose account, enter PIN and show clear errors. Hash PINs with Argon2id and throttle repeated failures. |
| Sell | Search name, SKU or scanned barcode, filter categories, show photos or initials, edit quantities and discounts, hold, resume or cancel. Cash shows change. E-wallet requires a reference. Preview receipts, open Windows printing and save PDF at either width. F2 searches, F4 holds, F9 pays and Esc dismisses or confirms cancellation. |
| Products | Search, low-stock filter, thumbnails, category, cost, price and stock. Cashiers have read-only access. Admins edit, archive, manage categories, import/export CSV and review or adjust stock with reasons. Validate, resize, replace and remove JPG, PNG and WebP photos. |
| History | Filter by date, payment and status. Show receipt details and reprint. Cashiers can access only their own sales. Admins can filter by cashier, void or refund. |
| Reports | Admin only. Today, 7 days, 30 days and custom dates. Show sales, transaction count, gross profit excluding tax using historical costs, current low stock, seven-day chart, best sellers, category sales, cash count and CSV export. |
| Settings | Admin only. Store and receipt details, currency, tax, users and deactivation, persistent appearance, backup, restore and demo controls. |

Provide loading, empty and error states for lists, wrap long names, and confirm destructive actions. Enforce access in Rust as well as navigation. Show a mockup and obtain approval before coding any screen the brief and build prompt leave undescribed.

## Milestones and acceptance checks

| Stage | Delivery | Verify before stopping |
| --- | --- | --- |
| A | Windows project setup, bundled font, tokens, shell, migrations, first admin, login and logout | Fresh install, migration rerun, restart, invalid PIN, role restrictions and theme persistence |
| B | Products, categories, photos, stock movements, history and product CSV | Import round trip, bad rows, image validation, archive, low stock, negative stock rejection and cashier write denial |
| C | Sell, discounts, holds, payments, receipts, printing and PDF | Calculation tests, scanner input, shortcuts, restart/resume, competing checkouts, rollback, duplicate submission and both paper widths |
| D | Sales history, reprint, voids and refunds | Cashier isolation, unchanged receipt after product edits, required reason, duplicate reversal rejection and exact stock restoration |
| E | Reports, exports and end-of-day count | Reconcile known sales, discounts, tax, costs, payment types and later reversals across date boundaries |
| F | Settings, user management, backup, restore and demo mode | Protect last admin, reject deactivated users, round-trip database and photos, reject corrupt backups and confirm demo isolation |
| G | Polish, regression tests, screenshots, README, MIT license, GitHub Actions and Windows installer | Clean clone setup, automated tests, release build, offline install and launch, both themes, keyboard and touch layouts |

Start tests and .gitignore in A. Exclude real databases, backups, credentials and user photos from version control. Use fictional demo records and original or placeholder images. For backup, take a consistent SQLite snapshot and include referenced photos and a versioned manifest. Validate a staged restore before switching data, retain a recovery copy and require login again.

Document setup, features, build steps and limitations in the README. Run tests in GitHub Actions and build Windows installers for releases. Identify any printer, scanner or touch checks that could only be simulated.

**Approval gates** — Wait for plan approval before A. After each milestone, summarize changes, run instructions, checks and remaining limitations. Stop until the user says **go**.

## Out of scope

Cloud sync, multiple branches, online payment integration, official tax or BIR-accredited receipts, supplier purchase orders, customer credit and loyalty points. State the receipt limitation in the README.
