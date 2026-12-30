# Budgeting

## Categories

- Categories are created by the user and never seeded.
- Each is an expense or an income category, and names are unique within a kind, ignoring case.
- They are added, renamed and removed in Manage categories. Removing one leaves its transactions uncategorized and deletes its planned amounts in every month.

## Monthly Plans

- The user plans an amount per category per month, the same way for income and expenses.
- A plan is saved only when an amount changes, so opening a month creates nothing.
- A month with no planned amounts can copy the nonzero amounts of the latest earlier month that has any.

## What Counts

- Transfers are left out of the budget entirely.
- A categorized transaction counts by its category's kind, not by its sign. A refund in an expense category lowers that category's spending.
- An uncategorized transaction counts by its sign: money in is income, money out is spending.

## Pitfalls

- Don't treat a positive amount as income. Check the category's kind first, or refunds inflate income.
- Deleting or changing a category affects transactions and budgets, so both must refresh.
