# Bank Sync

This covers how a sync stays correct. For which transactions it imports and matches, see [Linking and syncing](../features/linking-and-syncing.md).

## Flow

Every connection syncs in parallel, and one bank failing doesn't stop the others. For each:

1. Read the saved cursor and fetch the provider's changes, outside any database transaction.
2. Open a `BankSyncTransaction`, which blocks other writers, and read the connection and its cursor again.
3. Load everything the plan needs at once, then plan in memory.
4. Write the changes, the new cursor and the connection's status together, and commit.

## Decisions

- **The database keeps syncs safe, not a lock in memory.** Nothing can write between what the plan reads and what it writes. This also holds if several processes share the database.
- **The network call stays outside the transaction**, so a slow bank doesn't block the app.
- **The cursor shows whether the fetch is stale.** If another sync or a Manage change moved it since step 1, the sync rolls back and fetches again, once. After that the bank is reported as failed and nothing is written.
- **Clearing the cursor restarts a sync from the beginning.** Linking an account does this to backfill it. Rows already imported are recognized by their provider ID.

## Pitfalls

- The sync transaction takes the write lock when it opens (`BEGIN IMMEDIATE`). A plain write waits for it, but a transaction that reads before writing can fail with "database is locked".
- Don't query per transaction inside the plan. Load what's needed up front, because nothing else can write until the sync commits.
- Provider IDs are unique per bank account and can move between rows, such as from pending to posted. Rows taking a new ID must be written after the old holder releases it.
- A bank can be disconnected while its changes are being fetched. It's left out of the result, not reported as a failure.
- A bank account may have stopped feeding its Kauri account since a row was imported. That row is the account's history, and a sync must leave it alone.
