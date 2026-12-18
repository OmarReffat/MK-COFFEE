# MK COFFEE design system

## Approved references

| Reference | Apply to |
| --- | --- |
| [Light dashboard](references/01-dashboard-light.png) | Espresso rail, cream surfaces, gold emphasis, coffee hero, quick actions and dashboard panel hierarchy |
| [Dark mobile POS](references/02-pos-mobile-dark.png) | Compact header, touch targets, selected tabs and bottom dock |
| [Products](references/03-products.png) | Desktop grid, mobile list, local product imagery and consistent editor controls |
| [POS, tables and checkout](references/04-pos-tables-checkout.png) | Full-width selling workspace, status treatments and checkout hierarchy |
| [Invoices and reports](references/05-invoices-reports.png) | Dense filters, tabular alignment, semantic badges and detail panels |

The mockups describe composition and interaction hierarchy. Their amounts, tax percentages, notifications, delivery choices, and records are illustrative. Future work covers feature management, products with local images, manual inventory, suppliers and purchases, POS and tables, checkout and change, periodic invoice history, cash management, expenses and profits, reports and exports. Inventory remains manual by default. Authorized product editors may enable optional POS stock deduction for that product; show the linked units and deduction mode explicitly.

## Color

| Token | Cream theme | Espresso theme |
| --- | --- | --- |
| Canvas | `#F5F1EB` | `#1A120F` |
| Surface | `#FFFCF8` | `#251812` |
| Subtle surface | `#F0E6DA` | `#35251C` |
| Text | `#251812` | `#FAF0E6` |
| Muted text | `#69584E` | `#C9B9AC` |
| Accent text | `#65432F` | `#EDBD81` |
| Surface border | `#DDD0C4` | `#523B2D` |
| Control border | `#958072` | `#967964` |
| Success | `#216749` | `#8DDEAC` |
| Error | `#9D342A` | `#FF9B90` |
| Focus | `#875022` | `#FFCB88` |

Coffee brown `#563626` and gold `#C89B55` anchor the brand. Primary actions use dark ink on warm gold. Reserve the highest emphasis for selection and the primary action. Keep elevation subtle and avoid using surface borders as focus rings. Shared values live in `src/theme.css`.

## Type, spacing, and components

- Use bundled Cairo Variable. Use 800–900 for page titles, 750–850 for navigation and panel titles, and regular weight for help text. Keep product names and Arabic headings readable at narrow widths. Use tabular figures for numerical columns.
- Use a 4 px spacing base with 8–16 px control and panel gaps. Use 10–11 px control radii and 16 px panel radii. Keep dense rows scannable and controls at least 44 px high.
- Use `surface` for cards and panels, `ui-button` for neutral controls, `ui-primary` for the most important action, and `module-icon` for compact feature icons. Use local Lucide icons with a consistent stroke. Decorative icons are hidden from assistive technology.
- Inputs include visible labels, inline feedback, and programmatically associated guidance. Never shrink interactive hit areas for compact forms. Tables use semantic headings, logical alignment, readable row separators, and a contained scroll region when needed.
- Badges pair a semantic color with text. Dialogs need a label, focus containment and restoration, keyboard dismissal when safe, and an explicit confirmation for destructive changes. Preserve the existing native backup picker and restore confirmation.
- Desktop navigation uses an espresso rail with localized labels and a gold active state. Keep names available when the rail collapses. Compact account and preference controls belong in the top bar.

## Layout and accessibility

Below 768 px, primary allowed routes go in the bottom dock. Secondary allowed routes go under More. Escape closes More and restores focus. Route changes focus main content. Keep the dock above safe areas and out of the way while text fields are focused. Android applies system-bar, cutout, and keyboard insets natively. Preserve document scrolling for short authentication and setup viewports. POS and inventory retain full-width workspaces.

Arabic is the first-run default. English changes the document language and direction. Use logical properties and mirror directional icons only when needed. Use bidi isolation for account names and left-to-right inputs where required by identifiers. Maintain WCAG AA contrast for normal text (4.5:1), large text (3:1), and necessary controls and focus indicators (3:1). Retain visible keyboard focus, explicit labels, and reduced-motion support. Keep user-facing strings in the localization resources.

Appearance preferences use browser storage only for theme and language. Business data, permissions and authentication remain native. Reference screenshots stay under documentation. The dashboard uses a separate, locally bundled generated café photo.

## Phase 03.1 implementation notes

The live dashboard puts permitted shortcuts first and labels sales and stock panels as in development. It uses a generated café banner and a direction-aware rail and dock. The references show future product grids, sales metrics, invoice tables, and checkout. The current build deliberately leaves those business workflows in their existing placeholder state. Browser screenshots use the production bundle, synthetic accounts and offline request interception.
