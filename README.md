<div align="center">
  <img src="./src-tauri/icons/128x128.png" alt="Journ-Ex Logo" width="96" height="96" />
  <h1>Journ-Ex</h1>
  <p>
    <strong>Offline-first Neo-Brutalist personal expense tracker powered by Tauri v2, Rust, Svelte 5, and local SQLite (WAL).</strong>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Tauri_v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=000000" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Rust-DEA584?style=for-the-badge&logo=rust&logoColor=000000" alt="Rust" />
    <img src="https://img.shields.io/badge/Svelte_5-FF3E00?style=for-the-badge&logo=svelte&logoColor=000000" alt="Svelte 5" />
    <img src="https://img.shields.io/badge/Tailwind_CSS-06B6D4?style=for-the-badge&logo=tailwindcss&logoColor=000000" alt="Tailwind CSS" />
    <img src="https://img.shields.io/badge/SQLite_WAL-003B57?style=for-the-badge&logo=sqlite&logoColor=FFFFFF" alt="SQLite WAL" />
    <img src="https://img.shields.io/badge/Linux_.deb-A81D33?style=for-the-badge&logo=linux&logoColor=FFFFFF" alt="Linux .deb" />
    <img src="https://img.shields.io/badge/Android_.apk-34A853?style=for-the-badge&logo=android&logoColor=000000" alt="Android .apk" />
    <img src="https://img.shields.io/badge/License-MIT-000000?style=for-the-badge" alt="License" />
  </p>
</div>

---

## Table of Contents

