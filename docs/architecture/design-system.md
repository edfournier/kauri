# Design System

## Theme

- Colors, fonts and animations are tokens in the `@theme` block of `globals.css`, a warm light palette. Components use only those tokens, never raw palette colors.
- Text has two tones.
    - `fg` for primary text: names, titles, amounts, every value in a table, list or menu, and button labels.
    - `fg-muted` for secondary text: descriptions, field labels, column headers, date headings and the detail line under a name.
- `fg-subtle` is only for icons and placeholders, never text.
- Money in is `positive`, money out is `negative`, and transfers stay neutral. Amounts always go through `Money`.

## Components

- Every page renders in `Page` and is built from `components/ui`. Extend those components rather than building one-off versions.
- Loading states are `Skeleton` shapes, not text.
- Lists the user picks rows from use `SelectionList` and `SelectionRow`: rows of equal height, selected by a click anywhere, highlighted in green.
- `Modal`, `Toaster` and `DropdownPopover` render in a portal on `document.body`.

## Dialogs

- Confirm with a `ConfirmDialog` rather than swapping buttons in place.
- Avoid popups on popups. An editor that is already in a `Modal` uses one Save button and no extra confirmations.
- A dialog whose save fails stays open, so the user can retry.

## Errors and Notices

| What                                             | How it's shown                                                          |
| ------------------------------------------------ | ----------------------------------------------------------------------- |
| Errors and notices                               | A toast (`notify` in `use-notices.ts`), never a box in a page or dialog |
| A page whose data failed to load                 | `LoadError` with Try again, in place of the content                     |
| Form validation and notes about what's on screen | Inline, in an `Alert`                                                   |

- Failed queries and mutations already show a toast, through the caches in `query-client.ts`. Adding another shows the error twice. Use `meta.errorPrefix` to give a mutation's error some context.
- When a message tells the user to use a button, write "press" and put the button's exact label in quotes: Press "Manage" to try again.
- Never show an empty state when loading failed. It tells the user their data is gone. Pick out failed queries with `failedLoad`, and disable actions that need the missing data.
