# Simple POS

## Goal
Build an offline point-of-sale and inventory desktop app for a small retail store. It will be a public GitHub project, so anyone must be able to clone it, run it and try it with demo data.

## Stack
- Desktop: Tauri + React + TypeScript (strict), Rust backend
- Database: local SQLite with versioned migrations
- No server, cloud service or online account. Everything works without internet.

## Approved design (locked, match it)
If mockup files are provided, treat them as the visual reference (their script is mock logic only, do not reuse it).

- Clean, light, blue business app with a matching dark mode, toggled from the sidebar and Settings, remembered between launches
- Font: Inter, bundled with the app (no web font requests). Base 14px, page titles 22px, sale total 32px
- Radius: controls 10px, cards 12px, modals 14px. 1px borders, no heavy shadows
- Touch friendly: every control at least 44px; Pay button 56px
- Light colors: background #f4f5f7, panel #ffffff, text #171a21, muted #5a6170, border #dfe2e8, accent #2453d6, on accent #ffffff, selected #e8eefc, warning #a4510a
- Dark colors: background #10131a, panel #1a1f29, text #e9ecf3, muted #9aa3b5, border #2d3442, accent #7ea2ff, on accent #0b1226, selected #26324f, warning #f2b155
- Designed for 1366x768 and up
- Left sidebar, 184px, in this order, each with a line icon: Sell (cart), Products (box), History (clock arrow), Reports (bar chart), Settings (sliders). Theme toggle, current user and Log out sit at the bottom
- Cashiers see only Sell, Products and History

### Screens
- **Login:** choose account, PIN pad, clear wrong-PIN message
- **Sell:** search on top, category chips, grid of tiles (min 150px wide: photo, name, stock, price) and a 320px cart on the right with quantity buttons, discount, total, Hold, Cancel and Pay. Payment and receipt open in modals
- **Products:** title bar with low-stock filter, Import CSV, Export CSV and Add product; search; table of photo thumbnail and name, category, cost, price, stock. Clicking a row opens an edit modal with stock adjustment and history
- **History:** filter chips (All, Cash, E-wallet, Voided), sale list, receipt panel on the right with Reprint and Void or refund
- **Reports:** Today / 7 days / 30 days, four stat cards (sales, transactions, gross profit, low stock), 7-day bar chart, best sellers, end-of-day cash count, Export CSV
- **Settings:** store details, users, appearance, data (backup, restore, load or clear demo data)
- Every list has empty, loading and error states. Long product names wrap without breaking layouts. Destructive actions ask for confirmation

## Features
- PIN login with hashed PINs; Admin (everything) and Cashier (sell, view products, view own sales). First launch creates the admin account (design this screen in the same style)
- Admin can add, edit and deactivate users
- Search by name, SKU or barcode (USB scanners act as keyboard input)
- Per-item and whole-sale discounts, hold and resume sales
- Cash (automatic change) and e-wallet (reference number only, no integration)
- Receipt preview, system print dialog, save as PDF, 58mm or 80mm
- Shortcuts: F2 search, F4 hold, F9 pay, Esc cancel
- Products: name, SKU, barcode, category, cost, price, stock, reorder level, optional photo; add, edit, archive; manage categories
- Optional photo: add, replace, remove. Accept JPG, PNG and WebP, validate and resize on import, store files in the app data folder with the path in the database. Without a photo, show the product's initials
- Stock in, stock out and adjustments with a reason; history per product
- Sales history by date, cashier and payment type; void or refund by admin only with a reason, stock returns automatically
- Reports for a chosen date range, sales by category, expected versus actual cash
- Store name, address, receipt footer, currency (default PHP), optional tax rate
- CSV import and export; backup and restore including photos; demo data

## Data rules
- Money is stored as integer centavos, never floating point
- A sale, its items, payment and stock changes save in one database transaction
- Stock changes only through stock movement records
- Sale items keep the name, price and cost at the time of sale
- Never hard delete products or sales
- Block selling more than the available stock

## Architecture
- Separate UI, business logic and database access
- Totals, discounts, tax, change and stock calculations are pure, tested functions
- Validate all input, use parameterized queries and enforce roles in the backend
- Test calculations, sale transactions, voids and refunds, and migrations

## Repository
- README with screenshots, features, setup and build steps
- MIT license and .gitignore (never commit a real database or user photos)
- Demo data with fake names and original or placeholder images only
- GitHub Actions that run tests and build release installers

## Process
1. Ask your clarifying questions first (maximum 5).
2. Write PLAN.md with the database schema, screens and milestones, then wait for approval.
3. Build in these milestones:
   a. Project setup, design tokens, database, migrations, login
   b. Products, photos and inventory
   c. Sell screen, payment, receipts
   d. Sales history, voids and refunds
   e. Reports and end-of-day
   f. Settings, users, backup and restore, demo data
   g. Polish, tests, README, release build
4. For screens not described above, show a mockup and wait for approval before coding it.
5. After each milestone, summarize what changed and how to run it, then stop and wait for "go".

## Out of scope
Cloud sync, multiple branches, online payment integration, official tax or BIR-accredited receipts (say so in the README), supplier purchase orders, customer credit, loyalty points.

## Open questions
1. Which operating system comes first? (assume Windows)
2. Default receipt paper: 58mm or 80mm? (assume 58mm)