- [Screenshots Gallery](#screenshots-gallery)
  - [Desktop (PC) Previews](#desktop-pc-previews)
  - [Mobile (Android) Previews](#mobile-android-previews)
- [Feature Architecture & Capabilities](#feature-architecture--capabilities)
- [Tech Stack & Directory Tree](#tech-stack--directory-tree)
- [Development & Build Instructions](#development--build-instructions)
  - [Prerequisites](#prerequisites)
  - [Local Development & Testing](#local-development--testing)
  - [Distribution Builds](#distribution-builds)
- [Contributing Guidelines](#contributing-guidelines)

---

## Screenshots Gallery

### Desktop (PC) Previews

| | |
| :---: | :---: |
| <img src="./Screenshots/PC/PC-Home.png" alt="Desktop Home Dashboard" /><br />**Home & Net Balance Dashboard** | <img src="./Screenshots/PC/Desktop-Transaction_section.png" alt="Desktop Quick Entry" /><br />**Quick Entry (+ Addition / - Subtraction)** |
| <img src="./Screenshots/PC/Pc-Today's_Expenses.png" alt="Desktop Today's Entries" /><br />**Today's Entries & Itemized Log** | <img src="./Screenshots/PC/Pc-Calendar.png" alt="Desktop 365-Day Calendar" /><br />**365-Day Calendar Heatmap** |
| <img src="./Screenshots/PC/PC-Periodic_Expenses.png" alt="Desktop Periodic Expenses" /><br />**Periodic Daily Outflows** | <img src="./Screenshots/PC/Pc-Payment_Modes.png" alt="Desktop Payment Modes" /><br />**Payment Modes Manager** |
| <img src="./Screenshots/PC/PC-Emergency.png" alt="Desktop Savings Target" /><br />**Savings Target & Review Frequency** | <img src="./Screenshots/PC/PC-Backup.png" alt="Desktop Backup & Restore" /><br />**Atomic JSON Backup & Restore** |

### Mobile (Android) Previews

<div align="center">
  <table>
    <tr>
      <td align="center">
        <img src="./Screenshots/Mobile/Mobile-Home_Page.jpg" width="240" alt="Mobile Home Page" /><br />
        <sub><strong>Home Dashboard</strong></sub>
      </td>
      <td align="center">
        <img src="./Screenshots/Mobile/Mobile-Transaction_Section.jpg" width="240" alt="Mobile Quick Entry" /><br />
        <sub><strong>Quick Entry</strong></sub>
      </td>
      <td align="center">
        <img src="./Screenshots/Mobile/Mobile-Today's_Entries.jpg" width="240" alt="Mobile Today's Entries" /><br />
        <sub><strong>Today's Entries</strong></sub>
      </td>
      <td align="center">
        <img src="./Screenshots/Mobile/Mobile-Calendar.jpg" width="240" alt="Mobile Calendar Heatmap" /><br />
        <sub><strong>365-Day Calendar</strong></sub>
      </td>
    </tr>
    <tr>
      <td align="center">
        <img src="./Screenshots/Mobile/Mobile-Periodic_Expenses.jpg" width="240" alt="Mobile Periodic Expenses" /><br />
        <sub><strong>Periodic Outflows</strong></sub>
      </td>
      <td align="center">
        <img src="./Screenshots/Mobile/Mobile-PaymentMode.jpg" width="240" alt="Mobile Payment Modes" /><br />
        <sub><strong>Payment Modes</strong></sub>
      </td>
      <td align="center">
        <img src="./Screenshots/Mobile/Mobile-Emergency.jpg" width="240" alt="Mobile Savings Target" /><br />
        <sub><strong>Savings Target</strong></sub>
      </td>
      <td align="center">
        <img src="./Screenshots/Mobile/Mobile-Backup.jpg" width="240" alt="Mobile Backup & Restore" /><br />
        <sub><strong>JSON Backup & Restore</strong></sub>
      </td>
    </tr>
  </table>
</div>

---

## Feature Architecture & Capabilities

- **Quick Entry (+ Addition / - Subtraction):**
  Uses integer minor-unit math to eliminate floating-point drift, paired with instant input validation, localized calendar date stamping (`YYYY-MM-DD`), and tactile Neo-Brutalist micro-interactions.
- **Periodic Daily Outflows:**
  Supports flexible scheduling with start dates, optional end bounds (or ongoing), and configurable occurrences per day (`N`x/day). An idempotent backfill engine runs on app startup using deterministic IDs so missed days are populated without creating duplicate entries.
- **Payment Modes:**
  Ships with `Cash` and `UPI` defaults, supports custom mode creation, and enforces safe deletion: unreferenced modes are hard-deleted, while referenced modes are soft-archived so foreign keys never break historical records.
- **Savings Target & Review Frequency:**
  Tracks real-time net balance against active savings targets with progress visualization and customizable review cadences (`Daily`, `Weekly`, `Monthly`, `Custom Date`) with due-date alert banners.
- **365-Day Calendar Heatmap:**
  Powered by backend SQL aggregation (`get_year_calendar`) to compute daily totals, yearly navigation, spend-intensity styling, and an interactive day drawer displaying itemized logs.
- **Atomic JSON Backup & Restore:**
  Provides versioned schema export and import executed inside a single SQLite transaction (`BEGIN IMMEDIATE ... COMMIT`), wired through `@tauri-apps/plugin-dialog` and `@tauri-apps/plugin-fs` for Android Scoped Storage compatibility.
- **Neo-Brutalist UI & Theming:**
  Built with high-contrast borders, solid unblurred offset drop shadows, tabular monospace numerals, and instant Light/Dark theme toggling.

---

## Tech Stack & Directory Tree

| Layer | Technology |
| :--- | :--- |
| **Frontend** | Svelte 5, TypeScript, Tailwind CSS v4, Lucide Svelte |
| **App Shell** | Tauri v2 (Desktop Linux & Android) |
| **Backend** | Rust (2021 Edition), `chrono`, `serde`, `uuid` |
| **Persistence** | Local SQLite via `rusqlite` (bundled, WAL mode) |
| **Tooling** | Vite 6, `pnpm`, `svelte-check`, Cargo |

```text
Journ-Ex/
├── Screenshots/                 # Desktop (PC) & Mobile (Android) UI previews
│   ├── PC/
│   └── Mobile/
├── src/                         # Svelte 5 frontend
│   ├── app.css                  # Tailwind v4 & Neo-Brutalist theme tokens
│   ├── App.svelte               # Root application shell & navigation
│   ├── main.ts                  # Frontend entrypoint
│   └── lib/
│       ├── api.ts               # Typed Tauri IPC command bindings
│       ├── format.ts            # Minor-unit currency & date formatters
│       ├── toast.svelte.ts      # Reactive toast notification store
│       └── components/          # Feature UI modules (QuickEntry, YearlyCalendar, etc.)
├── src-tauri/                   # Rust & Tauri v2 backend
│   ├── Cargo.toml               # Rust dependencies & crate configuration
│   ├── icons/                   # App icons for desktop & mobile bundles
│   └── src/
│       ├── main.rs              # Desktop binary entrypoint
│       ├── lib.rs               # Tauri builder, plugin & command registration
│       ├── db.rs                # SQLite (WAL) initialization, migrations & backfill
│       ├── models.rs            # Serde data models & backup schema
│       └── commands.rs          # IPC command handlers
├── package.json                 # Node scripts & frontend dependencies
└── .gitignore                   # Git ignore rules (tracks Screenshots/)
```

---

## Development & Build Instructions

### Prerequisites

- **Rust:** Latest stable toolchain via [`rustup`](https://rustup.rs/)
- **Node.js & pnpm:** Node.js 22+ and `pnpm`
- **Java:** OpenJDK 17 or 21 (for Android builds)
- **Android SDK & NDK:** Configured with `ANDROID_HOME` and `NDK_HOME` (for Android builds)
- **Linux System Dependencies:** `webkit2gtk-4.1`, `zenity`, `librsvg` (plus standard `build-essential` / `libssl-dev` packages)

### Local Development & Testing

```bash
# Install frontend dependencies
pnpm install

# Launch the Tauri desktop app in development mode
pnpm tauri dev

# Run Rust backend unit & integration tests
cargo test --manifest-path src-tauri/Cargo.toml
```

### Distribution Builds

- **Linux `.deb` package:**
  ```bash
  pnpm tauri build --bundles deb
  ```
- **Android `.apk` package:**
  ```bash
  pnpm tauri android init
  pnpm tauri android build --apk
  ```
  > **Note on Android Signing:** Release APKs must be aligned and signed before distribution using `zipalign` and `apksigner` from the Android SDK Build-Tools.

---

## Contributing Guidelines

Contributions are welcome! Please follow the standard workflow:

1. **Fork** the repository.
2. **Create a feature branch** (`git checkout -b feat/your-feature`).
3. **Run pre-submission checks** before opening a Pull Request:
   ```bash
   cargo test --manifest-path src-tauri/Cargo.toml
   pnpm build
   ```
4. **Open a Pull Request** with a clear description of your changes.
