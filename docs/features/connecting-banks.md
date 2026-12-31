# Connecting Banks

Connecting a bank lets Kauri bring in your transactions, so you don't have to type them. Kauri can only read from your bank. It can never move money.

You need your own Plaid credentials in [Settings](settings.md) first.

## Connecting a Bank

1. On the Accounts page, choose Add account, then Connect a bank.
2. Plaid's sign-in page opens in your browser. Choose your bank and sign in there.
3. Come back to Kauri, which notices when you've finished.
4. [Choose which accounts to add](linking-and-syncing.md). You can skip this and do it later under Manage.

If your bank connects but its accounts don't load, choose Manage to try again. Don't connect it again, because that uses another Plaid connection.

You sign in through your browser, not inside Kauri, so your bank's own sign-in page, your password manager and your passkeys all work. Kauri never sees your bank password.

While Kauri waits:

- Open again brings the sign-in page back if you closed it.
- Cancel stops waiting. If you had just finished signing in, the bank is still connected.
- Stay on the Accounts page and keep Kauri open. Leaving the page cancels the sign-in, and closing Kauri forgets it.
- The sign-in page expires after a while. If it does, start again.

## Signing In Again

Banks sometimes ask you to sign in again, for example after a password change. The bank then shows "Sign-in needed" on the Accounts page.

Choose Sign in again and sign in through your browser as before. This renews the connection you already have, so your accounts, transactions and categories stay as they are. Kauri then syncs the bank, as long as you're still on the Accounts page. If you cancel or it doesn't work, nothing changes and you can try again.

Prefer this to disconnecting and connecting again, because Plaid's trial plan only allows a few connections and disconnecting doesn't give one back.

## Disconnecting a Bank

Disconnect stops Kauri from importing from a bank and removes its access. Your history is yours, so the accounts and their transactions stay and move to Manual.

If Kauri can't reach Plaid, nothing is removed and you can try again. If your Plaid credentials are no longer saved, Kauri removes the bank on its side and tells you Plaid may still list it.
