import { useState } from "react";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { Toast } from "../../components/ui/Toast";
import type { Notice } from "../../domain/notices";
import { counted } from "../../domain/text";
import { syncNotice } from "../../domain/banks";
import type { Account, AccountDetails, BankAccountChanges, BankConnection } from "../../gen/bindings";
import { useAccountMutations, useAccounts } from "../../hooks/use-accounts";
import { useBankConnections, useBankMutations } from "../../hooks/use-banks";
import { usePlaidSettings } from "../../hooks/use-plaid";
import { AccountDialog } from "./AccountDialog";
import { AccountList } from "./AccountList";
import { AddAccountMethodDialog } from "./AddAccountMethodDialog";
import { BankAccountPicker } from "./BankAccountPicker";
import { BankGroup } from "./BankGroup";
import { useConnectBank } from "./use-connect-bank";

type Editing = { mode: "add" } | { mode: "edit"; account: Account };

type Picking = { connection: BankConnection; afterConnect: boolean };

function errorMessage(error: unknown) {
    return error instanceof Error ? error.message : undefined;
}

function bankName(connection: BankConnection) {
    return connection.institutionName ?? "your bank";
}

export function AccountsPage() {
    const accounts = useAccounts();
    const connections = useBankConnections();
    const plaidSettings = usePlaidSettings();
    const mutations = useAccountMutations();
    const { updateAccounts, sync } = useBankMutations();

    const [choosingMethod, setChoosingMethod] = useState(false);
    const [editing, setEditing] = useState<Editing>();
    const [picking, setPicking] = useState<Picking>();
    const [deleting, setDeleting] = useState<Account>();
    const [toast, setToast] = useState<Notice>();
    const notify = (message: string) => setToast({ message });

    const connectBank = useConnectBank((connection) => setPicking({ connection, afterConnect: true }));

    const canConnect = plaidSettings.data?.configured ?? false;
    const saveMutation = editing?.mode === "edit" ? mutations.update : mutations.create;

    function startAdding() {
        if (canConnect) {
            setChoosingMethod(true);
        } else {
            setEditing({ mode: "add" });
        }
    }

    function editAccount(account: Account) {
        setEditing({ mode: "edit", account });
    }

    function closeDialog() {
        setEditing(undefined);
        mutations.create.reset();
        mutations.update.reset();
    }

    function save(details: AccountDetails) {
        const onSuccess = () => {
            closeDialog();
            notify(editing?.mode === "edit" ? "Account saved" : "Account added");
        };

        if (editing?.mode === "edit") {
            mutations.update.mutate({ accountId: editing.account.id, changes: details }, { onSuccess });
        } else {
            mutations.create.mutate(details, { onSuccess });
        }
    }

    function closePicker() {
        setPicking(undefined);
        updateAccounts.reset();
    }

    function skipPicking() {
        if (picking?.afterConnect) {
            notify(`Connected ${bankName(picking.connection)}`);
        }
        closePicker();
    }

    function saveBankAccounts(changes: BankAccountChanges) {
        if (!picking) {
            return;
        }
        const { connection, afterConnect } = picking;
        updateAccounts.mutate(
            { connectionId: connection.id, changes },
            {
                onSuccess: (added) => {
                    const count = counted(added.length, "account", "accounts");
                    notify(
                        afterConnect
                            ? `Added ${count} from ${bankName(connection)}`
                            : `Saved accounts from ${bankName(connection)}`,
                    );
                    closePicker();
                    if (added.length > 0) {
                        sync.mutate(undefined, {
                            onSuccess: (result) => setToast(syncNotice(result)),
                            onError: (error) =>
                                setToast({
                                    message: `Couldn't sync: ${errorMessage(error) ?? "something went wrong"}`,
                                    variant: "error",
                                }),
                        });
                    }
                },
            },
        );
    }

    function confirmDelete() {
        if (!deleting) {
            return;
        }
        mutations.remove.mutate(deleting.id, {
            onSuccess: () => {
                setDeleting(undefined);
                notify("Account deleted");
            },
        });
    }

    const banks = connections.data ?? [];
    const allAccounts = accounts.data ?? [];
    const bankIds = new Set(banks.map((connection) => connection.id));
    const manualAccounts = allAccounts.filter((account) => !account.link || !bankIds.has(account.link.connectionId));
    const loadError = accounts.error ?? connections.error;

    return (
        <main className="min-h-screen w-full px-3 py-5 text-stone-900 sm:px-5 lg:px-6 lg:py-8">
            <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <div>
                    <h1 className="mt-1 text-3xl font-semibold tracking-tight">Accounts</h1>
                    <p className="mt-2 text-sm text-stone-500">The accounts your transactions come from.</p>
                </div>
                <button
                    onClick={startAdding}
                    disabled={connectBank.busy}
                    className="button-primary disabled:opacity-50"
                >
                    {connectBank.connecting ? "Connecting…" : "+ Add account"}
                </button>
            </header>

            {(loadError || connectBank.error) && (
                <div
                    role="alert"
                    className="mb-4 rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-900"
                >
                    {errorMessage(loadError) ?? connectBank.error}
                </div>
            )}

            {accounts.isPending || connections.isPending ? (
                <div className="rounded-2xl border border-stone-200 bg-white px-6 py-16 text-center text-sm text-stone-500">
                    Loading accounts…
                </div>
            ) : !allAccounts.length && !banks.length ? (
                <div className="rounded-2xl border border-stone-200 bg-white px-6 py-16 text-center">
                    <div className="text-sm font-semibold text-stone-800">No accounts yet</div>
                    <p className="mx-auto mt-2 text-sm leading-6 text-stone-500">
                        {canConnect
                            ? "Connect a bank to bring in its accounts, or add one yourself, like a cash wallet."
                            : "Add an account yourself, like a cash wallet, or add Plaid keys in Settings to connect a bank."}
                    </p>
                </div>
            ) : (
                <div className="space-y-5">
                    {banks.map((connection) => {
                        const bankAccounts = allAccounts.filter(
                            (account) => account.link?.connectionId === connection.id,
                        );
                        return (
                            <BankGroup
                                key={connection.id}
                                connection={connection}
                                onManage={() => setPicking({ connection, afterConnect: false })}
                                onNotice={notify}
                            >
                                {bankAccounts.length ? (
                                    <AccountList accounts={bankAccounts} onEdit={editAccount} />
                                ) : (
                                    <p className="px-5 py-4 text-sm text-stone-500">
                                        No accounts added from this bank.
                                    </p>
                                )}
                            </BankGroup>
                        );
                    })}

                    {manualAccounts.length > 0 && (
                        <section className="rounded-2xl border border-stone-200 bg-white">
                            {banks.length > 0 && <h2 className="px-5 py-4 font-semibold text-stone-900">Manual</h2>}
                            <AccountList accounts={manualAccounts} onEdit={editAccount} onDelete={setDeleting} />
                        </section>
                    )}
                </div>
            )}

            {choosingMethod && (
                <AddAccountMethodDialog
                    onClose={() => setChoosingMethod(false)}
                    onManual={() => {
                        setChoosingMethod(false);
                        setEditing({ mode: "add" });
                    }}
                    onPlaid={() => {
                        setChoosingMethod(false);
                        connectBank.start();
                    }}
                />
            )}

            {editing && (
                <AccountDialog
                    account={editing.mode === "edit" ? editing.account : undefined}
                    saving={saveMutation.isPending}
                    error={errorMessage(saveMutation.error)}
                    onClose={closeDialog}
                    onSave={save}
                />
            )}

            {picking && (
                <BankAccountPicker
                    connection={picking.connection}
                    accounts={allAccounts}
                    afterConnect={picking.afterConnect}
                    saving={updateAccounts.isPending}
                    error={errorMessage(updateAccounts.error)}
                    onSkip={skipPicking}
                    onSave={saveBankAccounts}
                />
            )}

            {deleting && (
                <ConfirmDialog
                    title={`Delete ${deleting.name}?`}
                    confirmLabel="Delete account"
                    pendingLabel="Deleting…"
                    destructive
                    pending={mutations.remove.isPending}
                    error={errorMessage(mutations.remove.error)}
                    onConfirm={confirmDelete}
                    onCancel={() => {
                        setDeleting(undefined);
                        mutations.remove.reset();
                    }}
                >
                    This also deletes all of its transactions
                    {deleting.link ? ", and Kauri stops importing it from your bank" : ""}. This can't be undone.
                </ConfirmDialog>
            )}

            {toast && <Toast {...toast} onClose={() => setToast(undefined)} />}
        </main>
    );
}
