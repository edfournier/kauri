# Frontend

## Services

- The UI never touches a data source directly. Pages get service interfaces (`src/contexts/ServiceContext.ts`) through `useServices()`.
- There are two implementations, and `main.tsx` picks one:
    - `services/tauri/` calls Rust when running inside Tauri.
    - `services/stub/` is an in-memory demo for a plain browser. It resets on reload, and its bank sign-in connects a demo bank by itself.
- A new data operation goes in the interface and in both implementations.

## Generated Types

- `src/gen/bindings.ts` is generated from Rust by Tauri Specta and committed. It regenerates on every debug app start or with `mise run bindings`.
- Types that cross the wire come from there. Hand-written types are only for UI state or values computed in the client.
- It also holds the Tauri `commands`, so only `services/tauri/` may import values from it. Everything else uses `import type`, so the UI can't call Tauri directly. The web build still includes the Tauri services, because `main.tsx` imports both sets.

## State

- **Server state** is TanStack Query, in `src/hooks/use-*.ts`. Those hooks export query-key factories, and mutations invalidate by key prefix.
- **Client state** is Zustand: the transaction filters and the toasts.
- **Domain logic** lives in `src/domain/`, not in components.
- Failed queries and mutations become toasts on their own (see [Design system](design-system.md)).

## Routing

Routes are defined in code in `src/router.tsx`, with `App.tsx` as the root layout. Tauri uses hash history and the web uses browser history.

## Pitfalls

- **Some mutations change more than their own data.** Deleting a category clears it from transactions, and a bank sync touches banks, accounts, transactions and the budget. Invalidate every cache the change reaches.
- **Work can outlive its page.** A sync may finish after the user leaves the page, and so may the last check of a bank sign-in, so their results can't depend on a mounted component.
- Classifying a transaction updates the cache optimistically. Keep its rollback when changing it.
- Optional Rust fields are absent when serialized, so TypeScript sees `field?: T | null`. Handle both.
