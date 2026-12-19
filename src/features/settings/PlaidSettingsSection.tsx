import { useState } from "react";
import { Check, KeyRound, RefreshCcw, Trash2 } from "lucide-react";
import type { PlaidSettings } from "../../gen/bindings";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { usePlaidMutations } from "../../hooks/use-plaid";
import { PlaidCredentialsForm } from "./PlaidCredentialsForm";

type PlaidSettingsSectionProps = {
    settings: PlaidSettings;
    onNotice: (message: string) => void;
};

const environmentLabels = {
    sandbox: "Sandbox",
    production: "Production",
};

function errorMessage(error: unknown) {
    return error instanceof Error ? error.message : undefined;
}

export function PlaidSettingsSection({ settings, onNotice }: PlaidSettingsSectionProps) {
    const [editing, setEditing] = useState(false);
    const [confirmingRemoval, setConfirmingRemoval] = useState(false);

    const mutations = usePlaidMutations();

    if (!settings.configured || editing) {
        return (
            <Card className="p-6">
                <div className="mb-6 flex items-center gap-3">
                    <span className="grid size-9 shrink-0 place-items-center rounded-lg border border-line-strong bg-raised text-fg-muted">
                        <KeyRound aria-hidden="true" className="size-4" />
                    </span>
                    <div>
                        <h3 className="text-sm font-medium text-fg">Plaid</h3>
                        <p className="mt-0.5 text-xs text-fg-muted">Your Plaid client ID and secret.</p>
                    </div>
                </div>

                <PlaidCredentialsForm
                    initialEnvironment={settings.environment ?? undefined}
                    saving={mutations.save.isPending}
                    error={errorMessage(mutations.save.error)}
                    onCancel={
                        editing
                            ? () => {
                                  setEditing(false);
                                  mutations.save.reset();
                              }
                            : undefined
                    }
                    onSave={(credentials) =>
                        mutations.save.mutate(credentials, {
                            onSuccess: () => {
                                setEditing(false);
                                onNotice("Plaid credentials saved");
                            },
                        })
                    }
                />
            </Card>
        );
    }

    function removeKeys() {
        mutations.clear.mutate(undefined, {
            onSuccess: () => {
                setConfirmingRemoval(false);
                onNotice("Plaid credentials removed");
            },
        });
    }

    return (
        <Card className="overflow-clip">
            <div className="flex items-center justify-between gap-3 px-6 py-5">
                <div className="flex items-center gap-3">
                    <span className="relative grid size-9 shrink-0 place-items-center rounded-lg border border-positive/15 bg-accent-soft text-positive">
                        <KeyRound aria-hidden="true" className="size-4" />
                    </span>
                    <div>
                        <h3 className="text-sm font-medium text-fg">Plaid</h3>
                        <p className="mt-0.5 flex items-center gap-1 text-xs text-positive">
                            Connected
                            <Check aria-hidden="true" className="size-3.5" />
                        </p>
                    </div>
                </div>
                <div className="flex items-center gap-1">
                    <Button variant="ghost" size="sm" icon={Trash2} onClick={() => setConfirmingRemoval(true)}>
                        Remove
                    </Button>
                    <Button variant="ghost" size="sm" icon={RefreshCcw} onClick={() => setEditing(true)}>
                        Replace
                    </Button>
                </div>
            </div>

            <dl className="divide-y divide-line/70 border-t border-line text-sm">
                {settings.environment && (
                    <div className="flex items-center justify-between gap-4 px-6 py-3.5">
                        <dt className="text-fg-muted">Environment</dt>
                        <dd className="text-fg">{environmentLabels[settings.environment]}</dd>
                    </div>
                )}
                {settings.clientId && (
                    <div className="flex items-center justify-between gap-4 px-6 py-3.5">
                        <dt className="text-fg-muted">Client ID</dt>
                        <dd className="min-w-0 font-mono text-[13px] break-all text-fg">{settings.clientId}</dd>
                    </div>
                )}
            </dl>

            {confirmingRemoval && (
                <ConfirmDialog
                    title="Remove Plaid credentials?"
                    confirmLabel="Remove credentials"
                    pendingLabel="Removing…"
                    destructive
                    pending={mutations.clear.isPending}
                    error={errorMessage(mutations.clear.error)}
                    onConfirm={removeKeys}
                    onCancel={() => {
                        setConfirmingRemoval(false);
                        mutations.clear.reset();
                    }}
                >
                    Kauri won&apos;t be able to connect or sync banks until you add them again.
                </ConfirmDialog>
            )}
        </Card>
    );
}
