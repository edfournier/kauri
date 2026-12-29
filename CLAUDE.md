# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

- Kauri is a personal finance desktop app (category budgets and expense tracking): a Tauri shell with a React + TypeScript + Tailwind frontend.
- `todo.md` holds the feature list, roadmap, and open technical follow-ups. Check it before planning larger work.

## Workflow and Guidelines

### Engineering Principles

- **Build for the long term, not quick fixes.** Choose the abstraction the feature will need as the app grows (web/server mode, more banks, more settings), not the shortest path to working today. When a change shows that the current design doesn't fit, fix the design instead of patching around it, and leave the code looking as if the feature had been planned from the start.
- **Keep the app web portable.** Kauri is a desktop app today, but every layer should be replaceable so it can also run as a web app.
    - For example, the Tauri commands should be swappable for an axum HTTP API, SQLite for Postgres, and the keyring for a server-side secret store, without touching business rules or the UI.
    - That's why services sit behind store traits, the UI talks only to service interfaces, and only the entry points (`main.tsx`, `lib.rs`), `commands/` and `services/tauri/` know about Tauri.
- **Don't stretch an abstraction to hold something it isn't.** Put things where they belong (non-secret config is not a secret, deployment config is not a user setting) even when an existing module would make it quicker.

### Development Process

- `main` is protected. Never commit or push to it.
- Every change follows these steps, in order. Each "ask" is a stop: wait for the user's answer before going on.

1. **Change.** The user describes a change.
2. **Plan.** Propose a plan: what changes, where, and why. Don't write code yet.
3. **Plan approval.** The user approves the plan or asks for changes. Revise and propose again until it's approved.
4. **Implement.**
    - Branch from an up-to-date `main` as `<type>/<one-or-two-words>` (e.g. `feat/transaction-import`) and implement the plan.
    - Run the checks under Code Conventions, then run the tests with `mise run test` and fix any failure before going on.
5. **Overview.** After each implementation, including every return to step 4, give a concise, high-level overview of the change.
    - Cover the major components added or changed, and how they connect to each other and to the existing code.
    - Note any performance or security considerations, or say there are none.
    - Include any tradeoffs, assumptions, or open questions.
