# Settings

Settings is where you give Kauri your Plaid credentials, which it needs to connect to banks. You use your own Plaid account, so your bank data comes from Plaid straight to your computer.

## Setting Up Plaid

1. Choose an environment: Sandbox to try things with test banks, or Production for your real ones.
2. Enter the client ID and that environment's secret from your Plaid dashboard.
3. Save. Kauri checks them with Plaid first, so a typing mistake shows up now and not when you connect a bank.

After that, Add account on the Accounts page offers to connect a bank.

## Changing Your Credentials

- Edit any field and choose Save. Discard changes goes back to what was saved.
- Your saved secret is never shown again, only dots in its place. Leave the field blank to keep it, or type a new one to replace it.
- Each environment has its own secret. Switching always asks for the secret of the one you're switching to.
- Banks stay in the environment you connected them in, so switching doesn't disturb them.

## Removing Your Credentials

Remove credentials clears them for both environments. Your banks and transactions stay, but Kauri can't connect or sync until you add the credentials again.
