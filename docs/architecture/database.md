# Database

## Stores

- `store/mod.rs` defines one storage trait per domain, and `store/sqlite/` implements them with sqlx, one file per domain.
- Stores are plain storage. Rules belong in `service/`.
- A store guard may repeat a rule inside a write, so that a change made since the service's check makes the write fail instead of overwriting data.

## SQL Standard

- Every query is one complete, plain SQL string. Never build SQL with macros, `concat!`, `format!` or a query builder. Short queries go inline, and long or reused ones are a named `const` in the same file.
- Values are always bound, never put into the SQL text.
- Joins or derived values that several queries share go in a view. Queries on plain tables write their columns out.
- Rows with several columns map to a private `#[derive(FromRow)]` struct, then convert to the domain type. Never use tuples.

## Data Model

The migrations are the source of truth for the schema. What matters across it:

- IDs are UUID text, except a category's, which is a slug of the name it was created with. Money is integer cents, and months are `YYYY-MM`.
- A bank login (`bank_connections`) reports bank accounts (`bank_accounts`), and each may feed one Kauri account (`accounts`). Transactions belong to the Kauri account, so they outlive the bank link.
- Deleting an account deletes its transactions. Deleting a category deletes its planned amounts and clears it from transactions.
- Account names can repeat, because a provider can report two accounts with the same name. Only a manual create or rename checks for a name in use, so identify an account by its ID.
- A linked transfer is two rows that point at each other, so a link is always written or cleared on both together.

### Transaction Ownership

Ownership decides whether the user may edit or delete a transaction. `transaction_view` is the only place that derives it. Everything else reads it from there, with `is_bank_owned` in Rust and `isBankOwned` in TypeScript.

| Ownership  | Meaning                                                                                                     | Owned by |
| ---------- | ----------------------------------------------------------------------------------------------------------- | -------- |
| `imported` | A sync created it, and its bank account still feeds its account                                             | The bank |
| `matched`  | The user already had it, a sync linked it to the bank's copy, and that bank account still feeds its account | The bank |
| `history`  | A sync created it, but its bank account no longer feeds its account                                         | The user |
| `manual`   | Everything else                                                                                             | The user |

- A sync can take ownership of a row while the user is editing it. The store checks ownership again in the write itself, so the edit fails instead of overwriting. Keep that check.
- Moving a row to another account drops its bank identity, so its old bank account can't claim it back. If the new account is linked, a sync can still match it there.
- Unlinking leaves the bank identity on imported rows. If the same bank account is linked to that account again, they become `imported` again, and the next sync replaces the user's edits with the bank's values.
- Only the Accounts page keeps a linked account from being deleted. The service would delete it, with its transactions.

## Migrations

- **Never wipe the database or the keyring**, or ask the user to. They belong together: each bank's token is stored under its connection's ID, so losing either loses the connection for good.
- Every schema change is a new numbered file that keeps the existing data. Never edit one that is on `main`: sqlx checks each applied migration's checksum and refuses to start if one changed.
- A change to how secrets are named or stored must also move the saved ones.
- Migrations run when the store opens. Pending ones share one transaction, so a failed launch leaves the database as it was.
- Before migrating an existing database, the store copies it to `kauri.db.backup`, replacing the previous backup.
- Migrations run with foreign keys off, and references are checked before the commit. With them on, dropping a table in a rebuild would run its `ON DELETE` actions and delete or clear the rows that point at it.
- Because they share a transaction, migrations can't use statements SQLite refuses inside one, such as `VACUUM`.

### Changing a Column

SQLite needs the table rebuilt:

1. Drop the views that read the table.
2. Create the new table, copy the rows, drop the old table and rename the new one.
3. Create the table's indexes and the views again. SQLite drops the indexes with the table, without any error.