6. **Implementation approval.** Ask the user to approve the implementation. If they ask for changes, go back to step 4.
7. **Review.** Spawn a fresh `general-purpose` subagent (not a fork, so it starts without this conversation's context) to review the branch's changes against `main`.
    - It runs the `code-review` skill, plus the `security-review` skill when the change touches secrets, Plaid, bank connections or Tauri commands, and reports the findings back unchanged.
    - It reports only bugs that the branch's own changes introduce in the behavior they set out to add, and leaves out problems that were already there.
    - It labels each finding blocking (a likely bug in normal use, data loss, or a security issue) or non-blocking (an unlikely case or a minor effect), and reports them grouped that way.
    - Add non-blocking findings to `todo.md`.
    - If there are blocking findings, report them, go back to step 4, and repeat steps 5 to 7.
8. **Commit.** Once the review is clean, ask the user before committing, so they can review the diff.
9. **Pull request.** Push and open a pull request into `main`.
    - Title it like a commit message (`type: summary`).
    - The description has `## Summary` (what and why) and `## Qualification` (what you tested and what you did not).
10. **Merge.** Ask the user to merge, and merge only when they say so, with `gh pr merge --squash`.

### Pull Requests

- Push review fixes as new commits on the same branch.
- Never approve a pull request or bypass protection.
- During solo development, protection requires 0 approvals, because GitHub does not let authors approve their own pull requests. The user's go-ahead in chat is the approval.

### Commands

- Toolchains (Node, Rust) are pinned in `mise.toml`. `mise run <task>` works from anywhere in the repo.
- The raw `npm`/`cargo` commands below are run from the repo root.
- `npm run tauri dev` (or `mise run start`): run the desktop app (Vite serves on fixed port 1420)
- `npm run dev`: frontend only in a browser
- `npm run build`: `tsc --noEmit` then `vite build` (this is the typecheck)
- `npm run lint` / `npm run format:check` (`mise run check` runs both) / `npm run format` (`mise run format` also runs `cargo fmt`)
- `mise run bindings`: regenerate `src/gen/bindings.ts` from Rust (also happens on every debug app start)
- `mise run test` (or `cargo test --manifest-path src-tauri/Cargo.toml`): Rust service and store tests (in-memory SQLite)
- `npm run tauri build` (or `mise run build`): production desktop bundle

### Code Conventions

- Avoid code comments unless they're needed to clarify behavior.
- Use blank lines to separate logical groups (imports, validation, building values, and so on) in both Rust and TypeScript. Don't leave dense walls of code. The exception is Rust trait declarations: list method signatures with no blank lines between them.
- Keep Rust `mod.rs` files short: module declarations, re-exports, trait declarations, plain data types and small shared helpers.
    - A sizeable implementation or its tests go in their own file in that folder, re-exported from `mod.rs` with `pub use`.
    - Only make a folder when a module needs several files. Otherwise keep it as a single file next to its siblings (like `service/banks.rs` and `service/sync.rs`).
- Run `mise run format` after changing code, and `mise run check` (ESLint plus Prettier) before finishing. For Rust also run `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets` and `cargo test --manifest-path src-tauri/Cargo.toml`.

### UI Theme

- Colors, fonts and animations are tokens in the `@theme` block of `globals.css`, a warm light palette: `canvas`, `surface`, `raised`, `overlay`, `line`, `tint`, `fg`, `accent`, `positive`, `negative`, `warning`, and the `-soft` tints for selected and notice backgrounds.
- Components use only those tokens, never raw palette colors.
- Text has two tones.
    - `fg` for primary text: names, titles, amounts, every value in a table, list or menu, and button labels.
    - `fg-muted` for secondary text: descriptions, field labels, column headers, date headings and the detail line under a name.
- `fg-subtle` is only for icons and placeholders, never text.
- Money in is shown in `positive`, money out in `negative`, and transfers stay neutral.
- Amounts go through `Money`, in one color with tabular digits.

### UI Components

- Each page renders in `Page` (title, description, actions).
- Build screens from `components/ui`: `Button`, `IconButton`, `Card`, `StatCard`, `Badge`, `Alert`, `EmptyState`, `LoadError`, `Skeleton`, `Money`, `FlowIcon` (the money in, money out or transfer icon), `SegmentedControl`, `MonthSwitcher`, and `Modal` with `ModalFooter` for its buttons.
- Use the reusable components in `components/ui` wherever possible, and add to them rather than building one-off versions.
- `Modal` and the `Toaster` render in a portal on `document.body`, like `DropdownPopover`.
- Loading states use `Skeleton` shapes, not text.
- Lists the user picks rows from (`BankAccountPicker`, `TransferLinkDialog`) use `SelectionList` and `SelectionRow`. Every row has the same height, a click anywhere on a row selects it, and selected rows are highlighted in green.

### UI Dialogs and Notices

- For confirmations, prefer a `ConfirmDialog` over swapping buttons in place.
- Errors and notices show as toasts in the bottom right, above everything else, never as boxes inside a page or dialog.
    - Call `notify.success`, `notify.info` or `notify.error` from `hooks/use-notices.ts`. The `Toaster` in `App.tsx` stacks up to three, and a repeated message restarts its timer.
    - Failed queries and mutations become error toasts on their own, through the `QueryClient`'s caches in `query-client.ts`. A mutation can set `meta.errorPrefix` to lead its message (the bank sync uses "Couldn't sync").
    - A dialog whose save fails stays open, so the user can retry while the toast explains why.
- A page whose data fails to load shows `LoadError` in place of its content, with Try again, never its empty state. `failedLoad` in `components/ui/failed-load.ts` picks out the page's failed queries, and actions that need the missing data are disabled.
- Form validation and similar notes about what's on screen stay inline, in an `Alert` (an empty list's note uses the `info` tone).
- Avoid popups on popups: editors that already open in a `Modal`, like Manage categories, use a single Save button and no extra confirmations.

## Repo Organization

- `src/`: the React app and Vite root (`index.html` is the entry, and the build goes to `dist/`)
    - `features/`: one folder per page (`accounts`, `budget`, `transactions`, `settings`) with its components
    - `assets/`: `logo.svg`, the one source for the logo in the UI and the app icons
        - After changing it, run `npm run tauri icon src/assets/logo.svg` and keep only `icon.png`, `icon.icns` and `icon.ico` in `src-tauri/icons/`.
    - `components/ui/`: shared primitives (`Modal`, `ConfirmDialog`, `Toaster`, `FilterDropdown`, ...)
    - `contexts/`: the service interfaces and `ServiceProvider`
    - `services/tauri/`: services that call Rust commands
    - `services/stub/`: in-memory demo services for the browser
    - `hooks/`: TanStack Query hooks, `use-connect-bank.ts`, which runs a bank sign-in from start to finish, and `use-notices.ts`, the toast store
    - `domain/`: UI-independent logic (money, budget calculations, account helpers)
    - `gen/`: TS bindings generated from Rust, committed and never edited
