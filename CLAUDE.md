# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview

Kauri is a personal finance desktop app (category budgets and expense tracking): a Tauri 2 shell with a React 19 + TypeScript + Tailwind 4 frontend. `todo.md` holds the feature list, roadmap, and open technical follow-ups; check it before planning larger work.

## Engineering principles

- **Build for the long term, not quick fixes.** Choose the abstraction the feature will need as the app grows (web/server mode, more banks, more settings), not the shortest path to working today. When a change shows that the current design doesn't fit, fix the design instead of patching around it, and leave the code looking as if the feature had been planned from the start.
- **Don't stretch an abstraction to hold something it isn't.** Put things where they belong (non-secret config is not a secret, deployment config is not a user setting) even when an existing module would make it quicker.

## Development process

`main` is protected. Never commit or push to it.

- Branch from an up-to-date `main` as `<type>/<one-or-two-words>`, e.g. `feat/transaction-import`.
- Ask the user before every commit, so they can review the diff first.
- Run the checks under Conventions before you push.
- Open a pull request into `main`. Title it like a commit message (`type: summary`). The description has `## Summary` (what and why) and `## Qualification` (what you tested and what you did not).
- Push review fixes as new commits on the same branch.
- Never approve a pull request or bypass protection. Merge only when the user tells you to, with `gh pr merge --squash`.
- During solo development, protection requires 0 approvals, because GitHub does not let authors approve their own pull requests. The user's go-ahead in chat is the approval.

## Repository layout

`mise.toml`, `CLAUDE.md` and `todo.md` live at the repo root. Everything else is in `client/`: `package.json`, `node_modules`, the Vite/ESLint/Prettier/tsconfig config, the React app in `client/src/`, and the Tauri shell and Rust code in `client/src-tauri/`. File paths in this document are relative to `client/` unless they start with the repo root files above. There is no separate `backend/` folder yet; shared Rust code moves there when a server (axum + Postgres) is added.

## Commands

Toolchains (Node, Rust) are pinned in `mise.toml`. `mise run <task>` works from anywhere in the repo. The raw `npm`/`cargo` commands below are run from `client/`.

- `npm run tauri dev` (or `mise run start`) — run the desktop app; Vite serves on fixed port 1420
- `npm run dev` — frontend only in a browser
- `npm run build` — `tsc --noEmit` then `vite build` (this is the typecheck)
- `npm run lint` / `npm run format:check` (`mise run check` runs both) / `npm run format`
- `mise run bindings` — regenerate `src/gen/bindings.ts` from Rust (also happens on every debug app start)
- `cargo test --manifest-path src-tauri/Cargo.toml` — Rust service and store tests (in-memory SQLite)
- `npm run tauri build` (or `mise run build`) — production desktop bundle

There is no frontend test framework yet.

## Architecture

