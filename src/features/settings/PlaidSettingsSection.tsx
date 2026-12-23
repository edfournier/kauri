import { useState } from "react";
import type { SyntheticEvent } from "react";
import { Check, KeyRound, Trash2 } from "lucide-react";
import type { PlaidEnvironment, Setting, SettingChange } from "../../gen/bindings";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { Field } from "../../components/ui/Field";
import { SegmentedControl } from "../../components/ui/SegmentedControl";
import {
    findSetting,
    plaidConfigured,
    plaidEnvironment,
    plaidEnvironmentLabel,
    plaidEnvironments,
    plaidSecretId,
    plaidSettingIds,
    settingValue,
} from "../../domain/settings";
import { notify } from "../../hooks/use-notices";
import { useSettingMutations } from "../../hooks/use-settings";

type PlaidSettingsSectionProps = {
    settings: Setting[];
};

type PlaidDraft = {
    environment: PlaidEnvironment;
    clientId: string;
    secret: string;
};

function savedDraft(settings: Setting[]): PlaidDraft {
    return {
        environment: plaidEnvironment(settings) ?? "sandbox",
        clientId: settingValue(settings, "plaidClientId") ?? "",
        secret: "",
    };
}

export function PlaidSettingsSection({ settings }: PlaidSettingsSectionProps) {
    const [draft, setDraft] = useState(() => savedDraft(settings));
    const [confirmingRemoval, setConfirmingRemoval] = useState(false);

    const { update } = useSettingMutations();

    const label = plaidEnvironmentLabel(draft.environment);
    const secretId = plaidSecretId(draft.environment);
    const secretState = findSetting(settings, secretId)?.state.kind;
    const switching = draft.environment !== plaidEnvironment(settings);
    const clientId = draft.clientId.trim();
    const secret = draft.secret.trim();

    const changes: SettingChange[] = [];
    if (switching) {
        changes.push({ id: "plaidEnvironment", value: draft.environment });
    }
    if (clientId !== (settingValue(settings, "plaidClientId") ?? "")) {
        changes.push({ id: "plaidClientId", value: clientId });
    }
    if (secret) {
        changes.push({ id: secretId, value: secret });
    }

    const saved = savedDraft(settings);
    const dirty = draft.environment !== saved.environment || draft.clientId !== saved.clientId || draft.secret !== "";
    const canSave = changes.length > 0 && clientId !== "" && (!switching || secret !== "");
    const configured = plaidConfigured(settings);
    const anySet = plaidSettingIds.some((id) => findSetting(settings, id)?.state.kind !== "unset");

    const secretHint = switching
        ? `Enter your ${label} secret to use ${label}.`
        : secretState === "unreadable"
          ? "Couldn't read the saved secret. Enter it again."
          : secretState === "set"
            ? "Leave blank to keep the saved secret."
            : undefined;

    function change(changes: Partial<PlaidDraft>) {
        setDraft((current) => ({ ...current, ...changes }));
    }

    function save(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!canSave) {
            return;
        }

        update.mutate(changes, {
            onSuccess: (updated) => {
                setDraft(savedDraft(updated));
                notify.success("Plaid settings saved");
            },
        });
    }

    function removeKeys() {
        update.mutate(
            plaidSettingIds.map((id) => ({ id })),
            {
                onSuccess: (updated) => {
                    setConfirmingRemoval(false);
                    setDraft(savedDraft(updated));
                    notify.success("Plaid credentials removed");
                },
            },
        );
    }

    return (
        <Card className="overflow-clip">
            <div className="flex items-center gap-3 px-6 py-5">
                <span
                    className={`grid size-9 shrink-0 place-items-center rounded-lg border ${configured ? "border-positive/15 bg-accent-soft text-positive" : "border-line-strong bg-raised text-fg-muted"}`}
                >
                    <KeyRound aria-hidden="true" className="size-4" />
                </span>
                <div>
                    <h3 className="text-sm font-medium text-fg">Plaid</h3>
                    {configured ? (
                        <p className="mt-0.5 flex items-center gap-1 text-xs text-positive">
                            Connected
                            <Check aria-hidden="true" className="size-3.5" />
                        </p>
                    ) : (
                        <p className="mt-0.5 text-xs text-fg-muted">Your Plaid environment, client ID and secret.</p>
                    )}
                </div>
            </div>

            <form onSubmit={save} className="space-y-5 border-t border-line px-6 py-5">
                <div className="max-w-xs">
                    <span className="mb-2 block text-[13px] font-medium text-fg-muted">Environment</span>
                    <SegmentedControl
                        value={draft.environment}
                        options={plaidEnvironments}
                        ariaLabel="Plaid environment"
                        onChange={(environment) => change({ environment, secret: "" })}
                    />
                </div>

                <div className="grid gap-4 sm:grid-cols-2">
                    <Field label="Client ID">
                        <input
                            autoComplete="off"
                            spellCheck={false}
                            value={draft.clientId}
                            onChange={(event) => change({ clientId: event.target.value })}
                            className="form-input font-mono"
                        />
                    </Field>
                    <Field label={`${label} secret`} hint={secretHint}>
                        <input
                            type="password"
                            autoComplete="off"
                            spellCheck={false}
                            value={draft.secret}
                            placeholder={!switching && secretState === "set" ? "••••••••" : undefined}
                            onChange={(event) => change({ secret: event.target.value })}
                            className="form-input font-mono"
                        />
                    </Field>
                </div>

                <div className="flex items-center justify-between gap-2 border-t border-line pt-5">
                    <div>
                        {anySet && (
                            <Button
                                variant="ghost"
                                size="sm"
                                icon={Trash2}
                                onClick={() => setConfirmingRemoval(true)}
                                disabled={update.isPending}
                            >
                                Remove credentials
                            </Button>
                        )}
                    </div>
                    <div className="flex items-center gap-2">
                        {dirty && (
                            <Button
                                variant="ghost"
                                size="sm"
                                onClick={() => setDraft(saved)}
                                disabled={update.isPending}
                            >
                                Discard changes
                            </Button>
                        )}
                        <Button type="submit" variant="primary" disabled={!canSave || update.isPending}>
                            {update.isPending ? "Saving…" : "Save"}
                        </Button>
                    </div>
                </div>
            </form>

            {confirmingRemoval && (
                <ConfirmDialog
                    title="Remove Plaid credentials?"
                    confirmLabel="Remove credentials"
                    pendingLabel="Removing…"
                    destructive
                    pending={update.isPending}
                    onConfirm={removeKeys}
                    onCancel={() => setConfirmingRemoval(false)}
                >
                    Kauri won&apos;t be able to connect or sync banks until you add them again.
                </ConfirmDialog>
            )}
        </Card>
    );
}
