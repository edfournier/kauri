# AGENTS.md

This file provides guidance to coding agents working in this repository.

- Kauri is a personal finance desktop app (category budgets and expense tracking): a Tauri shell with a React + TypeScript + Tailwind frontend.
- `todo.md` holds the open work. Check it before planning larger work. It's a local file that git ignores, so it may be missing.
    - It has two sections: "Working" for planned features and fixes, and "Review Findings (Backlog)" for non-blocking findings from code reviews.
    - Keep each section a simple bulleted list of short, plain sentences, with no nested bullets.

## Critical Rules

These always apply, whether or not you have read the docs behind them.

- **Never wipe the database or the secrets in the keyring**, and never ask the user to. They hold real data and bank access tokens that can't be recovered.
- **Never edit a migration that is on `main`.** Every schema change is a new numbered migration that keeps the existing data.
- **Kauri only reads from Plaid and other providers.** The only exceptions are the calls that connect, repair or disconnect a bank. Never add a call or product that moves money or exposes what's needed to move it.
- **Secrets never go in the database and never cross IPC back to the UI.**
- **Never edit `src/gen/bindings.ts`.** Regenerate it with `mise run bindings`.
- **Business rules live in `service/`**, never in a store, a command or the UI. There are two exceptions: the budget math is in `src/domain/budget.ts`, and the rules for a setting live with the module that owns it (`SettingRules`).

## Docs

`docs/` explains what the code can't say on its own: how the parts fit together, why they were designed that way and how features should behave.

- `docs/architecture/`: one file per area of the system, with its design and decisions, for whoever changes the code.
- `docs/features/`: one guide per feature or workflow, from the user's perspective. Each says what the feature is for, how to use it and why it works that way.

### Which to Read

| Working on                                                 | Read                                                             |
| ---------------------------------------------------------- | ---------------------------------------------------------------- |
| Anything new, or where code belongs                        | `architecture/overview.md`                                       |
| Service interfaces, queries, caches, client state, routing | `architecture/frontend.md`                                       |
| Any screen, component, dialog or toast                     | `architecture/design-system.md`                                  |
| Stores, SQL, the schema or a migration                     | `architecture/database.md`                                       |
| A setting, a secret or the keyring                         | `architecture/settings-secrets.md`, `features/settings.md`       |
| Plaid or another bank provider                             | `architecture/bank-providers.md`                                 |
| How a sync reads and writes data                           | `architecture/bank-sync.md`                                      |
| Tests                                                      | `architecture/testing.md`                                        |
| Categories, plans, the Budget page                         | `features/budgeting.md`                                          |
| Accounts, the Accounts page                                | `features/accounts.md`, `architecture/database.md`               |
| Transactions, their ownership, the Transactions page       | `features/transactions.md`, `architecture/database.md`           |
| Transfers and their links                                  | `features/transfers.md`, `architecture/database.md`              |
| Signing in to, repairing or disconnecting a bank           | `features/connecting-banks.md`, `architecture/bank-providers.md` |
| Choosing bank accounts, importing, matching                | `features/linking-and-syncing.md`, `architecture/bank-sync.md`   |

### How to Use Them

- Before planning a change, read the docs for the areas it touches. Skip the rest.
- If a doc and the code disagree, find out which is right and tell the user. Don't silently follow either.

### Keeping Docs Current

A doc that has drifted from the code is worse than none, so docs change with the code, never later.

- Use your judgment to work out which docs a change affects. Reread those and fix whatever is no longer true, including removing what no longer applies.
- Moving or renaming a file or type that a doc names means updating the doc and the table above.
- Write feature docs for the user: what they do, what they see and the intent behind it. Leave out code and technical decisions, which belong in the architecture docs.
- Describe what exists, not plans or future state. Those go in `todo.md`.
- Keep docs high level, not a walkthrough of the code. If reading the code answers it quickly, leave it out. Lists of methods, columns, commands or files go stale first.
- State each rule in one file and link to it from others.
- Add to an existing file when the topic fits. A new file needs its own area or workflow, a short lowercase kebab-case name (ideally one or two words) and a row in the table above.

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
2. **Questions.** Reach a shared understanding with the user before planning. Don't jump straight to a plan, and don't make assumptions on their behalf. Grill them, make sure they themselves know what they're asking for!
    - First read the docs for the area (see "Docs") and the relevant code, so you only ask what they can't answer.
    - Ask about anything that would change the plan: the goal, scope, behavior, edge cases, design choices and tradeoffs.
    - Give a recommended answer to every question, with a short reason.
    - Wait for the answers, and keep asking until nothing important is open. Then sum up what was agreed.
    - Skip this step for a simple change, one that is small and clear with no real decision to make. If you're unsure whether it is, ask.
3. **Plan.** Propose a plan based on what was agreed: what changes, where, and why. Don't write code yet.
4. **Plan approval.** The user approves the plan or asks for changes. Revise and propose again until it's approved.
5. **Implement.**
    - Branch from an up-to-date `main` as `<type>/<one-or-two-words>` (e.g. `feat/transaction-import`) and implement the plan.
    - Update every doc whose component, design or behavior the change touches, in the same branch (see "Keeping Docs Current"). The change isn't finished until they match.
    - Run the checks under "Code Conventions", then run the tests with `mise run test` and fix any failure before going on.
