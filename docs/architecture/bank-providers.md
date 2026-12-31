# Bank Providers

## Design

- Each service that links banks is a provider behind the `BankProviderAdapter` trait. Plaid is the only one.
- `BankService` is provider-neutral: it holds the rules for connecting, choosing accounts, syncing and disconnecting, and calls a provider only through the trait. Neutral types such as `LinkedBank` and `BankChanges` cross that boundary, never Plaid's.
- **To add a provider:** a new folder in `providers/` that implements the trait, its variants in the provider and transaction source types, a migration for the columns that list them, and a way to choose it in the UI, which always starts Plaid. The rules in `BankService` shouldn't change. If they have to know which provider it is, the trait is missing something.
- Disconnecting removes the bank at the provider first, then the token, then the connection. If the provider can't be reached it stops there, so the user can retry while Kauri still has the token.

## Signing In

- The user signs in on the provider's page in the system browser, because some banks need popups that the Tauri webview ignores. The UI only gets the sign-in's ID, never the provider's tokens or the page's address.
- Sign-ins in progress are kept in memory, in `service/bank_sign_ins.rs`, so closing Kauri forgets them.
- **Checks on a sign-in can overlap or repeat.** It must connect its bank only once, and a late check or cancel must get the same answer. Canceling checks one last time, so a bank the user just connected isn't lost.
- Kauri can't tell when the user closes the browser tab, so don't design a flow that waits for it.
- A finished link session only shows that the user completed it, not that the bank works. A repair counts only once the Item itself reports no error.
- **Once the token is exchanged, the connection is used up, so keep it.** Kauri saves the access token first, then the connection, then loads its accounts. If the accounts don't load, the connection stays without any until Manage loads them. Kauri removes it at the provider only when the token or the connection can't be saved, because it could never sync or disconnect it.
- **Plaid can hold a connection Kauri doesn't know about.** This happens when the user finishes a sign-in Kauri has forgotten or canceled, when the reply to the token exchange is lost, or when connecting fails and the cleanup fails too.

## Plaid

- `PlaidProvider` (`adapter.rs`) is the only bank code that calls Plaid. It maps Plaid's types to the neutral ones and owns the access tokens.
- `PlaidApi` and its HTTP client only make calls and hold no business rules. Product choices and user-facing error messages belong to the adapter and to Plaid's setting rules.
- Credentials are passed with every call, because the user can change their keys while Kauri runs.
- Every connection keeps the Plaid environment it was made in.
- **Plaid connections are scarce.** A Trial plan allows only a few, and removing an Item doesn't give one back. Avoid code and test steps that connect a bank again when repairing the connection would do.
- **A lost access token can't be recovered.** The Item stays active at Plaid, but Kauri can no longer sync or remove it.
- Plaid's amounts are positive for money out, the opposite of Kauri's. They become integer cents when parsed but keep Plaid's sign until they're translated into `BankChanges`.
- Plaid can restart paging partway through a sync when its data changes, so pages can't be applied as they arrive.

### Read Only

Kauri only reads from Plaid and any other provider. The only exceptions are the calls that connect, repair or disconnect a bank. For Plaid, those create and check link tokens, exchange the public token and remove an Item. Never add a call or product that moves money or exposes what's needed to move it, such as Auth, Transfer or Payment Initiation.

## Related

- [Connecting banks](../features/connecting-banks.md)
- [Bank sync](bank-sync.md)