- `src-tauri/`: the Tauri shell and all Rust code, in one crate
    - `migrations/`: the SQLite schema, one numbered file per change
    - `src/`: only `lib.rs`, `main.rs`, `error.rs`, `bin/` and the module folders at its top level
        - `commands/`: Tauri commands
        - `models/`: wire and domain types
        - `service/`: business rules
        - `store/`: storage traits and the SQLite implementation
        - `providers/`: the bank provider trait, and one folder per provider (`plaid/`) with its API client and its implementation
        - `secrets/`: the secret store (OS keyring)
        - `settings/`: `SettingStorage` and the `SettingRules` trait that owning modules implement
        - `bin/`: the bindings exporter
- Rust tests are unit tests colocated at the bottom of the file they cover (`#[cfg(test)] mod tests`, `#[tokio::test]`).
- There are no frontend tests.

## Tech and Architecture

### Stack

- **Frontend:** React, TypeScript, Vite, Tailwind, TanStack Query (server state), TanStack Router (routing), Zustand (client state), lucide-react (icons), and Inter (bundled through `@fontsource-variable/inter`).
- **Backend:** Tauri and Rust, tokio, sqlx with SQLite, serde, Specta and tauri-specta (TS bindings), async-trait, reqwest with rustls (Plaid), keyring-core with each OS's native credential store, uuid, chrono, open (opening the user's browser) and futures-util (running bank syncs in parallel).
- **Tests:** tokio and wiremock.
- Node and Rust are pinned in `mise.toml`.

### Frontend Services

- The UI never touches data sources directly.
- `src/contexts/ServiceContext.ts` defines the `AccountService`, `TransactionService`, `BudgetService`, `SettingsService` and `BankService` interfaces, and `ServiceProvider` injects an implementation. Pages get them through `useServices()`.
- `main.tsx` picks `src/services/tauri/*` (calls Rust commands) when running inside Tauri, and the in-memory `src/services/stub/*` (demo data, resets on reload) in a plain browser.
- New data operations must be added to the interface and both implementations.
- The browser stub opens no sign-in page. A demo bank connects after a few seconds.

### Generated Types

- `src/gen/bindings.ts` is generated by Tauri Specta and committed. Never edit it.
- It also holds the Tauri `commands`, so only `src/services/tauri/*` may import values from it. Everything else uses `import type`.
- Wire types (`FinanceTransaction`, `BudgetCategory`, `MonthlyPlan`, ...) come from there, not from hand-written TS.
- Hand-written TS types are only for UI state or client-computed data (`TransactionFilters`, `BudgetSummary`).
- Optional Rust fields serialize as absent, so TS sees `field?: T | null`.

### Frontend State and Logic

- Server state is TanStack Query via `src/hooks/use-*.ts`, which wrap the services and export query-key factories (e.g. `transactionKeys`).
- Mutations invalidate by key prefix, and some invalidate more.
    - Category mutations also invalidate the transaction and budget caches, because deleting a category clears it from transactions.
    - The bank `sync` mutation in `use-banks.ts` invalidates the bank, account, transaction and budget caches, and shows its result as a toast itself, so it still shows after the user leaves the page.
- The transaction `classify` mutation in `use-transactions.ts` also does an optimistic update with rollback.
- Client state lives in Zustand stores: the transaction page filters (`features/transactions/transaction-store.ts`) and the toasts (`hooks/use-notices.ts`).
- Domain logic (money in integer cents, budget calculations, account helpers) lives in `src/domain/`, separate from components.
- Routing is TanStack Router with code-based routes in `src/router.tsx`, and `App.tsx` is the root layout (sidebar + `<Outlet />`).
- `main.tsx` uses hash history under Tauri and browser history on the web.

### Backend Layers

- Rust owns the data, in layers.
- `models/`: the serde + `specta::Type` types.
- `store/`: plain storage, with no rules.
    - `store/mod.rs` defines one storage trait per domain: `AccountStore`, `CategoryStore`, `PlanStore`, `TransactionStore`, `SettingsStore` and `BankConnectionStore`.
    - `BankConnectionStore::begin_bank_sync` opens a `BankSyncTransaction`, which holds the reads and the write a bank sync makes in one database transaction. It's committed with `commit`, and dropping it rolls back. The SQLite store opens it with `BEGIN IMMEDIATE` (`store/sqlite/bank_sync.rs`).
    - `store/sqlite/` is the sqlx impl. `SqliteStore` in `mod.rs` owns the pool, and `migrations.rs` runs the migrations.
    - `accounts.rs`, `bank_connections.rs`, `categories.rs`, `plans.rs`, `settings.rs` and `transactions.rs` each hold that domain's trait impl, SQL, row mappers and tests.
