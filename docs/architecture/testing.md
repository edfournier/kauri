# Testing

## Approach

- Tests are Rust unit tests at the bottom of the file they cover (`#[cfg(test)] mod tests`, `#[tokio::test]`), run with `mise run test`.
- There are no frontend tests. Check UI changes by running the app, or `npm run dev` for the browser demo.

| Testing                   | Runs against                                                                                    |
| ------------------------- | ----------------------------------------------------------------------------------------------- |
| Stores                    | The store traits on `SqliteStore::open_in_memory()`                                             |
| Services                  | The real service over an in-memory `SqliteStore`, with a fake store only to make writes fail    |
| Bank connections and sync | `BankService` over the real `PlaidProvider`, with a fake `PlaidApi` (`providers/plaid/fake.rs`) |
| The Plaid HTTP client     | A `wiremock` server                                                                             |

## Pitfalls

- Never test against the real `kauri.db` or the saved keyring secrets. They hold real data.
- Tests never call Plaid. The fake shows how Kauri handles a response, not that Plaid behaves that way, so say in the pull request what wasn't tried against Sandbox or Production.
- The browser demo runs the stub services, so it says nothing about the Rust rules.
- The in-memory store has a single connection, so it can't show how a sync and another write block each other. Those tests need a temporary database file, like the ones in `bank_sync.rs`.
- In-memory stores start empty, so passing store tests don't show that a migration keeps existing rows.
