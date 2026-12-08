import { useEffect, useState } from "react";
import { usePlaidLink } from "react-plaid-link";
import { ChevronDown, Plus } from "lucide-react";
import type { BankAccount, BankAccountType, BankConnection } from "../../gen/bindings";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { formatMoney } from "../../domain/transactions";
import { useBankConnections, useBankMutations } from "../../hooks/use-banks";

type BankConnectionsProps = {
    canConnect: boolean;
    onNotice: (message: string) => void;
};

const accountTypeLabels: Record<BankAccountType, string> = {
    depository: "Bank account",
    credit: "Credit card",
    loan: "Loan",
    investment: "Investment",
    other: "Account",
};

function errorMessage(error: unknown) {
    return error instanceof Error ? error.message : undefined;
}

export function BankConnections({ canConnect, onNotice }: BankConnectionsProps) {
    const connections = useBankConnections();

    const hasConnections = (connections.data?.length ?? 0) > 0;
    if (!canConnect && !hasConnections) {
        return null;
    }

    return (
        <div className="mt-6 space-y-4 border-t border-stone-100 pt-6">
            <div className="flex flex-wrap items-start justify-between gap-3">
                <h3 className="text-sm font-semibold text-stone-900">Connected banks</h3>
                {canConnect && <ConnectBankButton onNotice={onNotice} />}
            </div>

            {connections.error ? (
                <p role="alert" className="text-sm text-rose-700">
                    {connections.error.message}
                </p>
            ) : !connections.data ? (
                <p className="text-sm text-stone-500">Loading banks…</p>
            ) : hasConnections ? (
                <ul className="space-y-3">
                    {connections.data.map((connection) => (
                        <ConnectionCard key={connection.id} connection={connection} onNotice={onNotice} />
                    ))}
                </ul>
            ) : (
                <p className="rounded-xl bg-stone-50 px-4 py-3 text-sm text-stone-600">
                    No banks connected yet. Connect one to start importing transactions.
                </p>
            )}
        </div>
    );
}

function ConnectBankButton({ onNotice }: { onNotice: (message: string) => void }) {
    const [linkToken, setLinkToken] = useState<string | null>(null);
    const [linkError, setLinkError] = useState<string>();

    const mutations = useBankMutations();

    const { open, ready } = usePlaidLink({
        token: linkToken,
        onSuccess: (publicToken, metadata) => {
            setLinkToken(null);
            if (!publicToken) {
                setLinkError("Plaid didn't finish connecting the bank. Try connecting again.");
                return;
            }

            const link = {
                publicToken,
                institutionId: metadata.institution?.institution_id,
                institutionName: metadata.institution?.name,
            };
            mutations.connect.mutate(link, {
                onSuccess: (connection) => onNotice(`Connected ${connection.institutionName ?? "your bank"}`),
            });
        },
        onExit: (error) => {
            setLinkToken(null);
            if (error) {
                setLinkError(error.display_message ?? error.error_message);
            }
        },
    });

    useEffect(() => {
        if (linkToken && ready) {
            open();
        }
    }, [linkToken, ready, open]);

    function start() {
        setLinkError(undefined);
        mutations.connect.reset();
        mutations.linkToken.mutate(undefined, {
            onSuccess: (token) => setLinkToken(token.linkToken),
        });
    }

    const busy = mutations.linkToken.isPending || linkToken !== null || mutations.connect.isPending;
    const error = linkError ?? errorMessage(mutations.linkToken.error) ?? errorMessage(mutations.connect.error);

    return (
        <div className="flex flex-col items-end gap-2">
            <button
                type="button"
                onClick={start}
                disabled={busy}
                className="button-primary flex items-center gap-2 disabled:opacity-50"
            >
                <Plus aria-hidden="true" className="size-4" />
                {mutations.connect.isPending ? "Connecting…" : "Connect a bank"}
            </button>
            {error && (
                <p role="alert" className="max-w-xs text-right text-xs text-rose-700">
                    {error}
                </p>
            )}
        </div>
    );
}

type ConnectionCardProps = {
    connection: BankConnection;
    onNotice: (message: string) => void;
};

function ConnectionCard({ connection, onNotice }: ConnectionCardProps) {
    const [expanded, setExpanded] = useState(false);

    const accountsId = `bank-accounts-${connection.id}`;
    const accountCount = connection.accounts.length;

    return (
        <li className="rounded-xl border border-stone-200">
            <button
                type="button"
                onClick={() => setExpanded((open) => !open)}
                aria-expanded={expanded}
                aria-controls={accountsId}
                className="flex w-full items-center justify-between gap-3 rounded-xl px-4 py-3 text-left transition hover:bg-stone-50"
            >
                <span className="flex items-center gap-2">
                    <span className="font-medium text-stone-900">{connection.institutionName ?? "Bank"}</span>
                    {connection.environment === "sandbox" && (
                        <span className="rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-800">
                            Sandbox
                        </span>
                    )}
                </span>
                <span className="flex items-center gap-2 text-sm text-stone-500">
                    {accountCount === 1 ? "1 account" : `${accountCount} accounts`}
                    <ChevronDown
                        aria-hidden="true"
                        className={`size-4 transition-transform ${expanded ? "rotate-180" : ""}`}
                    />
                </span>
            </button>
            {expanded && (
                <div id={accountsId} className="mx-4 border-t border-stone-100 pb-3">
                    <ul className="divide-y divide-stone-100">
                        {connection.accounts.map((account) => (
                            <AccountRow key={account.id} account={account} />
                        ))}
                    </ul>
                    <DisconnectBank connection={connection} onNotice={onNotice} />
                </div>
            )}
        </li>
    );
}

function DisconnectBank({ connection, onNotice }: ConnectionCardProps) {
    const [confirming, setConfirming] = useState(false);

    const { disconnect } = useBankMutations();
    const name = connection.institutionName ?? "this bank";

    function confirmDisconnect() {
        disconnect.mutate(connection.id, {
            onSuccess: (result) => {
                setConfirming(false);
                onNotice(
                    result.removedFromPlaid
                        ? `Disconnected ${name}`
                        : `Disconnected ${name}. Plaid may still list it in your dashboard.`,
                );
            },
        });
    }

    return (
        <div className="mt-2 flex justify-end border-t border-stone-100 pt-3">
            <button type="button" onClick={() => setConfirming(true)} className="button-secondary">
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
                    Kauri will stop importing from its accounts and remove them from this list.
                </ConfirmDialog>
            )}
        </div>
    );
}

function AccountRow({ account }: { account: BankAccount }) {
    return (
        <li className="flex items-center justify-between gap-3 py-2 text-sm">
            <div>
                <p className="text-stone-800">
                    {account.name}
                    {account.mask && <span className="ml-2 font-mono text-stone-400">••{account.mask}</span>}
                </p>
                <p className="text-xs text-stone-500">{accountTypeLabels[account.accountType]}</p>
            </div>
            {account.currentBalanceCents != null && (
                <p className="font-medium text-stone-900 tabular-nums">{formatMoney(account.currentBalanceCents)}</p>
            )}
        </li>
    );
}