- `service/`: all business rules, validation and ID generation.
    - Small services that take `Arc<dyn …Store>` for only the domains they need (traits use `async-trait` so they are object-safe).
    - `AccountService` (accounts), `BudgetService` (categories, plans), `TransactionService`, `SettingsService` (reading and changing settings) and `BankService` (bank sign-ins, connections and syncing), mirroring the TS service interfaces.
    - Keep rules in `service/`, never in a store implementation.
- `commands/`: thin `#[tauri::command] #[specta::specta]` wrappers over those services, registered in `lib.rs`.
    - The JS safe-integer cap on money is enforced here, at the Tauri edge, not in services.

### Errors

- `error.rs` holds `AppError`, which stores and services both return.
- `AppError::new` is for user-facing messages, and `AppError::internal` for unexpected failures.
- Services check existence and uniqueness rules before writing so they can give a clear message, and the database's constraints back those checks up.

### Database

- SQLite, accessed through sqlx. `kauri.db` lives in the app data dir.
- IDs are UUID text, money is integer cents (`i64`, exported to TS as `number`), and months are `YYYY-MM`.
- SQL follows one standard across the store.
    - Every query is one complete, plain SQL string. Never build SQL with macros, `concat!`, `format!` or a query builder. Short queries go inline, and long or reused ones are a named `const` in the same file.
    - Joins or derived values that several queries share go in a view, which queries read with `SELECT *` or the columns they need. Queries on plain tables write their columns out, even when two of them repeat the list.
    - Rows with several columns map to a named `#[derive(FromRow)]` struct that is private to its store file, then convert to the domain type. Never use tuples.
    - Values are always bound, never put into the SQL text.
- `account_view`: each account with its bank link (connection, institution name and account number).
- `transaction_view`: each transaction with the other side's account for a linked transfer, and its `ownership`, which is defined only here (see Transactions).
- `categories`: user-defined budget categories, each `expense` or `income`. Names are unique per kind, case-insensitively.
- `category_plans`: the planned amount per category per month (`month`, `category_id`), deleted with its category.
- `accounts`: Kauri accounts (name and type: checking, savings, credit card, cash, other) that every transaction belongs to, manual or fed by a bank account.
- `transactions`: one row per transaction.
    - a signed amount (never zero), date, description, optional merchant, and `posted`/`pending` status
    - an optional category, cleared when the category is deleted
    - `transfer` (never with a category), and `transfer_counterpart_id` for a linked transfer: the other side, unique, cleared when the other side is deleted
    - an optional `category_hint`
    - `source`: `manual`, `plaid` or `demo`
    - its account, and the row is deleted with its account
    - for imported or matched transactions, the `bank_account_id` that fed it (cleared when the bank account is removed) and the provider's `external_id`, unique per bank account
    - `matched`, set while a transaction the user already had is linked to a bank transaction
- `settings`: the values of settings that aren't secret, as key/value text keyed by the `SettingId`'s name (today the Plaid environment and client ID).
- `bank_connections`: one row per linked bank login, with its `provider` (`BankProvider`, only Plaid today, which carries its environment in `plaid_environment`), the provider's `external_id` (the Plaid Item ID), its status and sync cursor.
- `bank_accounts`: the accounts each connection reports, deleted with their connection.
    - each one as the provider reports it, under its `external_id`, with a neutral `BankAccountKind` (checking, savings, credit card, loan, investment, other) that the provider's adapter derives
    - `account_id`: the Kauri account it feeds (unique, `ON DELETE SET NULL`)
    - `import_from`: the first date that link imports

### Migrations

- Migrations live in `src-tauri/migrations/`, are embedded with `sqlx::migrate!` and run when the store opens at startup (`store/sqlite/migrations.rs`).
- **Never wipe the database or the secrets in the keyring**, and never ask the user to as part of a change. They hold real data and the access tokens of connected banks.
    - Losing an access token loses its bank connection for good: the Plaid Item stays active, but Kauri can't sync or remove it. Connecting the bank again uses another of the few connections a Plaid Trial plan allows, and removing an Item doesn't give one back.
    - The database and the keyring belong together. A connection's token is stored under its ID in the database, so losing either one loses the connection.
- Every schema change is a new numbered migration file (`002_add_notes.sql`, ...) that keeps the existing data. Never edit a migration that is on `main`, including `001_initial.sql`: sqlx stores each applied migration's checksum and refuses to start on a database where one has changed.
- The same goes for secrets: a change to how they are named or stored must move the saved ones.
- Pending migrations run together in one transaction with foreign keys off. `PRAGMA foreign_key_check` must find no broken reference before it commits, and any failure rolls them all back, so a failed launch leaves the database as it was.
    - That lets a migration change a column the way SQLite requires, by rebuilding the table: create the new table, copy the rows, drop the old one, rename the new one.
    - Drop the views that read the table first, and create them again after the rename.
    - With foreign keys on, dropping the old table would run its `ON DELETE` actions and delete or clear the rows that point at it.
