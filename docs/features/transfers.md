# Transfers

## Behavior

- A transfer is money moving between the user's own accounts. It has no category, stays out of the budget and is shown in neutral colors.
- It can be linked to its other side: a transaction in another account with exactly the opposite amount. Linking makes both sides transfers and clears both categories.
- A transfer with no other side is also valid, such as a card payment from an account Kauri doesn't track.
- The link picker suggests unlinked transactions in other accounts with the opposite amount, closest date first.

## What Breaks a Link

Each of these leaves the other side as a one sided transfer, not an ordinary transaction:

- unlinking
- categorizing either side, or setting it back to uncategorized
- deleting either side
- editing either side's amount or account

Other edits keep the link, and so does an update from the bank.

## Pitfalls

- Each side points at the other, so a link is always written or cleared on both rows together.
- Linking reads before it writes, so it can fail with "database is locked" during a sync and can be retried.
