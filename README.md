<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/preview/night.png">
  <img src="docs/preview/day.png" width="100%" alt="Simple POS — Offline checkout for Windows, shown on a neighborhood shop counter">
</picture>

<h1 align="center">Simple POS</h1>

<p align="center"><strong>Keep selling when the internet goes down.</strong><br>
Run checkout, track stock, and balance the drawer on one Windows PC.</p>

<p align="center">
  <a href="https://github.com/jamUpstream/point-of-sale/actions/workflows/windows.yml"><img alt="Windows build and tests" src="https://github.com/jamUpstream/point-of-sale/actions/workflows/windows.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-2453d6"></a>
</p>

<p align="center">
  <a href="#get-the-windows-app"><strong>Get the Windows app</strong></a> ·
  <a href="#try-a-sale"><strong>Try a sale</strong></a> ·
  <a href="docs/GUIDE.md"><strong>User guide</strong></a> ·
  <a href="#build-from-source"><strong>Build from source</strong></a>
</p>

## From the first scan to the last cash count

Simple POS is an open-source register for a single shop. Scan a barcode, enter cash received, and print a receipt. The same checkout updates your inventory and daily sales report. Your records stay on the PC, and the installed app runs without a server, internet connection, or cloud account.

[![Simple POS checkout with four products in the cart, low-stock warnings, and a ₱115.45 total](docs/screenshots/sell.png)](docs/screenshots/sell.png)

**A customer forgot something?** Press <kbd>F4</kbd> to hold their cart, ring up the next customer, then press <kbd>F4</kbd> again to resume. Each cashier can keep one held cart across restarts. Checkout rechecks prices and available stock before completing the sale.

[See checkout in dark mode](docs/screenshots/sell-dark.png) · [View the PIN screen](docs/screenshots/login.png)

## Behind the counter

| **Know what to reorder** | **Find a past sale** |
| --- | --- |
| [![Product list showing stock levels and prices](docs/screenshots/products.png)](docs/screenshots/products.png) | [![Sales history with filters and a saved receipt](docs/screenshots/history.png)](docs/screenshots/history.png) |
| Filter low stock, check movement history, or bring in your catalog with a [sample CSV](Simple-POS-Test-Products.csv). | Search by date, cashier, or payment method. Reprint a receipt or record a full reversal with a reason. |
| **Close the day** | **Set up your shop** |
| [![Reports with best sellers, sales chart, and drawer count](docs/screenshots/reports.png)](docs/screenshots/reports.png) | [![Store settings with receipt and user options](docs/screenshots/settings.png)](docs/screenshots/settings.png) |
| Compare expected cash with the drawer count, see best sellers, and export the figures to CSV. | Give cashiers their own PINs, choose PHP, USD, or EUR, and set up 58 mm or 80 mm receipts. |

The cover is a promotional mockup. The screen previews show the app with demo data. Select a preview to see it at full size.

## Get the Windows app

1. Open [Windows builds](https://github.com/jamUpstream/point-of-sale/actions/workflows/windows.yml) while signed in to GitHub. Choose a successful run on `main`.
2. Under **Artifacts**, download **simple-pos-windows-x64**. Extract the ZIP and run the setup executable. The installer includes WebView2 for offline installation.
3. Create a local administrator account with a four-digit PIN. Keep the PIN safe. There is no online reset.

If a build is still running or its artifact has expired, you can [build the app locally](#build-from-source).

## Try a sale

Open **Settings → Load demo data → Start demo** to explore a temporary shop with 24 products, six categories, and three past sales. Sign in as **Demo Admin** with `1234` or **Demo Cashier** with `5678`.

| At the register | What to look for |
| --- | --- |
| Press <kbd>F2</kbd>, type `0298641200013`, then press <kbd>Enter</kbd>. | A bottle of water appears in the cart for ₱12.50. |
| Increase the quantity to two. Press <kbd>F9</kbd> and enter `50` in cash. | The total is **₱25.00** and the change is **₱25.00**. |
| Complete the sale and open **History**. | Review the receipt, print it, or save a PDF. |

Restart the app to return to your live store. Demo sales stay separate from live records.

> [!IMPORTANT]
> Simple POS records e-wallet references. Confirm payments and issue refunds through your payment provider. Receipts are for store records only and are not BIR-accredited tax receipts. [Back up your data](docs/GUIDE.md#storage-and-recovery) regularly and keep unencrypted backups private.

## Build from source

The desktop app uses **Tauri 2**, **React**, **TypeScript**, **Rust**, and **SQLite**. On Windows x64, install Node.js 24, the stable Rust MSVC toolchain, Visual Studio C++ Build Tools with the Windows SDK, and WebView2.

```powershell
git clone https://github.com/jamUpstream/point-of-sale.git
cd point-of-sale
npm.cmd ci
npm.cmd run tauri dev
```

[Tests and installer build](docs/GUIDE.md#build-from-source) · [CSV format](docs/GUIDE.md#import-products) · [Reporting rules](docs/GUIDE.md#reports-and-drawer-counts) · [Project layout](docs/GUIDE.md#project-layout)

## License

Released under the [MIT License](LICENSE). See [third-party notices](public/frontend-notices.txt) for bundled fonts and libraries.