- Since they share that transaction, a migration can't run statements SQLite refuses inside one, such as `VACUUM`.
- Before running migrations on a database that already has a schema, the store copies it to `kauri.db.backup` next to it with `VACUUM INTO`, replacing the previous backup.

### Secrets and Settings

- `SettingId` in `models/settings.rs` is the one list of settings. Each one states its storage name and whether it's secret, and `SettingId::ALL` lists them all.
- `SettingStorage` stores settings by their ID: secret ones in the `SecretStore` under `SecretKey::Setting(id)`, one at a time since the keyring has no batch, then the rest in `SettingsStore` (the SQLite `settings` table) as one batch in one transaction.
- Secret values only go in `secrets/` (`SecretStore` with typed `SecretKey`s): `KeyringSecretStore` (the OS credential store).
- Secrets never cross IPC back to the UI. A `Setting` reports a secret only as set, unset or unreadable.
- `SettingsService` is generic, behind the `get_settings` and `update_settings` commands.
    - It reads each setting on its own, so one it can't read shows as unreadable and can still be replaced.
    - `update_settings` takes a list of `SettingChange`s (a value, or none to clear) for one setting or several that belong together.
    - It hands each change to the `SettingRules` that own the setting, which normalize each value and check the combined result, and writes nothing if any check fails.
    - Writes are all or nothing. The SQLite batch rolls back on its own, and if any write fails the service writes the earlier values back the same way. One lock keeps saves from interleaving.
    - Every `SettingId` has exactly one owning `SettingRules`, which `SettingsService::new` checks.
- A new setting is a `SettingId` variant, its rules and a field in its Settings section's form, with no new command.
- `PlaidCredentialSource` reads the Plaid settings through `SettingStorage` and resolves the credentials for the selected environment, or for any environment whose secret is saved. `PlaidProvider` takes it as an `Arc`.
- Access tokens never go in the database. They're `Secret`s under `SecretKey::PlaidAccessToken { connection_id }`, in a token `SecretStore` that `PlaidProvider` takes separately from its `PlaidCredentialSource` (the keyring on desktop).

### Bank Providers

- Bank connections treat each linking service as a provider, and only the code that talks to one knows about it.
- `providers/mod.rs` defines `BankProviderAdapter`, the trait every bank provider implements, and the neutral types it reports: `StartedBankSignIn`, `BankSignInOutcome` and `FinishedBankSignIn` while the user signs in, `BankRepairOutcome` while they sign in again, `LinkedBank` and its `ReportedBankAccount`s when a bank is linked, `BankChanges` when it syncs, and `BankSyncError`.
- `BankProviderAdapter` has nine methods.
    - `kind`
    - `start_sign_in`: returns a `StartedBankSignIn`, with the page the user signs in on and a token to check it with
    - `check_sign_in`: whether the user is still signing in, left, or finished
    - `complete_sign_in`: turns a `FinishedBankSignIn` into a `LinkedBank`
    - `discard`: undoes a finished sign-in whose save failed
    - `start_repair` and `check_repair`: the same as `start_sign_in` and `check_sign_in`, to sign in again to a bank that is already connected
    - `fetch_changes`
    - `remove`
- `service/banks.rs` is the provider-neutral `BankService` (listing, connecting, choosing accounts, syncing, disconnecting). It takes a list of providers, picks one by `BankProviderKind` and calls it through `BankProviderAdapter`, so only the provider's own folder knows about it.
- `service/bank_sign_ins.rs` holds the sign-ins in progress, in memory. A web server would keep them in its database, per user, by replacing this file.
- `service/sync.rs` holds the provider-neutral import rules.
- `BankService` holds no lock over saved data (only one per sign-in, so it connects once). Syncs are kept safe by the database (see Syncing Banks), and Manage's link writes only apply if each link is still what the service read.

### Plaid

- `providers/plaid/` holds everything Plaid.
    - `adapter.rs`: `PlaidProvider`, the only bank code that calls `PlaidApi`. It maps Plaid's types to `BankAccountKind` and owns the access tokens.
    - `api.rs`: the `PlaidApi` trait with its errors, `PlaidCredentials`, and the Plaid request and response types.
    - `http.rs`: `HttpPlaidClient`.
    - `sync.rs`: pages through `/transactions/sync` and translates Plaid's transactions into `BankChanges`.
    - `credentials.rs`: `PlaidCredentialSource`.
    - `settings.rs`: `PlaidSettingRules`, the rules for the Plaid settings.
    - `mod.rs`: the shared error translation and country codes.
