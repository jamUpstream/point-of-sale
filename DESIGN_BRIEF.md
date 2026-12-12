# Simple POS design brief: LOCKED (v3)

## Identity and direction
Offline desktop POS and inventory app. Style A "Clean": light, blue, compact tiles, with a matching dark mode. Touch friendly (44px minimum targets).

## Screens
| Screen | Contents | Access |
|---|---|---|
| Login | account choice, PIN pad, wrong PIN error | all |
| Sell | search, category chips, product tiles, cart, discount, hold, payment, receipt | all |
| Products | list, low stock filter, add/edit, optional photo, stock adjustment, history, archive, CSV | cashier view only |
| History | filters, sale list, receipt panel, reprint, void with reason | cashier sees own, no void |
| Reports | range, four stats, 7 day chart, best sellers, cash count | admin |
| Settings | store, users, appearance, backup and restore, demo data | admin |

## Components
Window title bar, sidebar item with icon, button (default, primary, warning), input, select, chip, product tile, cart line, table row, stat card, side panel, modal, toast, photo placeholder (initials).

## Decisions
- v1: style A chosen over Dark counter and Friendly
- v2: light and dark mode; tile and cart density approved; sidebar order approved
- v3: sidebar icons; optional product photos; Reports unchanged

## Not drawn in the mockup (build from the prompt)
First-launch admin setup, add/edit user form, per-item discount, real printing, CSV, backup and restore, custom report dates, category management.
