import { useState } from "react";
import type { ReactNode } from "react";
import { Check, CircleAlert, Landmark, Settings2, Unplug } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { providerLabels } from "../../domain/accounts";
import { lastSyncedLabel } from "../../domain/banks";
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
    const name = connection.institutionName ?? "Bank";
    const needsSignIn = connection.status === "reconnect_required";

    return (
        <Card className="overflow-clip">
            <header className="flex flex-wrap items-center justify-between gap-3 px-5 py-4">
                <div className="flex min-w-0 items-center gap-3.5">
                    <span className="grid size-11 shrink-0 place-items-center rounded-xl border border-line-strong bg-raised text-fg-muted">
                        <Landmark aria-hidden="true" className="size-4.5" />
                    </span>
                    <div className="min-w-0">
                        <h2 className="truncate text-[15px] font-semibold tracking-[-0.01em] text-fg">{name}</h2>
                        <div className="mt-1 flex flex-wrap items-center gap-1.5 text-xs">
                            {needsSignIn ? (
                                <span className="flex items-center gap-1 text-negative">
                                    Sign-in needed
                                    <CircleAlert aria-hidden="true" className="size-3.5" />
                                </span>
                            ) : (
                                <span className="flex items-center gap-1 text-positive">
                                    Connected
                                    <Check aria-hidden="true" className="size-3.5" />
                                </span>
                            )}
                            <span className="text-fg-muted">· {lastSyncedLabel(connection.lastSyncedAt)}</span>
                        </div>
                    </div>
                </div>
                <div className="flex items-center gap-1">
                    <Button variant="ghost" size="sm" icon={Settings2} onClick={onManage}>
                        Manage
                    </Button>
                    <DisconnectBank connection={connection} onNotice={onNotice} />
                </div>
            </header>
            {children}
        </Card>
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
            <Button variant="ghost" size="sm" icon={Unplug} onClick={() => setConfirming(true)}>
                Disconnect
            </Button>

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