- Kauri only reads from Plaid. Every `PlaidApi` call and every link product (`PlaidProduct`) reads data, except the calls that manage the connection itself: creating and checking link tokens, exchanging the public token and removing an Item.
- Never add a call or product that moves money or exposes what's needed to move it, such as Auth, Transfer or Payment Initiation.
- `PlaidApi` has one method per Plaid call, each taking `&PlaidCredentials` because the user's keys can change at runtime.
- `HttpPlaidClient` uses reqwest with rustls, sends credentials as `PLAID-CLIENT-ID`/`PLAID-SECRET` headers and pins `Plaid-Version`.
- Neither `PlaidApi` nor `HttpPlaidClient` has business rules. `PlaidProvider` and `PlaidSettingRules` own product choices (link products, country codes, history days) and translate `PlaidError` into user-facing `AppError`s.
- Plaid's dollar amounts are converted to integer cents when deserializing, keeping Plaid's sign convention (positive = money out).
- The end-user ID Plaid needs (`client_user_id`) comes from the edge: Tauri commands pass a fixed local ID.

### Tests

- Store tests call the store traits on `SqliteStore::open_in_memory()`, and service tests run the service over an in-memory `SqliteStore`.
- Plaid HTTP tests run against a `wiremock` server.
- Service and provider tests use a fake `PlaidApi`, with the `BankService` tests running over `PlaidProvider`.

## Features and Behaviors

### Categories and Plans

- Categories are user-defined and never seeded.
- Each is an expense or income category, and names are unique per kind.
- Manage categories is where categories are added, renamed and removed.
- Both kinds are planned per month the same way.
- A month's plan is saved only when an amount is changed.
- A month with no planned amounts can copy the nonzero amounts of the latest earlier month that has any, in one step.

### Budget

- The budget leaves transfers out.
- Any other transaction counts by its category's kind.
    - Income categories add the amount to income.
    - Expense categories add `-amount` to spending, so a refund is a positive amount that nets out its category.
- An uncategorized transaction counts by its sign.

### Accounts

