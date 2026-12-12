# Simple POS 0.1.1 UI audit

12 December 2026 · Windows x64 · Light and dark themes

## Baseline

The original checkout prioritized selling well. The main usability problems came from fixed widths, ambiguous mode controls and tall dialogs. Repeated white surfaces and similar button weights made it harder to identify groups. The blue accent, Inter, visible prices and 44 px control target remain appropriate for this register.

The initial design review scored 13/20 on a 0–4 scale. Accessibility 3, performance 3, theming 3, responsive layout 1 and avoidance of common UI problems 3. These are qualitative judgments. The automated results below are separate.

## Findings and changes

No P0 blockers. Two P1, four P2 and one P3 findings. The review followed Impeccable audit, adapt, harden, animate and polish, with Break UI stress cases.

| Priority | Location and impact | Change |
| --- | --- | --- |
| P1 | Sell and History squeezed product tiles, filters and receipt details at small effective widths. Tiles overflowed through 680 px in the baseline sweep. | Compact labelled navigation, smaller side panels and stacked layouts below 720 px. WCAG 1.4.10. |
| P1 | Login, Products, Reports and Settings exceeded the available width at high zoom. Narrow tables obscured field associations. | Fluid cards and grids, stacked rows with inline labels and wrapping filters. WCAG 1.4.10. |
| P2 | Shared dialogs had inconsistent initial focus and a sticky alert tied to a fixed header height. | Separate header and scrolling body, first editable input focus, native Escape and safe backdrop dismissal. Forms keep their contents when clicked outside. The product form groups related fields so Save and stock are visible at 760 × 600. WCAG 2.4.3 and 2.4.11. |
| P2 | Navigation and Settings described the next theme without stating the active one. | One named Dark mode switch with synchronized checked state, keyboard activation and focus retention. WCAG 4.1.2. |
| P2 | Low stock depended on color on the register. Input borders were faint. | Explicit Low label and higher contrast field outlines in both themes. WCAG 1.4.1 and 1.4.11. |
| P2 | Plain loading messages gave little sense of the incoming layout. | Eight loading states with accessible status text and limited shimmer. No artificial delay in the application. WCAG 4.1.3. |
| P3 | Weak interaction feedback and visual hierarchy. | Aligned amounts, separated cart total, clearer current navigation, 120 ms pointer press, 150–180 ms dialog entry and 180 ms switch movement. Reduced motion disables these effects and shimmer. |

## Verification

- Playwright with Chrome, demo IPC fixtures and long unbroken product, category and account names. Checked horizontal overflow on login, register, payment, products, edit product, history with a selected sale, reports and settings. Both themes passed with normal and stress data.
- Tested 36 viewport sizes in CSS pixels. The shipping window minimum remains 760 × 600. Smaller sizes simulate reflow under scaling.
  - 320×568, 360×640, 390×844, 450×681, 451×680, 520×420, 600×480, 639×461, 640×460, 641×459, 680×480, 719×640
  - 720×600, 759×600, 760×600, 768×1024, 800×600, 820×1180, 900×650, 970×600, 971×700, 1024×768, 1040×600, 1041×720
  - 1100×700, 1101×700, 1280×540, 1280×720, 1366×768, 1440×900, 1536×864, 1649×900, 1650×900, 1920×1080, 2560×1440, 3840×2160
- Axe found no automated WCAG 2 A, AA or 2.1 AA violations on the eight sampled views at 1366 × 768 in either theme. This does not establish full accessibility conformance.
- Exercised discounts, cancellation, logout, categories, import, product creation, archive confirmation, receipt preview, reversal, custom dates and user dialogs at seven additional size checks per dialog in each theme. Verified Escape, nested dismissal, payment focus return, backdrop protection, keyboard theme synchronization, startup and register skeletons with delayed fixture responses, F2, F9, reduced motion, first setup, empty store, load failure and cashier navigation.
- An isolated Windows WebView2 smoke build used production frontend assets, a temporary database and simulated file picker paths. It passed setup, settings, user administration, demo transitions, backup and restore, sale and receipt checks. The 29 Rust tests passed. The NSIS executable payload matched the release build after accounting for the bundle marker.
- Remaining manual coverage includes real monitor DPI changes, touch hardware, screen readers, installer execution and physical thermal printing. The display tests sample sizes and states. They cannot exhaust every possible combination.
