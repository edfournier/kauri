# Overview

## Shape

Kauri is a React app in a Tauri shell. Rust owns the data and the business rules, and the UI shows and edits it. The one rule outside Rust is the budget math (what counts as income or spending), which the UI computes in `src/domain/budget.ts`.

```
React page -> hook (TanStack Query) -> service interface -> Tauri command -> service -> store trait -> SQLite
                                                                                     -> bank provider -> Plaid
                                                                                     -> secret store -> OS keyring
```

| Layer                              | Holds                                                                 | Never holds                                     |
| ---------------------------------- | --------------------------------------------------------------------- | ----------------------------------------------- |
| `src/features/`, `src/components/` | Screens and shared components                                         | Data access, business rules                     |
| `src/domain/`                      | UI-independent logic (money, budget calculations)                     | React, services                                 |
| `src/services/`                    | Implementations of the service interfaces                             | UI state                                        |
| `commands/`                        | Thin wrappers over services                                           | Business rules                                  |
| `service/`                         | Business rules, validation, ID generation                             | SQL, Tauri, Plaid types                         |
| `store/`                           | Storage traits and their SQLite implementation                        | Business rules                                  |
| `providers/`                       | The provider trait and its neutral types, and one folder per provider | Provider details outside that provider's folder |

## Decisions

- **Every layer is replaceable.** Services depend on traits (`Arc<dyn ...>`) for storage, secrets and bank providers, and only the entry points, `commands/` and `services/tauri/` know about Tauri.
- **Services are small.** Each takes only the stores for the domains it needs. They mirror the service interfaces on the TypeScript side.
- **A setting's rules live with the module that owns it**, not in `service/` (see [Settings and secrets](settings-secrets.md)).
- **Money is integer cents** everywhere, and months are `YYYY-MM`.
- **One error type.** Stores and services return `AppError`. `AppError::new` carries a message meant for the user, and `AppError::internal` is for unexpected failures.
- **Services check rules before writing**, to give a clear message. Database constraints back those checks up.
- **Amounts must fit JavaScript's safe integers**, because they reach the UI as numbers. Services check amounts the user enters against `MAX_SAFE_CENTS`. A new input for money needs the same check.
- **Identity comes from the edge.** Services are given anything that identifies the user or the device, such as the end-user ID Plaid needs.

## Related

- [Frontend](frontend.md)
- [Database](database.md)
- [Bank providers](bank-providers.md)
