# Accounts

## Kinds of Account

Every transaction belongs to an account the user created or added from a bank.

|               | Linked                           | Manual or unlinked         |
| ------------- | -------------------------------- | -------------------------- |
| Fed by a bank | Yes                              | No                         |
| Name          | The provider's, can't be changed | The user's to change       |
| Type          | Can be changed                   | Can be changed             |
| Delete        | Not offered                      | Yes, with its transactions |

An unlinked account was once fed by a bank. It keeps its transactions and can be linked again, to any bank account.

## Accounts Page

- Linked accounts are grouped by bank, with that bank's actions in its group. The others are listed under Manual.
- Add account offers a manual account or, once Plaid is set up, connecting a bank.
- The provider's account number is shown in its own column, never in the name.

## Decisions

- **Kauri tracks transactions, not balances.** Balances aren't stored or shown.
- **Account names can repeat**, because a provider can report two accounts with the same name. Only a manual create or rename is stopped from taking a name in use, so never identify an account by its name.

## Pitfalls

- Only the Accounts page keeps a linked account from being deleted. The service doesn't refuse it: the account and its transactions go, and its bank account becomes one that feeds nothing.

## Related

- [Connecting banks](connecting-banks.md)
- [Linking and syncing](linking-and-syncing.md)
