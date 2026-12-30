# Transactions

## Basics

- A transaction has no type. Its amount is signed (money in is positive, money out is negative) and never zero.
- It is classified as exactly one of uncategorized, a category or a [transfer](transfers.md). Any transaction can take any category, whatever its sign.
- Creating and editing go through the same details and the same checks.

## Ownership

Who owns a transaction decides who may change it.

| Ownership  | Meaning                                                                                                     | Edit and delete |
| ---------- | ----------------------------------------------------------------------------------------------------------- | --------------- |
| `imported` | A sync created it, and its bank account still feeds its account                                             | No              |
| `matched`  | The user already had it, a sync linked it to the bank's copy, and that bank account still feeds its account | No              |
| `history`  | A sync created it, but its bank account no longer feeds its account                                         | Yes             |
| `manual`   | Everything else                                                                                             | Yes             |

Any transaction can be categorized or marked as a transfer, even one the bank owns.

## Transactions Page

- Transactions are grouped by day.
- A row's category menu only chooses a value, never an action.
- Only rows the user owns show edit and delete.
- The Category filter also offers Uncategorized (no category and not a transfer) and Transfers.

## Pitfalls

- `transaction_view` is the only place that derives ownership. Use it, with `is_bank_owned` in Rust or `isBankOwned` in TypeScript, instead of working it out from the source or bank columns.
- A sync can take ownership of a row while the user is editing it. The store checks ownership again in the write, so the edit fails instead of overwriting. Keep that check.
- Moving a row to another account drops its bank identity, so its old bank account can't claim it back. If the new account is linked, a sync can still match it there.
