# Bank Sync

This covers how a sync stays correct and what it imports. For the user's side, see [Linking and syncing](../features/linking-and-syncing.md).

## Flow

Every connection syncs in parallel, and one bank failing doesn't stop the others. For each:

1. Read the saved cursor and fetch the provider's changes, outside any database transaction.
2. Open a `BankSyncTransaction`, which blocks other writers, and read the connection and its cursor again.
3. Load everything the plan needs at once, then plan in memory.
4. Write the changes, the new cursor and the connection's status together, and commit.

## Importing and Matching

- Only bank accounts that feed a Kauri account import anything, and new transactions only from the link's start date.
- That date is 90 days back for an account with no transactions, otherwise 7 days before its newest one. Future-dated transactions are ignored, or they would move the start past real ones.
- A new bank transaction is matched to one the user owns in the same account, with the same amount and at most 3 days apart. The closest date wins, and each is matched only once, so two identical purchases stay two transactions.

## Decisions

- **The database keeps syncs safe, not a lock in memory.** Nothing can write between what the plan reads and what it writes. This also holds if several processes share the database. A plain write waits for the sync, but a transaction that reads before it writes, like linking a transfer, fails with "database is locked" and can be retried.
- **The network call stays outside the transaction**, so a slow bank doesn't block the app.
- **The cursor shows whether the fetch is stale.** If another sync or a Manage change moved it since step 1, the sync rolls back and fetches again, once. After that the bank is reported as failed and nothing is written.
- **Clearing the cursor restarts a sync from the beginning.** Linking an account does this to backfill it. Rows already imported are recognized by their provider ID.

## Applying Changes

- Don't query per transaction inside the plan. Load what's needed up front, because nothing else can write until the sync commits.
- Provider IDs are unique per bank account and can move between rows, such as from pending to posted. Rows taking a new ID must be written after the old holder releases it.
- A bank can be disconnected while its changes are being fetched. It's left out of the result, not reported as a failure.
- A matched transaction is one the user already had, entered by hand or left from an earlier link. When the bank removes its copy, clear the link and never delete the row.
- A zero amount from the bank means the transaction is gone, because Kauri's amounts are never zero.
- A sync that starts over treats imported rows the bank no longer reports as removed, but only from the oldest date it reported. An older row may just be out of the bank's range.
- When a sync removes a row and adds one that matches it, the old row is kept, so a transaction that returns under a new ID keeps its category.
- A bank account may have stopped feeding its Kauri account since a row was imported. That row is the account's history, and a sync must leave it alone.
