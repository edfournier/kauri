import { useState } from "react";
import { Plus, RefreshCw, Search } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { FilterPanel } from "../../components/ui/FilterPanel";
import { LoadError } from "../../components/ui/LoadError";
import { failedLoad } from "../../components/ui/failed-load";
import { MonthSwitcher } from "../../components/ui/MonthSwitcher";
import { Page } from "../../components/ui/Page";
import { counted } from "../../domain/text";
import type { TransactionFilters } from "../../domain/transactions";
import { categoryFilterFrom, categoryFilterOption, categoryFilterOptions } from "../../domain/transactions";
import type { FinanceTransaction, TransactionDetails } from "../../gen/bindings";
import { useAccounts } from "../../hooks/use-accounts";
import { useBankMutations } from "../../hooks/use-banks";
import { useCategories } from "../../hooks/use-categories";
import { notify } from "../../hooks/use-notices";
import { useTransactionMutations, useTransactions } from "../../hooks/use-transactions";
import { useTransactionStore } from "./transaction-store";
import { TransactionDialog } from "./TransactionDialog";
import { TransactionTable, TransactionTableSkeleton } from "./TransactionTable";
import { TransferLinkDialog } from "./TransferLinkDialog";

const directionOptions = [
    { value: "all", label: "Money in and out" },
    { value: "in", label: "Money in" },
    { value: "out", label: "Money out" },
];

const sourceOptions = [
    { value: "all", label: "All sources" },
    { value: "manual", label: "Manual" },
    { value: "plaid", label: "Plaid" },
    { value: "demo", label: "Example" },
];

