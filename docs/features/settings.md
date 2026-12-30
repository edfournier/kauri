# Settings

For how settings are stored, see [Settings and secrets](../architecture/settings-secrets.md).

## Plaid Credentials

- Users bring their own Plaid keys: an environment, a client ID and a secret. These are the only settings today.
- Each environment has its own secret, and the secret field is for the selected one. Switching environment always asks for its secret and saves both together.
- Plaid counts as configured once all three are set. Until then, Add account doesn't offer it.
- When a change leaves the selected environment with a client ID and a secret, Kauri checks them with Plaid first and saves only if Plaid accepts them. An incomplete setup saves without a check.
- Remove credentials clears all of them, in both environments. Banks stay connected but can't sync until the keys are added again.

## The Form

- Each section is one form with one Save. Its fields are always editable, with no separate edit mode.
- Save sends only what changed, and Discard changes goes back to the saved values.
- The client ID isn't a secret, so it's shown in full. A saved secret shows as a placeholder, and leaving it blank keeps it.

## Pitfalls

- Both environments share the client ID, but changing it only checks the selected environment. The other one's saved secret may no longer match, and its banks would then fail to sync.
- A blank secret field means "unchanged", not "clear it".
- Connected banks keep the environment they were connected in, so changing the selected one must not break them. The secrets of other environments stay saved for that reason.
