# Settings and Secrets

For the Settings page itself, see [Settings](../features/settings.md).

## Settings

- `SettingId` is the one list of settings. Each one states its storage name and whether it's secret.
- `SettingStorage` hides where a setting is kept: secret ones in the secret store, the rest in SQLite.
- Two generic commands read and update every setting. An update takes a list of changes, so settings that belong together are saved together.
- Each setting is owned by exactly one `SettingRules`, implemented by the module it belongs to. The owner normalizes values and checks the combined result before anything is written.
- Each setting is read on its own, so one that can't be read shows as unreadable and can still be replaced.
- **To add a setting:** a `SettingId` variant, its entry in `SettingId::ALL`, its rules, a form field, and its ID in the browser stub's lists. It needs no new command.
- The compiler doesn't notice a setting missing from `SettingId::ALL`. It would save but never be returned, so the form would always show it as unset.
- Plaid's environments share one client ID, but changing it only checks the selected environment. The other one's saved secret may no longer match, and its banks would then fail to sync.

## Saving

Saves are all or nothing, but the keyring can't join a database transaction. If a write fails, the service writes the earlier values back. One lock keeps saves from interleaving.

## Secrets

- Secret values only go through `SecretStore` with a typed `SecretKey`. On desktop that's the OS credential store.
- They never go in the database and never cross IPC back to the UI. A new secret crosses it once, when the user saves it. The UI only learns whether a secret is set, unset or unreadable.
- Bank access tokens are secrets too, keyed by connection ID. Only the bank provider reads them.
- Renaming a storage name or `SecretKey` orphans the saved value unless the change moves it. For an access token, that loses the bank connection.
