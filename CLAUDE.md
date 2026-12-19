# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview

Kauri is a personal finance desktop app (category budgets and expense tracking): a Tauri shell with a React + TypeScript + Tailwind frontend. `todo.md` holds the feature list, roadmap, and open technical follow-ups. Check it before planning larger work.

## Engineering principles

- **Build for the long term, not quick fixes.** Choose the abstraction the feature will need as the app grows (web/server mode, more banks, more settings), not the shortest path to working today. When a change shows that the current design doesn't fit, fix the design instead of patching around it, and leave the code looking as if the feature had been planned from the start.
- **Keep the app web portable.** Kauri is a desktop app today, but every layer should be replaceable so it can also run as a web app. For example, the Tauri commands should be swappable for an axum HTTP API, SQLite for Postgres, and the keyring for a server-side secret store, without touching business rules or the UI. That's why services sit behind store traits, the UI talks only to service interfaces, and only the entry points (`main.tsx`, `lib.rs`), `commands/` and `services/tauri/` know about Tauri.
- **Don't stretch an abstraction to hold something it isn't.** Put things where they belong (non-secret config is not a secret, deployment config is not a user setting) even when an existing module would make it quicker.

## Development process

`main` is protected. Never commit or push to it.

Every change follows these steps, in order. Each "ask" is a stop: wait for the user's answer before going on.

