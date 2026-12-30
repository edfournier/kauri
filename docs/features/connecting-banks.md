# Connecting Banks

## Connecting

1. The user picks Plaid in Add account, and Kauri opens the provider's page in their browser.
2. Kauri waits in a dialog, with Open again and Cancel, and checks regularly whether they have finished.
3. When they have, Kauri saves the connection with every account the bank reports. None of them feeds a Kauri account yet.
4. The user [chooses which accounts to add](linking-and-syncing.md).

**Why the browser:** some banks' own sign-in needs popups that the Tauri webview ignores. The browser also gives the user their password manager and passkeys.

The UI only gets the sign-in's ID, never the provider's tokens or the page's address.

## Signing In Again

- A bank whose sign-in has expired shows Sign in again. This renews the same connection, so its accounts, token and sync position stay as they are, and no Plaid connection is used up.
- Kauri then syncs, if the Accounts page is still open. A repair that fails or is canceled changes nothing.

## Disconnecting

- Kauri removes the bank at the provider first, then the token and the connection.
- If the provider can't be reached, it fails so the user can retry. A bank that is already gone there counts as removed.
- If Kauri no longer has the keys or the token it needs, it removes the bank locally and says the provider may still list it.
- The bank's Kauri accounts stay, with their transactions, as unlinked accounts.

## Pitfalls

- **Checks can overlap or be repeated.** A sign-in must connect its bank only once, and a late check or cancel must get the same answer.
- **Canceling checks one last time**, so a bank the user just connected isn't lost.
- Kauri can't tell when the browser tab is closed. It waits until the user cancels, leaves the Accounts page or the sign-in page expires. Leaving the Accounts page cancels the sign-in, after the same last check.
- Sign-ins in progress are forgotten when Kauri closes. If the user finishes one after that, or after it was canceled, Plaid has a connection Kauri doesn't know about.
- If connecting fails once Kauri has the access token, Kauri tries to remove the connection at the provider, which still uses up a Plaid connection. If the token exchange or that removal fails, Plaid can be left with a connection Kauri doesn't know about.

## Related

- [Bank providers](../architecture/bank-providers.md)
