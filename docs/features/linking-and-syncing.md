# Linking and Syncing

This covers what the user sees. For how a sync stays correct, see [Bank sync](../architecture/bank-sync.md).

## Choosing Accounts

- After connecting, and later under Manage, the user picks what each bank account does: feed a new Kauri account, feed an existing unlinked one, or nothing.
- Any unlinked account can be linked to any bank account. That lets a replaced card, or an account tracked by hand, continue its history.
- The Kauri account takes the provider's name. A new one takes a suggested type, and an existing one keeps its own.
- Unlinking keeps the Kauri account and its transactions.
- Loan and investment accounts can't be added and are left out of the picker.
- A save that adds accounts starts a sync. Overlapping saves fail instead of overwriting each other.

## How Far Back a Link Imports

- An account with no transactions imports the last 90 days.
- One that has transactions starts 7 days before its newest, ignoring future-dated ones. Matching cleans up the overlap.

## Importing

- Only bank accounts that feed a Kauri account import anything, and only from the link's start date.
- Imported transactions start uncategorized. The provider's categories aren't stored.
- An update from the bank keeps the user's category, transfer mark and transfer link.
- A pending transaction that posts is updated in place.

## Matching

Matching stops a transaction the user already had from appearing twice.

- A new bank transaction is matched to one the user owns in the same account, with the same amount and dated within 3 days. The closest date wins, and each is used once.
- The user's version is kept as it was, category and description included. It only gains the link to the bank's copy.
- If the bank later removes its copy, only the link goes. The user's transaction stays.
- When a sync removes a transaction and adds one that matches it, the existing row is kept, with its category. This covers one that returns under a new ID.

## Full Resyncs

Linking an account restarts its whole connection's sync from the beginning.

- Imported rows the bank no longer reports are removed, but only within the dates it still covers.

## Pitfalls

- Never delete a matched transaction because the bank removed its copy. The user entered it.
- A zero amount from the bank means removed, because Kauri's amounts are never zero.
- A row missing from a full resync may only be older than what the bank still reports. Don't treat it as removed.