export function TransactionsPage() {
    const month = useTransactionStore((state) => state.month);
    const query = useTransactionStore((state) => state.query);
    const direction = useTransactionStore((state) => state.direction);
    const source = useTransactionStore((state) => state.source);
    const category = useTransactionStore((state) => state.category);

    const setMonth = useTransactionStore((state) => state.setMonth);
    const setQuery = useTransactionStore((state) => state.setQuery);
    const setDirection = useTransactionStore((state) => state.setDirection);
    const setSource = useTransactionStore((state) => state.setSource);
    const setCategory = useTransactionStore((state) => state.setCategory);

    const [dialogOpen, setDialogOpen] = useState(false);
    const [editing, setEditing] = useState<FinanceTransaction>();
    const [deleting, setDeleting] = useState<FinanceTransaction>();
    const [linking, setLinking] = useState<FinanceTransaction>();

    const filters: TransactionFilters = {
        month,
        query,
        direction,
        source,
        category,
    };

    const transactions = useTransactions(filters);
    const categoriesQuery = useCategories();
    const categories = categoriesQuery.data ?? [];
    const accountsQuery = useAccounts();
    const accounts = accountsQuery.data ?? [];

    const loadFailure = failedLoad(transactions, categoriesQuery, accountsQuery);

    const mutations = useTransactionMutations();
    const { sync } = useBankMutations();

    function addTransaction(transaction: TransactionDetails) {
        mutations.create.mutate(transaction, {
            onSuccess: () => {
                setDialogOpen(false);
                notify.success("Transaction added");
            },
        });
    }

    function updateTransaction(transactionId: string, details: TransactionDetails) {
        mutations.update.mutate(
            { transactionId, details },
            {
                onSuccess: () => {
                    setEditing(undefined);
                    notify.success("Transaction saved");
                },
            },
        );
    }

    function deleteTransaction(transactionId: string) {
        mutations.remove.mutate(transactionId, {
            onSuccess: () => {
                setDeleting(undefined);
                notify.success("Transaction deleted");
            },
        });
    }

    function linkTransfer(transactionId: string, counterpartId: string) {
        mutations.linkTransfer.mutate(
            { transactionId, counterpartId },
            {
                onSuccess: () => {
                    setLinking(undefined);
                    notify.success("Transfer linked");
                },
            },
        );
    }

    function unlinkTransfer(transactionId: string) {
        mutations.unlinkTransfer.mutate(transactionId, {
            onSuccess: () => notify.success("Transfer unlinked"),
        });
    }

    return (
        <Page
            title="Transactions"
            description="Your manual entries and bank activity in one place."
            actions={
                <>
                    <Button
                        icon={RefreshCw}
                        iconClassName={sync.isPending ? "animate-spin" : ""}
                        onClick={() => sync.mutate()}
                        disabled={sync.isPending}
                    >
                        {sync.isPending ? "Syncing…" : "Sync"}
                    </Button>
                    <Button
                        variant="primary"
                        icon={Plus}
                        onClick={() => setDialogOpen(true)}
                        disabled={!accountsQuery.data || !categoriesQuery.data}
                    >
                        Add transaction
                    </Button>
                </>
            }
        >
            <FilterPanel>
                <div className="relative min-w-56 flex-1">
                    <Search
                        aria-hidden="true"
                        className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-fg-subtle"
                    />
                    <input
                        type="search"
                        aria-label="Search transactions"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="Search transactions"
                        className="form-input pl-10"
                    />
                </div>
                <MonthSwitcher value={month} onChange={setMonth} ariaLabel="Choose transaction month" />
                <FilterDropdown
                    value={direction}
                    options={directionOptions}
                    ariaLabel="Filter transactions by direction"
                    className="w-44"
                    noTopMargin
                    scrollable={false}
                    onChange={(value) => setDirection(value as TransactionFilters["direction"])}
                />
                <FilterDropdown
                    value={source}
                    options={sourceOptions}
                    ariaLabel="Filter transactions by source"
                    className="w-36"
                    noTopMargin
                    scrollable={false}
                    onChange={(value) => setSource(value as TransactionFilters["source"])}
                />
                <FilterDropdown
                    value={categoryFilterOption(category)}
                    options={categoryFilterOptions(categories)}
                    ariaLabel="Filter transactions by category"
                    className="w-44"
                    noTopMargin
                    onChange={(value) => setCategory(categoryFilterFrom(value))}
                />
            </FilterPanel>

            {loadFailure ? (
                <LoadError title="Couldn't load your transactions" failure={loadFailure} />
            ) : transactions.isPending ? (
                <TransactionTableSkeleton />
            ) : (
                <TransactionTable
                    accounts={accounts}
                    transactions={transactions.data ?? []}
                    categories={categories}
                    savingId={
                        mutations.classify.isPending
                            ? mutations.classify.variables?.transactionId
                            : mutations.unlinkTransfer.isPending
                              ? mutations.unlinkTransfer.variables
                              : undefined
                    }
                    onClassify={(transactionId, classification) =>
                        mutations.classify.mutate({ transactionId, classification })
                    }
                    onLinkTransfer={setLinking}
                    onUnlinkTransfer={unlinkTransfer}
                    onEdit={setEditing}
                    onDelete={setDeleting}
                />
            )}
            {!loadFailure && (
                <div className="mt-4 text-right text-xs text-fg-muted tabular-nums">
                    {counted(transactions.data?.length ?? 0, "transaction", "transactions")}
                </div>
            )}

            {dialogOpen && (
                <TransactionDialog
                    accounts={accounts}
                    categories={categories}
                    onClose={() => setDialogOpen(false)}
                    saving={mutations.create.isPending}
                    onSave={addTransaction}
                />
            )}
            {editing && (
                <TransactionDialog
                    accounts={accounts}
                    categories={categories}
                    transaction={editing}
                    saving={mutations.update.isPending}
                    onClose={() => setEditing(undefined)}
                    onSave={(details) => updateTransaction(editing.id, details)}
                />
            )}
            {deleting && (
                <ConfirmDialog
                    title="Delete this transaction?"
                    confirmLabel="Delete transaction"
                    pendingLabel="Deleting…"
                    pending={mutations.remove.isPending}
                    destructive
                    onConfirm={() => deleteTransaction(deleting.id)}
                    onCancel={() => setDeleting(undefined)}
                >
                    {deleting.transferCounterpart
                        ? `${deleting.description} will be deleted. Its other side stays as a one sided transfer.`
                        : `${deleting.description} will be deleted.`}
                </ConfirmDialog>
            )}
            {linking && (
                <TransferLinkDialog
                    transaction={linking}
                    accounts={accounts}
                    categories={categories}
                    linking={mutations.linkTransfer.isPending}
                    onLink={(counterpartId) => linkTransfer(linking.id, counterpartId)}
                    onClose={() => setLinking(undefined)}
                />
            )}
        </Page>
    );
}