- Every transaction belongs to a user-created account, and deleting an account deletes its transactions.
- Kauri doesn't track account balances, only transactions, so balances aren't stored or shown.
- Because provider names repeat, account names aren't unique in the database. `AccountService` only stops a manual create or rename from taking a name any account already has.
- A connected account is named exactly as the provider names it and can't be renamed. Only its type can change.
- The account number (the provider's mask) is shown in its own column, never in the name.

### Accounts Page

- Linked accounts are grouped by bank (`BankGroup`), with each bank's actions in its group (Manage, Disconnect). Linked accounts can be edited but not deleted there.
- Manual and unlinked accounts are listed under Manual, where they can be deleted.
- Add account offers Manual or, once Plaid credentials are set, Plaid.
- Plaid opens in the user's browser while `BankSignInDialog` waits, with Open again and Cancel. A click outside it doesn't close it. Then `BankAccountPicker` lists the bank's accounts (name, account number, type suggested from `BankAccountKind` in `domain/accounts.ts`). Each can be added as a new account, linked to an existing unlinked account, or skipped.
- The type isn't chosen in the picker. A new account takes the suggested type, a linked existing account keeps its own, and Edit changes it later.
- Manage opens the same picker later, showing each account as it is. Unticking a linked one unlinks it on Save, and ticking an unlinked one adds it as a new account or links it to any unlinked account.
- Loan and investment accounts are left out of the picker without any note saying so.
- Saving choices that add accounts starts a sync.

### Transactions

- Transactions have no type: the amount is signed (money in positive, money out negative, never zero), and any transaction can take any category.
- A transaction is classified as uncategorized, a category or a transfer (`TransactionClassification`, used by `TransactionDetails` and `classify_transaction`).
- `TransactionDetails` holds everything the user enters, for both `create_transaction` and `update_transaction`, which check it the same way.
- Who owns a transaction is its `TransactionOwnership`. `transaction_view` derives it from the stored columns, and the store guards, the sync and the UI all use it instead of working it out themselves.
    - `imported`: its bank account still feeds its account, and a sync created it.
    - `matched`: its bank account still feeds its account, and the user already had it.
    - `history`: a sync created it, but its bank account no longer feeds its account.
    - `manual`: everything else, including demo rows and rows typed by hand whose match has ended.
- The bank owns `imported` and `matched` transactions (`is_bank_owned` in Rust, `isBankOwned` in TypeScript). They can be categorized or marked as a transfer, but not edited or deleted.
- The user owns `manual` and `history` transactions, which can be edited and deleted. The store's update and delete check the same rule, so a sync that matches the row first makes them fail instead of overwriting it.
- Moving such a row to another account drops its bank account and `external_id`, so it never becomes bank-owned again.

### Transactions Page

- Transactions are grouped by day, with each day in its own card under its date.
- Each row's category menu only chooses a value (Uncategorized, Transfer or a category), never an action.
- Rows the user can edit end with edit and delete buttons. Edit opens `TransactionDialog` filled in with the transaction, and delete asks in a `ConfirmDialog`. Rows a bank feeds have neither.
- The Category filter offers All categories, Uncategorized (no category and not a transfer), Transfers, then each category. It's sent as a `CategoryFilter`, and `domain/transactions.ts` turns it into the dropdown's options and back.
- A transfer shows a `TransferLinkChip` beside it: Link, which opens `TransferLinkDialog` to pick from the transfer candidates, or the other side's account with an × to unlink.
- Transfers show a neutral icon and amount.

### Transfers

- A transfer has no category.
- It can be linked to its other side, a transaction in another account with exactly the opposite amount, which is then a transfer too and loses its category. Each side points at the other.
- A transfer with no other side (a one sided transfer, such as a card payment from an account Kauri doesn't track) is also valid.
- Unlinking, choosing a category for either side, deleting either side, or editing either side's amount or account leaves the other as a one sided transfer. An edit that keeps the amount, the account and the transfer keeps the link.
- The link picker lists the unlinked transactions in other accounts with the opposite amount, closest date first, up to 20.

### Connecting a Bank

- The user signs in on the provider's own page in their browser, never inside Kauri. Banks with their own sign-in (OAuth) work there, and so do password managers and passkeys. For Plaid that page is Hosted Link.
- These commands run a sign-in, whichever the provider. The UI only gets its ID, never the provider's tokens or the page's address.
    - `start_bank_sign_in` asks the provider for a sign-in page to connect a new bank, and `start_bank_repair` for one to sign in to a connected bank again. The rest work the same for both.
    - `open_bank_sign_in` opens it in the browser. A web app would open a tab in its `BankService` instead.
    - `check_bank_sign_in`, which the UI calls every 3 seconds, reports a `BankSignInStatus`. When the user has finished, it connects the bank. Overlapping checks connect it once, and a check that fails can be repeated. How a sign-in ended is kept until it expires, so a late check or cancel gets the same answer.
    - `cancel_bank_sign_in` checks one last time, so a bank the user just connected isn't lost, then ends the sign-in.
- A sign-in keeps the Plaid environment it started in.
- Kauri can't tell when the user closes the browser tab, so the dialog waits until they cancel or the page expires (30 minutes).
- Closing Kauri forgets the sign-in. A user who finishes afterwards leaves a Plaid Item that Kauri doesn't know about.
- To connect a finished sign-in, Plaid's adapter exchanges the public token, fetches accounts and stores the access token.
- `BankService` then builds the connection (IDs, status, timestamps, trimmed institution names) and inserts it with every account and no Kauri accounts.
- If any Plaid step after the exchange fails, the Plaid Item is removed. If the insert fails, the provider's `discard` removes the Item and the token.

### Signing In Again

- A bank marked `reconnect_required` shows Sign in again on the Accounts page. It renews the same connection, so its accounts, access token and sync cursor stay as they are, and nothing is exchanged.
- For Plaid this is Link's update mode: the link token takes the saved access token and no products, in the environment the bank was connected in.
- A link session only shows that the user finished, not that the bank works again. Once a session has ended, `check_repair` reads the Item with `/item/get`, and the bank is repaired only if the Item has no error.
- `BankService` then marks the connection `connected`, and the UI syncs. A repair that is canceled or fails changes nothing.

### Choosing Bank Accounts

- `update_bank_accounts` applies `BankAccountChanges`, which hold two lists.
    - accounts to unlink
    - choices to add (`BankAccountChoice`), whose `BankAccountTarget` is a new account or an existing unlinked one (e.g. tracked by hand or left from an earlier connection, so its history continues)
- It clears or sets `bank_accounts.account_id` and creates or updates Kauri accounts, all in one database transaction.
- `BankService` makes these decisions and passes the store plain column values in a `BankLinkUpdate`. The store writes each link only if it still holds the value the service read, so overlapping saves fail instead of overwriting each other.
- **Rules**
    - Unlinking keeps the Kauri account and its transactions as an unlinked account.
    - Any unlinked account can be linked to any bank account, for example when a replaced card shows up as a new bank account.
    - A bank account can't be removed and added in the same change.
    - A new or existing Kauri account takes the provider's name.
    - Loan and investment accounts can't become Kauri accounts.
    - Skipped and unlinked accounts stay in `bank_accounts` with no `account_id` and can be added later.
- **Import window**
    - Linking sets `import_from`: 90 days before today for an account with no transactions, otherwise 7 days before its newest transaction dated today or earlier (future-dated ones are ignored). The overlap stays small and matching cleans it up.
    - Unlinking clears `import_from`.
    - A change that links an account also clears the connection's sync cursor, so the next sync starts over and backfills the new link's window. Rows already imported are found by `external_id` and stay as they are.

### Syncing Banks

- `sync_banks` syncs every connection in parallel from its saved cursor. One bank failing doesn't stop the others.
- It reports a `BankSyncResult`: counts of what was added, updated, matched and removed, plus a failure per bank that couldn't sync.
- **Importing**
    - The provider's changes are applied only to bank accounts that feed a Kauri account.
    - New transactions dated before `import_from` are skipped, and so are changes with an invalid date.
    - Imported transactions are uncategorized (provider categories aren't stored).
    - Imported rows are found by bank account and `external_id`. A row in an account the bank account no longer feeds is left alone as that account's history.
    - An update keeps the category, the transfer mark and the transfer link. An update that changes no field is dropped.
    - An update to a zero amount deletes an imported row.
    - A posted transaction whose `pending_external_id` matches an imported pending one replaces it in place.
- **Matching**
    - A new bank transaction that isn't imported yet is matched to a transaction the user owns in the same account (entered by hand or left from an earlier link), with the same amount and dated at most 3 days apart. The closest date wins, then the lower ID, and each is used once.
    - A matched row is flagged `matched` and stays the user's own. It keeps its source, date, description, merchant, amount, status and category, and only takes the bank account and the provider's `external_id`.
    - Later changes from the bank can move that `external_id`, for example a pending one becoming posted.
    - If the bank removes a matched row or sets its amount to zero, only the link is cleared, so it goes back to being a plain transaction of that account.
- **Starting with no cursor**
    - A sync that starts with no cursor also treats a linked account's rows that the bank no longer reports, dated on or after the oldest date it reported for that account, as removed.
    - After the removals, a new bank transaction is matched again, by the same amount and date rule, to a row this sync removed or unlinked in the same account. That row is kept with its category instead of adding a new one.
- **Writing**
    - The provider's changes are fetched outside any database transaction, from the cursor read before the fetch.
    - Then one `BankSyncTransaction` re-reads the connection and its cursor, loads the connection's imported rows and each linked account's match candidates once, plans in memory with no query per transaction, and applies the plan. Nothing else can write until it commits, so nothing can change between what the plan read and what it writes. A plain write, or a transaction whose first statement writes, waits for it. A transaction that reads before it writes (like linking a transfer) fails with "database is locked" instead, and can be retried.
    - A bank disconnected in the meantime is left out of the result. A cursor that changed since the fetch (another sync, or a Manage change that restarts the sync) means the fetched changes are stale: the transaction rolls back and the sync fetches again, once. If the cursor changes again, the bank is reported as a failure and nothing is written.
    - Added, modified and removed changes are applied with the new cursor. Rows taking a new `external_id` release their old one first.
    - The cursor is written only if it is still the cursor the service read, along with the connection status the service chose.
    - Plaid restarts paging from the saved cursor when the data changes mid sync.
    - A bank that needs sign in is marked `reconnect_required`.

### Disconnecting a Bank

- `disconnect_bank` removes the bank at its provider, then the token and the row.
- If the provider is unreachable it fails, so the user can retry.
- If the Item is already gone, or there are no keys for the connection's environment, it removes the bank locally and reports `removedFromProvider`.
- Disconnecting keeps the bank's Kauri accounts and their transactions as unlinked accounts.
- Deleting a Kauri account only clears its bank account's `account_id`.

### Settings

- Settings holds only the Plaid credentials.
- Kauri is bring-your-own-keys for now: the user enters their Plaid credentials and environment in Settings.
- Each section is one form with one Save, and its fields are always editable, with no separate edit mode. Save sends only the settings that changed, and Discard changes goes back to the saved values.
- The Plaid client ID is an identifier, not a secret, so Settings shows it in full. A saved secret shows as a `••••••••` placeholder, and leaving the field blank keeps it.
- Each Plaid environment has its own secret, and the secret field is for the selected environment.
- Switching environment always asks for that environment's secret, and saves both together.
- A change that leaves the environment, client ID and that environment's secret all set is verified with Plaid first, and is saved only if Plaid accepts it. An incomplete setup saves without verifying.
- Plaid counts as configured once all three are set. The UI works that out with `plaidConfigured` in `domain/settings.ts`.