1. **Change.** The user describes a change.
2. **Plan.** Propose a plan: what changes, where, and why. Don't write code yet.
3. **Plan approval.** The user approves the plan or asks for changes. Revise and propose again until it's approved.
4. **Implement.** Branch from an up-to-date `main` as `<type>/<one-or-two-words>` (e.g. `feat/transaction-import`) and implement the plan. Run the checks under Conventions, then run the tests with `mise run test` and fix any failure before going on.
5. **Overview.** After each implementation, including every return to step 4, give a concise, high-level overview of the change. For instance, discuss the major components added or changed, how they connect to each other and to the existing code, and any performance or security considerations (or say there are none). Additionally, include any tradeoffs, assumptions, or open questions regarding the changes.
6. **Implementation approval.** Ask the user to approve the implementation. If they ask for changes, go back to step 4.
7. **Review.** Spawn a fresh `general-purpose` subagent (not a fork, so it starts without this conversation's context) and have it run the `code-review` skill on the branch's changes against `main`, plus the `security-review` skill when the change touches secrets, Plaid, bank connections or Tauri commands, and report the findings back unchanged. Tell it to report only bugs that the branch's own changes introduce in the behavior they set out to add, and to leave out problems that were already there, rare edge cases outside the change's scope, and suggested improvements. Have it label each finding blocking (a likely bug in normal use, data loss, or a security issue) or non-blocking (an unlikely case or a minor effect), and report them grouped that way. Add non-blocking findings to `todo.md`. If there are blocking findings, report them, go back to step 4, and repeat steps 5 to 7.
8. **Commit.** Once the review is clean, ask the user before committing, so they can review the diff.
9. **Pull request.** Push and open a pull request into `main`. Title it like a commit message (`type: summary`). The description has `## Summary` (what and why) and `## Qualification` (what you tested and what you did not).
10. **Merge.** Ask the user to merge, and merge only when they say so, with `gh pr merge --squash`.

Push review fixes as new commits on the same branch. Never approve a pull request or bypass protection. During solo development, protection requires 0 approvals, because GitHub does not let authors approve their own pull requests. The user's go-ahead in chat is the approval.

## Commands

Toolchains (Node, Rust) are pinned in `mise.toml`. `mise run <task>` works from anywhere in the repo. The raw `npm`/`cargo` commands below are run from the repo root.

- `npm run tauri dev` (or `mise run start`): run the desktop app (Vite serves on fixed port 1420)
- `npm run dev`: frontend only in a browser
- `npm run build`: `tsc --noEmit` then `vite build` (this is the typecheck)
- `npm run lint` / `npm run format:check` (`mise run check` runs both) / `npm run format` (`mise run format` also runs `cargo fmt`)
- `mise run bindings`: regenerate `src/gen/bindings.ts` from Rust (also happens on every debug app start)
- `mise run test` (or `cargo test --manifest-path src-tauri/Cargo.toml`): Rust service and store tests (in-memory SQLite)
- `mise run wipe-db`: delete the local database (see the database notes under Backend)
- `npm run tauri build` (or `mise run build`): production desktop bundle

There are no frontend tests.

## Architecture

### Folder layout

- `src/`: the React app and Vite root (`index.html` is the entry, and the build goes to `dist/`)
- `src/features/`: one folder per page (`accounts`, `budget`, `transactions`, `settings`) with its components
- `src/components/ui/`: shared primitives (`Modal`, `ConfirmDialog`, `Toast`, `FilterDropdown`, ...)
- `src/contexts/`: the service interfaces and `ServiceProvider`
- `src/services/tauri/`: services that call Rust commands
- `src/services/stub/`: in-memory demo services for the browser
- `src/hooks/`: TanStack Query hooks, and `use-connect-bank.ts`, which runs the Plaid Link flow over them
- `src/domain/`: UI-independent logic (money, budget calculations, account helpers)
- `src/gen/`: TS bindings generated from Rust, never edited
- `src-tauri/`: the Tauri shell and all Rust code, in one crate
- `src-tauri/migrations/`: SQLite schema
- `src-tauri/src/commands/`: Tauri commands
- `src-tauri/src/models/`: wire and domain types
- `src-tauri/src/service/`: business rules
- `src-tauri/src/store/`: storage traits and the SQLite implementation
- `src-tauri/src/providers/`: the bank provider trait, and one folder per provider (`plaid/`) with its API client and its implementation
- `src-tauri/src/secrets/`: the secret store (OS keyring)
- `src-tauri/src/bin/`: the bindings exporter

### Frontend

**Tech:** React, TypeScript, Vite, Tailwind, TanStack Query (server state), TanStack Router (routing), Zustand (client state), lucide-react (icons), Inter (bundled through `@fontsource-variable/inter`) and react-plaid-link (Plaid Link). Node is pinned in `mise.toml`.

- **Service boundary:** the UI never touches data sources directly. `src/contexts/ServiceContext.ts` defines the `AccountService`, `TransactionService`, `BudgetService`, `PlaidSettingsService` and `BankService` interfaces, and `ServiceProvider` injects an implementation. Pages get them through `useServices()`. `main.tsx` picks `src/services/tauri/*` (calls Rust commands) when running inside Tauri and the in-memory `src/services/stub/*` (demo data, resets on reload) in a plain browser. New data operations must be added to the interface and both implementations. The browser stub can't create link tokens, so connecting a bank needs the desktop app.
- **Generated types:** `src/gen/bindings.ts` is generated by Tauri Specta and committed. Never edit it. It also holds the Tauri `commands`, so only `src/services/tauri/*` may import values from it (everything else uses `import type`). Wire types (`FinanceTransaction`, `BudgetCategory`, `MonthlyPlan`, ...) come from there, not from hand-written TS. Hand-written TS types are only for UI state or client-computed data (`TransactionFilters`, `BudgetSummary`). Optional Rust fields serialize as absent, so TS sees `field?: T | null`.
- **Server state** is TanStack Query via `src/hooks/use-*.ts`, which wrap the services and export query-key factories (e.g. `transactionKeys`). Mutations invalidate by key prefix. The transaction `classify` mutation in `use-transactions.ts` also does an optimistic update with rollback. Category mutations also invalidate the transaction and budget caches because deleting a category clears it from transactions. The bank `sync` mutation in `use-banks.ts` invalidates the bank, account, transaction and budget caches.
- **Client state:** the transaction page filters are kept in a Zustand store (`features/transactions/transaction-store.ts`).
- **Domain logic** (money in integer cents, budget calculations, account helpers) lives in `src/domain/`, separate from components.
- **Routing:** TanStack Router with code-based routes in `src/router.tsx`, and `App.tsx` is the root layout (sidebar + `<Outlet />`). `main.tsx` uses hash history under Tauri and browser history on the web.
- **Theme:** colors, fonts and animations are tokens in the `@theme` block of `globals.css`, a warm light palette (`canvas`, `surface`, `raised`, `overlay`, `line`, `tint`, `fg`, `accent`, `positive`, `negative`, `warning`, and the `-soft` tints for selected and notice backgrounds). Components use only those, never raw palette colors. Text has two tones: `fg` for primary text (names, titles, amounts, every value in a table, list or menu, and button labels) and `fg-muted` for secondary text (descriptions, field labels, column headers, date headings and the detail line under a name). `fg-subtle` is only for icons and placeholders, never text. Money in is shown in `positive`, money out in `negative`, and transfers stay neutral. Amounts go through `Money`, in one color with tabular digits.
- **UI conventions:** each page renders in `Page` (title, description, actions). Build screens from `components/ui` (`Button`, `IconButton`, `Card`, `StatCard`, `Badge`, `Alert`, `EmptyState`, `Skeleton`, `Money`, `FlowIcon` (the money in, money out or transfer icon), `SegmentedControl`, `MonthSwitcher`, `Modal` with `ModalFooter` for its buttons). `Modal` and `Toast` render in a portal on `document.body`, like `DropdownPopover`. Loading states use `Skeleton` shapes, not text. For confirmations, prefer a `ConfirmDialog` over swapping buttons in place, and show success notices in a `Toast`. Avoid popups on popups: editors that already open in a `Modal`, like Manage categories (where categories are added, renamed and removed), use a single Save button and no extra confirmations. Use the reusable components in `components/ui` wherever possible, and add to them rather than building one-off versions. Lists the user picks rows from (`BankAccountPicker`, `TransferLinkDialog`) use `SelectionList` and `SelectionRow`, which give every row the same height, select a row from a click anywhere on it and highlight selected rows in green.
- **Accounts page:** linked accounts are grouped by bank (`BankGroup`), with each bank's actions in its group (Manage, Disconnect). Linked accounts can be edited but not deleted there. Manual and unlinked accounts are listed under Manual, where they can be deleted. Add account offers Manual or, once Plaid credentials are set, Plaid: `hooks/use-connect-bank.ts` opens Plaid Link, then `BankAccountPicker` lists the bank's accounts (name, account number, type suggested from `BankAccountKind` in `domain/accounts.ts`) to add as a new account, link to an existing unlinked account, or skip. The type isn't chosen there: a new account takes the suggested type, a linked existing account keeps its own, and Edit changes it later. Manage opens the same picker later, showing each account as it is: unticking a linked one unlinks it on Save, and ticking an unlinked one adds it as a new account or links it to any unlinked account. Loan and investment accounts are left out of the list without any note saying so. A connected account is named exactly as the provider names it and can't be renamed (only its type can change), and the account number (the provider's mask) is shown in its own column, never in the name. Saving choices that add accounts starts a sync. Settings holds only the Plaid credentials.
- **Transactions page:** transactions are grouped by day, with each day in its own card under its date. Each row's category menu only chooses a value (Uncategorized, Transfer or a category), never an action. A transfer shows a `TransferLinkChip` beside it: Link, which opens `TransferLinkDialog` to pick from the transfer candidates, or the other side's account with an × to unlink. Transfers show a neutral icon and amount.

### Backend

**Tech:** Tauri and Rust (pinned in `mise.toml`), tokio, sqlx with SQLite, serde, Specta and tauri-specta (TS bindings), async-trait, reqwest with rustls (Plaid), keyring-core with each OS's native credential store, uuid, chrono and futures-util (running bank syncs in parallel). Tests use tokio and wiremock.

Rust owns the data, in layers:

- Keep `src-tauri/src` top level to `lib.rs`, `main.rs`, `error.rs`, `bin/` and the module folders.
- `models/` holds the serde + `specta::Type` types, and `error.rs` holds `AppError`.
- `store/mod.rs` defines one storage trait per domain (`AccountStore`, `CategoryStore`, `PlanStore`, `TransactionStore`, `SettingsStore`, `BankConnectionStore`), with plain storage and no rules. `store/sqlite/` is the sqlx impl: `SqliteStore` in `mod.rs` owns the pool and migrations, and `accounts.rs`, `bank_connections.rs`, `categories.rs`, `plans.rs`, `settings.rs` and `transactions.rs` each hold that domain's trait impl, SQL, row mappers and tests.
- `service/` holds all business rules, validation and ID generation as small services that take `Arc<dyn …Store>` for only the domains they need (traits use `async-trait` so they are object-safe): `AccountService` (accounts), `BudgetService` (categories, plans), `TransactionService`, `PlaidSettingsService` (Plaid credentials and settings, in `providers/plaid/`) and `BankService` (link tokens, bank connections and syncing), mirroring the TS service interfaces. Keep rules in `service/`, never in a store implementation.
- `commands/` are thin `#[tauri::command] #[specta::specta]` wrappers over those services, registered in `lib.rs`. The JS safe-integer cap on money is enforced here, at the Tauri edge, not in services.
- **Errors:** stores and services both return `AppError` (`AppError::new` for user-facing messages, `AppError::internal` for unexpected failures). Services check existence and uniqueness rules before writing so they can give a clear message, and the database's constraints back those checks up.

The data model:

- Money is integer cents (`i64`, exported to TS as `number`).
- Categories are user-defined and never seeded. Each is an expense or income category (names are unique per kind), and both kinds are planned per month the same way. A month's plan is saved only when an amount is changed, and a month with no planned amounts can copy the nonzero amounts of the latest earlier month that has any, in one step.
- Every transaction belongs to a user-created account (deleting an account deletes its transactions). Transactions have no type: the amount is signed (money in positive, money out negative, never zero) and any transaction can take any category.
- A transaction is classified as uncategorized, a category or a transfer (`TransactionClassification`, used by `NewTransaction` and `classify_transaction`). A transfer has no category. It can be linked to its other side, a transaction in another account with exactly the opposite amount, which is then a transfer too and loses its category. Each side points at the other, and a transfer with no other side (a one sided transfer, such as a card payment from an account Kauri doesn't track) is also valid. Unlinking, choosing a category for either side, or deleting either side leaves the other as a one sided transfer. The link picker lists the unlinked transactions in other accounts with the opposite amount, closest date first, up to 20.
- The budget leaves transfers out. It counts any other transaction by its category's kind (income categories add the amount to income, and expense categories add `-amount` to spending, so a refund is a positive amount that nets out its category), and an uncategorized one by its sign.
- Kauri doesn't track account balances, only transactions, so balances aren't stored or shown.
- Because provider names repeat, account names aren't unique in the database: `AccountService` only stops a manual create or rename from taking a name any account already has.

The database is SQLite, accessed through sqlx:

- Migrations live in `src-tauri/migrations/` and run with `sqlx::migrate!`, and `kauri.db` lives in the app data dir.
- Tables (IDs are UUID text, money is integer cents, months are `YYYY-MM`):
    - `categories`: user-defined budget categories, each `expense` or `income`. Names are unique per kind, case-insensitively.
    - `category_plans`: the planned amount per category per month (`month`, `category_id`), deleted with its category.
    - `accounts`: Kauri accounts (name and type: checking, savings, credit card, cash, other) that every transaction belongs to, manual or fed by a bank account.
    - `transactions`: signed amounts (never zero) with date, description, optional merchant, `posted`/`pending` status, optional category (cleared when the category is deleted), `transfer` (never with a category), `transfer_counterpart_id` for a linked transfer (the other side, unique, cleared when the other side is deleted), optional `category_hint`, `source` (`manual`, `plaid`, `demo`), account (deleted with its account), and for imported or matched transactions the `bank_account_id` that fed it (cleared when the bank account is removed) and the provider's `external_id`, unique per bank account, and `matched`, set while a transaction the user already had is linked to a bank transaction.
    - `settings`: non-secret user preferences as key/value text, keyed by `SettingKey` (today only the Plaid environment).
    - `bank_connections`: one row per linked bank login (see bank connections below).
    - `bank_accounts`: the accounts each connection reports, and which Kauri account each one feeds (see bank connections below).
- Until the first release, schema changes are edited into `migrations/001_initial.sql` instead of adding new migration files, and the local database is deleted with `mise run wipe-db` so it is recreated (it removes `kauri.db` and its `-wal`/`-shm` files from the app data dir, so check the app isn't running first).
- All SQL passed to sqlx must be `&'static str` (sqlx rejects runtime-built SQL), so shared column lists use `macro_rules!` with `concat!`.

Secrets and user settings are kept apart:

- Secret values only go in `secrets/` (`SecretStore` with typed `SecretKey`s): `KeyringSecretStore` (the OS credential store).
- Non-secret user preferences go in `SettingsStore` (SQLite `settings` table, typed `SettingKey`s, string values parsed by the owning service).
- Kauri is bring-your-own-keys for now: the user enters their Plaid credentials and environment in Settings. `PlaidCredentialSource` reads the keys from a `SecretStore` and the environment from the `SettingsStore`, and `PlaidSettingsService` (saving, reading and clearing the credentials) and `PlaidProvider` share one `Arc<PlaidCredentialSource>`, which resolves the current Plaid credentials.
- Secrets never cross IPC back to the UI. The Plaid client ID is an identifier, not a secret, so Settings shows it in full.

`providers/mod.rs` defines `BankProviderAdapter`, the trait every bank provider implements, and the neutral types it reports (`LinkedBank` and its `ReportedBankAccount`s when a bank is linked, `BankChanges` when it syncs, and `BankSyncError`). Its methods are `kind`, `start_link` (returns a `BankLinkStart` for the UI to open the provider's sign-in), `complete_link` (takes the `BankLinkResult` the sign-in returned), `discard` (undoes a link whose save failed), `fetch_changes` and `remove`. `BankService` takes a list of providers and picks one by `BankProviderKind`, so only the provider's own folder knows about it. `BankLinkStart` and `BankLinkResult` have one variant per provider. The UI still assumes Plaid, so the Plaid commands wrap them at the edge.

`providers/plaid/` holds everything Plaid: `PlaidProvider` in `adapter.rs`, the `PlaidApi` trait with its errors, `PlaidCredentials` and the Plaid request and response types in `api.rs`, `HttpPlaidClient` in `http.rs`, the `/transactions/sync` paging in `sync.rs`, `PlaidCredentialSource` in `credentials.rs`, `PlaidSettingsService` in `settings.rs`, and the shared error translation and country codes in `mod.rs`. Within it:

- Kauri only reads from Plaid. Every `PlaidApi` call and every link product (`PlaidProduct`) reads data, except the calls that manage the connection itself: creating link tokens, exchanging the public token and removing an Item. Never add a call or product that moves money or exposes what's needed to move it, such as Auth, Transfer or Payment Initiation.
- `PlaidApi` has one method per Plaid call, each taking `&PlaidCredentials` because the user's keys can change at runtime. `HttpPlaidClient` uses reqwest with rustls, sends credentials as `PLAID-CLIENT-ID`/`PLAID-SECRET` headers and pins `Plaid-Version`. Neither has business rules.
- `PlaidProvider` and `PlaidSettingsService` own product choices (link products, country codes, history days) and translate `PlaidError` into user-facing `AppError`s.
- Plaid's dollar amounts are converted to integer cents when deserializing, keeping Plaid's sign convention (positive = money out).
- Access tokens are `Secret`s.
- The end-user ID Plaid needs (`client_user_id`) comes from the edge: Tauri commands pass a fixed local ID.

Bank connections treat each linking service as a provider, and only the code that talks to one knows about it:

- **Tables:** `bank_connections` holds one row per linked bank login, with its `provider` (`BankProvider`, only Plaid today, which carries its environment in `plaid_environment`), the provider's `external_id` (the Plaid Item ID), its status and sync cursor. `bank_accounts` holds its accounts as the provider reports them, under their `external_id`, with a neutral `BankAccountKind` (checking, savings, credit card, loan, investment, other) that the provider's adapter derives, and cascades on delete. `bank_accounts.account_id` points at the Kauri account it feeds (unique, `ON DELETE SET NULL`), and `import_from` is the first date that link imports.
- **Services:** `service/banks.rs` is the provider-neutral `BankService` (listing, connecting, choosing accounts, syncing, disconnecting), which calls each connection's provider through `BankProviderAdapter`, and `service/sync.rs` holds the provider-neutral import rules. `PlaidProvider` is the only bank code that calls `PlaidApi`, maps Plaid's types to `BankAccountKind`, and owns the access tokens, and `providers/plaid/sync.rs` pages through `/transactions/sync` and translates Plaid's transactions into `BankChanges`. `BankService` holds one lock across choosing accounts, syncing and disconnecting, so they never interleave.
- **Access tokens** never go in the database: they're `Secret`s under `SecretKey::PlaidAccessToken { connection_id }`, in a token `SecretStore` that `PlaidProvider` takes separately from its `PlaidCredentialSource` (the keyring on desktop).
- **Connecting:** `create_plaid_link_token` asks the Plaid provider for a `BankLinkStart` (a Plaid Link token). `connect_plaid_bank` hands Link's result to the provider as a `BankLinkResult`, which for Plaid exchanges Link's public token, fetches accounts and stores the token, and `BankService` then builds the connection (IDs, status, timestamps, trimmed institution names) and inserts it with every account and no Kauri accounts. If any Plaid step after the exchange fails, the Plaid Item is removed, and if the insert fails the provider's `discard` removes the Item and the token.
- **Choosing accounts:** `update_bank_accounts` applies `BankAccountChanges`: accounts to unlink, and choices to add (`BankAccountChoice`, whose `BankAccountTarget` is a new account or an existing unlinked one, e.g. tracked by hand or left from an earlier connection, so its history continues) by clearing or setting `bank_accounts.account_id` and creating or updating Kauri accounts, all in one database transaction. Unlinking keeps the Kauri account and its transactions as an unlinked account. Any unlinked account can be linked to any bank account, for example when a replaced card shows up as a new bank account. A bank account can't be removed and added in the same change. `BankService` makes these decisions and passes the store plain column values in a `BankLinkUpdate`. The store writes each link only if it still holds the value the service read, so overlapping saves fail instead of overwriting each other. Either way the Kauri account takes the provider's name. Loan and investment accounts can't become Kauri accounts. Skipped and unlinked accounts stay in `bank_accounts` with no `account_id` and can be added later. Linking sets `import_from`: 90 days before today for an account with no transactions, otherwise 7 days before its newest transaction dated today or earlier (future-dated ones are ignored), so the overlap stays small and matching cleans it up. Unlinking clears it. A change that links an account also clears the connection's sync cursor, so the next sync starts over and backfills the new link's window, while rows already imported are found by `external_id` and stay as they are.
- **Syncing:** `sync_banks` syncs every connection in parallel from its saved cursor and reports counts plus a failure per bank that couldn't sync (`BankSyncResult`). One bank failing doesn't stop the others. The provider's changes are applied only to bank accounts that feed a Kauri account, and new transactions dated before `import_from` are skipped. Imported transactions are uncategorized (provider categories aren't stored), and an update keeps the category, the transfer mark and the transfer link. Before planning, the service loads the connection's imported rows and each linked account's match candidates once, so planning runs in memory with no query per transaction. Imported rows are found by bank account and `external_id`, and a row in an account the bank account no longer feeds is left alone as that account's history. An update to a zero amount deletes an imported row, and changes with an invalid date are skipped. A posted transaction whose `pending_external_id` matches an imported pending one replaces it in place. A new bank transaction that isn't imported yet is matched to a transaction in the same account that this bank account didn't import (entered by hand or left from an earlier link) with the same amount, dated at most 3 days apart, the closest date winning and then the lower ID, each used once. A matched row is flagged `matched` and stays the user's own: it keeps its source, date, description, merchant, amount, status and category, and only takes the bank account and the provider's `external_id`, which later changes from the bank can move (a pending one becoming posted). If the bank removes it or sets its amount to zero, only the link is cleared, so it goes back to being a plain transaction of that account. A sync that starts with no cursor also treats a linked account's rows that the bank no longer reports, dated on or after the oldest date it reported for that account, as removed. After the removals, a new bank transaction is matched again, by the same amount and date rule, to a row this sync removed or unlinked in the same account, which keeps that row and its category instead of adding a new one. An update that changes no field is dropped, and `BankSyncResult` counts what was added, updated, matched and removed. Added, modified and removed changes are applied in one database transaction (rows taking a new `external_id` release their old one first) with the new cursor, which is written only if it is still the cursor the service read, along with the connection status the service chose. Plaid restarts paging from the saved cursor when the data changes mid sync, and a bank that needs sign in is marked `reconnect_required`.
- **Disconnecting:** `disconnect_bank` removes the bank at its provider, then the token and the row. If the provider is unreachable it fails so the user can retry. If the Item is already gone, or there are no keys for the connection's environment, it removes the bank locally and reports `removedFromProvider`. Disconnecting keeps the bank's Kauri accounts and their transactions as unlinked accounts, and deleting a Kauri account only clears `account_id`.

Rust tests are unit tests colocated at the bottom of the file they cover (`#[cfg(test)] mod tests`, `#[tokio::test]`). Store tests call the store traits on `SqliteStore::open_in_memory()`, and service tests run the service over an in-memory `SqliteStore`. Plaid HTTP tests run against a `wiremock` server, and service and provider tests use a fake `PlaidApi`, with the `BankService` tests running over `PlaidProvider`.

## Conventions

- Avoid code comments unless they're needed to clarify behavior.
- Keep Rust `mod.rs` files short: module declarations, re-exports, trait declarations, plain data types and small shared helpers. A sizeable implementation or its tests go in their own file in that folder, re-exported from `mod.rs` with `pub use`. Only make a folder when a module needs several files, and otherwise keep it as a single file next to its siblings (like `service/banks.rs` and `service/sync.rs`).
- Use blank lines to separate logical groups (imports, validation, building values, and so on) in both Rust and TypeScript. Don't leave dense walls of code. The exception is Rust trait declarations: list method signatures with no blank lines between them.
- Run `mise run format` after changing code, and `mise run check` (ESLint plus Prettier) before finishing. For Rust also run `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets` and `cargo test --manifest-path src-tauri/Cargo.toml`.