6. **Overview.** After each implementation, including every return to step 5, give a concise, high-level overview of the change.
    - Cover the major components added or changed, and how they connect to each other and to the existing code.
    - Note any performance or security considerations, or say there are none.
    - Include any tradeoffs, assumptions, or open questions.
7. **Implementation approval.** Ask the user to approve the implementation. If they ask for changes, go back to step 5.
8. **Review.** Review the branch's changes against `main` with the `code-review` skill, plus the `security-review` skill when the change touches secrets, Plaid, bank connections or Tauri commands. Run the skills directly, with no subagent in between.
    - Report only bugs that the branch's own changes introduce in the behavior they set out to add, and leave out problems that were already there. Don't drop a finding because you disagree with it: report it and say why.
    - Check the claims in the affected docs against the code, and fix any that are wrong in this branch before the commit. They never go to `todo.md`.
    - Label each finding blocking (a likely bug in normal use, data loss, or a security issue) or non-blocking (an unlikely case or a minor effect), and report them grouped that way.
    - Add the other non-blocking findings to "Review Findings (Backlog)" in `todo.md`.
    - If there are blocking findings, report them, go back to step 5, and repeat steps 6 to 8.
9. **Commit.** Once the review is clean, ask the user before committing, so they can review the diff.
    - Use [Conventional Commits](https://www.conventionalcommits.org) for every commit message: `type: summary`, with a type such as `feat`, `fix`, `refactor`, `docs`, `style`, `test` or `chore`.
10. **Pull request.** Push and open a pull request into `main`.
    - Title it as a Conventional Commit too, so the squashed commit on `main` can use it.
    - Write the description with the template under "Pull Requests".
11. **Merge.** Ask the user to merge, and merge only when they say so, with `gh pr merge --squash`.

### Pull Requests

- Push review fixes as new commits on the same branch.
- During solo development, protection requires 0 approvals, because GitHub does not let authors approve their own pull requests. The user's go-ahead in chat is the approval.
- Every description uses this template:

    ```markdown
    ## Summary

    What changed and why.

    ## Qualification

    How it was tested: the checks and tests that were run, and what was tried by hand. Say what was not tested.
    ```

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
- `npm run tauri icon src/assets/logo.svg`: regenerate the app icons after changing the logo. Keep only `icon.png`, `icon.icns` and `icon.ico` in `src-tauri/icons/`.

### Code Conventions

- Avoid code comments unless they're absolutely needed to clarify behavior.
- Use blank lines to separate logical groups (imports, validation, building values, and so on) in both Rust and TypeScript. Don't leave dense walls of code. The exception is Rust trait declarations: list method signatures with no blank lines between them.
- Keep Rust `mod.rs` files short: module declarations, re-exports, trait declarations, plain data types and small shared helpers. A sizeable implementation or its tests go in their own file in that folder, re-exported from `mod.rs` with `pub use`.
- Run `mise run format` after changing code, and `mise run check` (ESLint plus Prettier) before finishing. For Rust also run `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets` and `cargo test --manifest-path src-tauri/Cargo.toml`.

## Repo Organization

| Path                       | Holds                                                                                                                         |
| -------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `docs/`                    | How the app is designed and how its features behave (see "Docs")                                                              |
| `src/`                     | The React app and Vite root (`index.html` is the entry, and the build goes to `dist/`)                                        |
| `src/features/`            | One folder per page (`accounts`, `budget`, `transactions`, `settings`) with its components                                    |
| `src/components/ui/`       | Shared primitives (`Modal`, `ConfirmDialog`, `Toaster`, `FilterDropdown`, ...)                                                |
| `src/contexts/`            | The service interfaces and `ServiceProvider`                                                                                  |
| `src/services/tauri/`      | Services that call Rust commands                                                                                              |
| `src/services/stub/`       | In-memory demo services for the browser                                                                                       |
| `src/hooks/`               | TanStack Query hooks, `use-connect-bank.ts` (runs a bank sign-in from start to finish) and `use-notices.ts` (the toast store) |
| `src/domain/`              | UI-independent logic (money, budget calculations, account helpers)                                                            |
| `src/gen/`                 | TS bindings generated from Rust, committed and never edited                                                                   |
| `src/assets/`              | `logo.svg`, the one source for the logo in the UI and the app icons                                                           |
| `src-tauri/`               | The Tauri shell and all Rust code, in one crate                                                                               |
| `src-tauri/migrations/`    | The SQLite schema, one numbered file per change                                                                               |
| `src-tauri/src/`           | Only `lib.rs`, `main.rs`, `error.rs`, `bin/` and the module folders at its top level                                          |
| `src-tauri/src/commands/`  | Tauri commands                                                                                                                |
| `src-tauri/src/models/`    | Wire and domain types                                                                                                         |
| `src-tauri/src/service/`   | Business rules                                                                                                                |
| `src-tauri/src/store/`     | Storage traits and the SQLite implementation                                                                                  |
| `src-tauri/src/providers/` | The bank provider trait, and one folder per provider (`plaid/`) with its API client and its implementation                    |
| `src-tauri/src/secrets/`   | The secret store (OS keyring)                                                                                                 |
| `src-tauri/src/settings/`  | `SettingStorage` and the `SettingRules` trait that owning modules implement                                                   |
| `src-tauri/src/bin/`       | The bindings exporter                                                                                                         |
