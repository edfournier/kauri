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

- **Every layer is replaceable, so Kauri can also run as a web app.** Tauri commands could become an axum API, SQLite could become Postgres, and the keyring a server-side secret store. That's why services depend on traits (`Arc<dyn ...>`), and only the entry points, `commands/` and `services/tauri/` know about Tauri.
- **Services are small.** Each takes only the stores for the domains it needs. They mirror the service interfaces on the TypeScript side.
- **A setting's rules live with the module that owns it**, not in `service/` (see [Settings and secrets](settings-secrets.md)).
- **Money is integer cents** everywhere, and months are `YYYY-MM`.
- **One error type.** Stores and services return `AppError`. `AppError::new` carries a message meant for the user, and `AppError::internal` is for unexpected failures.
- **Services check rules before writing**, to give a clear message. Database constraints back those checks up.

## Pitfalls

- Amounts reach the UI as JavaScript numbers, so they must stay within its safe integers. Services check amounts the user enters against `MAX_SAFE_CENTS`. A new input for money needs the same check.
- Anything that identifies the user or the device (such as the end-user ID Plaid needs) comes from the edge. Don't hardcode it in a service.

## Related

- [Frontend](frontend.md)
- [Database](database.md)
- [Bank providers](bank-providers.md)
