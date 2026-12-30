# Accounts

Accounts are the places your money sits or moves through: a checking account, a credit card, a cash wallet. Every transaction belongs to one, so you can see where it happened and link the two sides of a [transfer](transfers.md).

Kauri tracks what goes in and out of an account, not its balance. It's a budgeting tool, and your bank already shows the balance.

## Adding an Account

- **By hand:** choose Add account and give it a name and a type. This suits cash, or any account you'd rather not connect.
- **From a bank:** once your Plaid credentials are in [Settings](settings.md), Add account also offers Connect a bank. See [Connecting banks](connecting-banks.md).

You can't give an account you add or rename by hand a name that's already in use. Two accounts from a bank can still share a name, because Kauri keeps the bank's own names. The account number beside each one tells them apart.

## The Accounts Page

- Accounts from a bank are grouped under that bank, with its status and its Manage and Disconnect actions.
- Everything else is under Manual: accounts you added by hand, and accounts a bank used to feed.

## Changing or Removing an Account

- **Manual accounts** can be renamed, given another type or deleted. Deleting one also deletes its transactions.
- **Linked accounts** keep the name the bank gave when you connected it, so they're easy to recognize. You can still change the type. To delete one, first [unlink it](linking-and-syncing.md) under Manage. It then moves to Manual with its transactions.
