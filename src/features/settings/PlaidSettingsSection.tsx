import { useState } from "react";
import { KeyRound, Landmark } from "lucide-react";
import type { PlaidSettings } from "../../gen/bindings";
import { usePlaidMutations } from "../../hooks/use-plaid";
import { BankConnections } from "./BankConnections";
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
    return (
        <section className="rounded-2xl border border-stone-200 bg-white p-6">
            <div className="mb-5 flex items-start gap-3">
                <div className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-emerald-50 text-emerald-900">
                    <Landmark aria-hidden="true" className="size-5" />
                </div>
                <div>
                    <h2 className="text-lg font-semibold text-stone-900">Bank connections</h2>
                    <p className="mt-1 text-sm text-stone-500">
                        Kauri uses Plaid to import transactions from your banks and cards.
                    </p>
                </div>
            </div>

            {settings.mode === "byok" ? (
                <ByokPlaidSettings settings={settings} onNotice={onNotice} />
            ) : (
                <ManagedPlaidSettings configured={settings.configured} />
            )}

            <BankConnections canConnect={settings.configured} onNotice={onNotice} />
        </section>
    );
}

function ManagedPlaidSettings({ configured }: { configured: boolean }) {
    return (
        <p className="rounded-xl bg-stone-50 px-4 py-3 text-sm text-stone-600">
            {configured
                ? "Plaid is set up for you. You're ready to connect your accounts."
                : "Bank connections aren't available yet."}
        </p>
    );
}

function ByokPlaidSettings({ settings, onNotice }: PlaidSettingsSectionProps) {
    const [editing, setEditing] = useState(false);
    const [confirmingRemoval, setConfirmingRemoval] = useState(false);

    const mutations = usePlaidMutations();

    if (!settings.configured || editing) {
        return (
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
                            onNotice("Plaid keys saved");
                        },
                    })
                }
            />
        );
    }

    function removeKeys() {
        mutations.clear.mutate(undefined, {
            onSuccess: () => {
                setConfirmingRemoval(false);
                onNotice("Plaid keys removed");
            },
        });
    }

    return (
        <div className="space-y-4">
            <dl className="grid gap-3 rounded-xl bg-stone-50 px-4 py-3 text-sm sm:grid-cols-[auto_1fr] sm:gap-x-8">
                <dt className="text-stone-500">Status</dt>
                <dd className="flex items-center gap-2 font-medium text-emerald-800">
                    <KeyRound aria-hidden="true" className="size-4" />
                    Keys saved
                </dd>
                {settings.environment && (
                    <>
                        <dt className="text-stone-500">Environment</dt>
                        <dd className="text-stone-800">{environmentLabels[settings.environment]}</dd>
                    </>
                )}
                {settings.clientIdHint && (
                    <>
                        <dt className="text-stone-500">Client ID</dt>
                        <dd className="font-mono text-stone-800">{settings.clientIdHint}</dd>
                    </>
                )}
            </dl>

            {mutations.clear.error && (
                <p role="alert" className="text-xs text-rose-700">
                    {errorMessage(mutations.clear.error)}
                </p>
            )}

            <div className="flex flex-wrap justify-end gap-2">
                {confirmingRemoval ? (
                    <>
                        <span className="self-center text-sm text-stone-600">Remove your Plaid keys?</span>
                        <button type="button" onClick={() => setConfirmingRemoval(false)} className="button-secondary">
                            Keep
                        </button>
                        <button
                            type="button"
                            onClick={removeKeys}
                            disabled={mutations.clear.isPending}
                            className="rounded-full bg-rose-800 px-5 py-2.5 text-sm font-medium text-white transition hover:bg-rose-700 disabled:opacity-50"
                        >
                            Remove keys
                        </button>
                    </>
                ) : (
                    <>
                        <button type="button" onClick={() => setConfirmingRemoval(true)} className="button-secondary">
                            Remove keys
                        </button>
                        <button type="button" onClick={() => setEditing(true)} className="button-primary">
                            Replace keys
                        </button>
                    </>
                )}
            </div>
        </div>
    );
}