- **Vite root is `src/`** (`vite.config.ts`), and the build outputs to `client/dist/`; `src/index.html` is the entry.
- **Service boundary:** the UI never touches data sources directly. `src/contexts/ServiceContext.ts` defines the `TransactionService`, `BudgetService`, `PlaidService` and `BankService` interfaces, and `ServiceProvider` injects an implementation. Pages get them through `useServices()`. `main.tsx` picks `src/services/tauri/*` (calls Rust commands) when running inside Tauri and the in-memory `src/services/stub/*` (demo data, resets on reload) in a plain browser. New data operations must be added to the interface and both implementations.
- **Rust owns the data, layered for portability.** All in the single `src-tauri` crate. `models/` holds the serde + `specta::Type` types; `error.rs` holds `AppError`. `store/mod.rs` defines one storage trait per domain (`CategoryStore`, `PlanStore`, `TransactionStore`, `SettingsStore`, `BankConnectionStore`; plain storage, no rules) and `store/sqlite/` is the sqlx impl: `SqliteStore` in `mod.rs` owns the pool and migrations, and `categories.rs`/`plans.rs`/`transactions.rs` each hold that domain's trait impl, SQL, row mappers and tests (migrations in `src-tauri/migrations/`, run by `sqlx::migrate!`; `kauri.db` lives in the app data dir). `service/` holds all business rules, validation and ID generation as small services that take `Arc<dyn …Store>` for only the domains they need (traits use `async-trait` so they are object-safe): `BudgetService` (categories, plans), `TransactionService`, `PlaidService` (Plaid keys and settings) and `BankService` (link tokens and bank connections), mirroring the TS service interfaces. `PlaidService` and `BankService` share one `Arc<PlaidCredentialSource>`, which resolves the current Plaid credentials. `commands/` are thin `#[tauri::command] #[specta::specta]` wrappers over those services, registered in `lib.rs`. A future server mode adds a Postgres `Store` under `store/` and an axum entry point over the same services. Keep rules in `service/`, never in a store implementation. Stores report typed `StoreError`s (`NotFound`, `Conflict`, `Internal`) that services translate into user-facing `AppError`s, so uniqueness and foreign-key rules are enforced by the database and not by check-then-insert in services. The JS safe-integer cap on money is enforced at the Tauri edge (`commands/`), not in services. Money is integer cents (`i64`, exported to TS as `number`). Categories are user-defined and never seeded. Each is an expense or income category (names are unique per kind), and both kinds are planned per month the same way. Transactions have no type: the amount is signed (money in positive, money out negative, never zero) and any transaction can take any category. The budget counts a transaction by its category's kind (income categories add the amount to income; expense categories add `-amount` to spending, so a refund is a positive amount that nets out its category), and an uncategorized one by its sign. Keep `src-tauri/src` top level to `lib.rs`, `main.rs`, `error.rs`, `bin/` and module folders (`commands/`, `models/`, `plaid/`, `secrets/`, `service/`, `store/`).
- **Migrations:** until the first release, schema changes are edited into `migrations/001_initial.sql` instead of adding new migration files, and the local database is deleted with `mise run wipe-db` so it is recreated (it removes `kauri.db` and its `-wal`/`-shm` files from the app data dir; check the app isn't running first).
- **Secrets, settings and deployment modes.** Secret values only go in `secrets/` (`SecretStore` with typed `SecretKey`s): `KeyringSecretStore` (OS credential store, desktop) and `EnvSecretStore` (read-only env vars, server). Non-secret user preferences go in `SettingsStore` (SQLite `settings` table, typed `SettingKey`s, string values parsed by the owning service). Deployment config (anything a server operator sets) is neither: it's passed into services at startup. The desktop app is BYOK and a future web server is managed, and this is explicit in types, never inferred: `PlaidService` takes a `PlaidCredentialSource` enum, `Byok { secrets, settings }` (desktop, user-editable) or `Managed { secrets, environment }` (server, read-only; the server entry point reads `KAURI_PLAID_ENVIRONMENT` into it). The service reports the mode to the UI as `PlaidSettings.mode`, and the UI branches on that, never on `isTauri()`. Secrets never cross IPC back to the UI (the client ID only as a last-4 hint).
- **Plaid API client:** `plaid/` is an external integration, not a store. It holds the `PlaidApi` trait (one method per Plaid call, each taking `&PlaidCredentials` because BYOK keys can change at runtime), its request/response types in `types.rs`, and `HttpPlaidClient` (reqwest with rustls, credentials sent as `PLAID-CLIENT-ID`/`PLAID-SECRET` headers, `Plaid-Version` pinned) in `http.rs`. It has no business rules. Services own product choices (link products, country codes, history days) and translate `PlaidError` into user-facing `AppError`s. Plaid's dollar amounts are converted to integer cents when deserializing, keeping Plaid's sign convention (positive = money out). Access tokens are `Secret`s. HTTP tests run against a `wiremock` server; service tests use a fake `PlaidApi`. The end-user ID Plaid needs (`client_user_id`) comes from the edge: Tauri commands pass a fixed local ID, and a server will pass the signed-in user.
- **Bank connections:** `bank_connections` holds one row per Plaid Item (a linked bank login), tagged with the Plaid environment it was made in, its status and sync cursor. `bank_accounts` holds its accounts (balances in cents) and cascades on delete. Access tokens never go in the database: they're `Secret`s under `SecretKey::PlaidAccessToken { connection_id }`, in a token `SecretStore` that `BankService` takes separately from its `PlaidCredentialSource` (the keyring on desktop; a server needs a writable store, since env vars can't hold per-user tokens). `connect_bank` exchanges Link's public token, fetches accounts, stores the token, then inserts the connection; if any step after the exchange fails it deletes the token and removes the Plaid Item. `disconnect_bank` removes the Plaid Item, then the token and the row. If Plaid is unreachable it fails so the user can retry; if the Item is already gone, or there are no keys for the connection's environment, it removes the bank locally and reports `removedFromPlaid`. The Settings page (`features/settings/BankConnections.tsx`) opens Plaid Link with `react-plaid-link` and lists connections. The browser stub can't create link tokens, so connecting needs the desktop app. A connection and its accounts are written in one database transaction. All SQL passed to sqlx must be `&'static str` (sqlx 0.9 rejects runtime-built SQL), so shared column lists use `macro_rules!` with `concat!`.
- **Rust tests are unit tests colocated at the bottom of the file they cover** (`#[cfg(test)] mod tests`, `#[tokio::test]`). Store tests call the store traits on `SqliteStore::open_in_memory()`; service tests run the service over an in-memory `SqliteStore`.
- **Generated types:** `src/gen/bindings.ts` is generated by Tauri Specta and committed; never edit it. `bindings.ts` also holds the Tauri `commands`, so only `src/services/tauri/*` may import values from it (everything else uses `import type`). Wire types (`FinanceTransaction`, `BudgetCategory`, `MonthlyPlan`, ...) come from there, not from hand-written TS. Hand-written TS types are only for UI state or client-computed data (`TransactionFilters`, `BudgetSummary`). Optional Rust fields serialize as absent, so TS sees `field?: T | null`.
- **Server state** is TanStack Query via `src/hooks/use-*.ts`, which wrap the services and export query-key factories (e.g. `transactionKeys`). Mutations invalidate by key prefix. The transaction `updateCategory` mutation in `use-transactions.ts` also does an optimistic update with rollback; category mutations also invalidate the transaction and budget caches because deleting a category clears it from transactions.
- **Client state:** Zustand only for transaction page filters (`features/transactions/transaction-store.ts`).
- **Domain logic** (types, money in integer cents, budget calculations) lives in `src/domain/`, separate from components.
- **UI:** feature folders under `src/features/{budget,transactions,settings}` and shared primitives in `src/components/ui`. Routing is TanStack Router with code-based routes in `src/router.tsx`; `App.tsx` is the root layout (sidebar + `<Outlet />`). `main.tsx` uses hash history under Tauri and browser history on the web. For confirmations, prefer a `ConfirmDialog` (`components/ui`) over swapping buttons in place. Editors that already open in a `Modal`, like Manage categories, generally work best with a single Save button and no extra confirmations.

## Conventions

- Prettier: 4-space indent, 120 column width.
- Avoid code comments unless absolutely necessary and substantive.
- Use blank lines to separate logical groups (imports, validation, building values, and so on) in both Rust and TypeScript, without overdoing it. Don't leave dense walls of code. The exception is Rust trait declarations: list method signatures with no blank lines between them.
- Run `mise run format` after changing code, and `mise run check` (ESLint plus Prettier) before finishing. For Rust also run `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets` (from `client/`) and `cargo test --manifest-path src-tauri/Cargo.toml`.
