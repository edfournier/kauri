import { useState } from "react";
import { Landmark, PenLine, Plus } from "lucide-react";
import { Alert } from "../../components/ui/Alert";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { EmptyState } from "../../components/ui/EmptyState";
import { Page } from "../../components/ui/Page";
import { Skeleton } from "../../components/ui/Skeleton";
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
import { useConnectBank } from "../../hooks/use-connect-bank";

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
        <Page
            title="Accounts"
            description="The accounts your transactions come from."
            actions={
                <Button variant="primary" icon={Plus} onClick={startAdding} disabled={connectBank.busy}>
                    {connectBank.connecting ? "Connecting…" : "Add account"}
                </Button>
            }
        >
            {(loadError || connectBank.error) && (
                <Alert className="mb-4">{errorMessage(loadError) ?? connectBank.error}</Alert>
            )}

            {accounts.isPending || connections.isPending ? (
                <Card aria-label="Loading accounts" className="space-y-5 p-5">
                    {[0, 1, 2].map((row) => (
                        <div key={row} className="flex items-center gap-3">
                            <Skeleton className="size-8 rounded-lg" />
                            <Skeleton className="h-3.5 w-44" />
                            <Skeleton className="ml-auto h-3.5 w-20" />
                        </div>
                    ))}
                </Card>
            ) : !allAccounts.length && !banks.length ? (
                <EmptyState
                    icon={Landmark}
                    title="No accounts yet"
                    action={
                        <Button variant="primary" icon={Plus} onClick={startAdding} disabled={connectBank.busy}>
                            Add account
                        </Button>
                    }
                >
                    {canConnect
                        ? "Connect a bank to bring in its accounts, or add one yourself, like a cash wallet."
                        : "Add an account yourself, like a cash wallet, or add your Plaid credentials in Settings to connect a bank."}
                </EmptyState>
            ) : (
                <div className="space-y-4">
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
                                    <p className="px-5 pb-4 text-sm text-fg-muted">No accounts added from this bank.</p>
                                )}
                            </BankGroup>
                        );
                    })}

                    {manualAccounts.length > 0 && (
                        <Card className="overflow-clip">
                            {banks.length > 0 && (
                                <header className="flex items-center gap-3.5 px-5 py-4">
                                    <span className="grid size-11 shrink-0 place-items-center rounded-xl border border-line-strong bg-raised text-fg-muted">
                                        <PenLine aria-hidden="true" className="size-4.5" />
                                    </span>
                                    <div>
                                        <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-fg">Manual</h2>
                                        <p className="mt-1 text-xs text-fg-muted">Tracked by hand</p>
                                    </div>
                                </header>
                            )}
                            <AccountList accounts={manualAccounts} onEdit={editAccount} onDelete={setDeleting} />
                        </Card>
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
        </Page>
    );
}
