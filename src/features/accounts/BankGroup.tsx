import { useState } from "react";
import type { ReactNode } from "react";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { providerLabels } from "../../domain/accounts";
import type { BankConnection } from "../../gen/bindings";
import { useBankMutations } from "../../hooks/use-banks";

type BankGroupProps = {
    connection: BankConnection;
    children: ReactNode;
    onManage: () => void;
    onNotice: (message: string) => void;
};

function errorMessage(error: unknown) {
    return error instanceof Error ? error.message : undefined;
}

export function BankGroup({ connection, children, onManage, onNotice }: BankGroupProps) {
    return (
        <section className="rounded-2xl border border-stone-200 bg-white">
            <header className="flex flex-wrap items-center justify-between gap-3 px-5 py-4">
                <div className="flex flex-wrap items-center gap-2">
                    <h2 className="font-semibold text-stone-900">{connection.institutionName ?? "Bank"}</h2>
                    {connection.provider.kind === "plaid" && connection.provider.environment === "sandbox" && (
                        <span className="rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-800">
                            Sandbox
                        </span>
                    )}
                    {connection.status === "reconnect_required" && (
                        <span className="rounded-full bg-rose-50 px-2 py-0.5 text-xs font-medium text-rose-800">
                            Sign-in needed
                        </span>
                    )}
                </div>
                <div className="flex items-center gap-1">
                    <button
                        type="button"
                        onClick={onManage}
                        className="rounded-full px-3 py-1.5 text-sm font-medium text-stone-500 hover:bg-stone-100 hover:text-stone-800"
                    >
                        Manage
                    </button>
                    <DisconnectBank connection={connection} onNotice={onNotice} />
                </div>
            </header>
            {children}
        </section>
    );
}

function DisconnectBank({ connection, onNotice }: Pick<BankGroupProps, "connection" | "onNotice">) {
    const [confirming, setConfirming] = useState(false);

    const { disconnect } = useBankMutations();
    const name = connection.institutionName ?? "this bank";

    function confirmDisconnect() {
        disconnect.mutate(connection.id, {
            onSuccess: (result) => {
                setConfirming(false);
                onNotice(
                    result.removedFromProvider
                        ? `Disconnected ${name}`
                        : `Disconnected ${name}. ${providerLabels[connection.provider.kind]} may still list it in your dashboard.`,
                );
            },
        });
    }

    return (
        <>
            <button
                type="button"
                onClick={() => setConfirming(true)}
                className="rounded-full px-3 py-1.5 text-sm font-medium text-stone-500 hover:bg-stone-100 hover:text-stone-800"
            >
                Disconnect
            </button>

            {confirming && (
                <ConfirmDialog
                    title={`Disconnect ${name}?`}
                    confirmLabel="Disconnect"
                    pendingLabel="Disconnecting…"
                    destructive
                    pending={disconnect.isPending}
                    error={errorMessage(disconnect.error)}
                    onConfirm={confirmDisconnect}
                    onCancel={() => {
                        setConfirming(false);
                        disconnect.reset();
                    }}
                >
                    Kauri will stop importing from this bank. Its accounts and their transactions stay in Kauri as
                    unlinked accounts.
                </ConfirmDialog>
            )}
        </>
    );
}
