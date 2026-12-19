import { useState } from "react";
import { Plus, RefreshCw, Search } from "lucide-react";
import { Alert } from "../../components/ui/Alert";
import { Button } from "../../components/ui/Button";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { FilterPanel } from "../../components/ui/FilterPanel";
import { MonthSwitcher } from "../../components/ui/MonthSwitcher";
import { Page } from "../../components/ui/Page";
import { Toast } from "../../components/ui/Toast";
import { syncNotice } from "../../domain/banks";
import type { Notice } from "../../domain/notices";
import { counted } from "../../domain/text";
import type { TransactionFilters } from "../../domain/transactions";
import type { FinanceTransaction, NewTransaction } from "../../gen/bindings";
import { useAccounts } from "../../hooks/use-accounts";
import { useBankMutations } from "../../hooks/use-banks";
import { useCategories } from "../../hooks/use-categories";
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
    const categoryId = useTransactionStore((state) => state.categoryId);

    const setMonth = useTransactionStore((state) => state.setMonth);
    const setQuery = useTransactionStore((state) => state.setQuery);
    const setDirection = useTransactionStore((state) => state.setDirection);
    const setSource = useTransactionStore((state) => state.setSource);
    const setCategoryId = useTransactionStore((state) => state.setCategoryId);

    const [dialogOpen, setDialogOpen] = useState(false);
    const [linking, setLinking] = useState<FinanceTransaction>();
    const [toast, setToast] = useState<Notice>();

    const filters: TransactionFilters = {
        month,
        query,
        direction,
        source,
        categoryId,
    };

    const transactions = useTransactions(filters);
    const categoriesQuery = useCategories();
    const categories = categoriesQuery.data ?? [];
    const accountsQuery = useAccounts();
    const accounts = accountsQuery.data ?? [];

    const mutations = useTransactionMutations();
    const { sync } = useBankMutations();

    function addTransaction(transaction: NewTransaction) {
        mutations.create.mutate(transaction, {
            onSuccess: () => {
                setDialogOpen(false);
                setToast({ message: "Transaction added" });
            },
        });
    }

    function openTransferLink(transaction: FinanceTransaction) {
        mutations.linkTransfer.reset();
        setLinking(transaction);
    }

    function linkTransfer(transactionId: string, counterpartId: string) {
        mutations.linkTransfer.mutate(
            { transactionId, counterpartId },
            {
                onSuccess: () => {
                    setLinking(undefined);
                    setToast({ message: "Transfer linked" });
                },
            },
        );
    }

    function unlinkTransfer(transactionId: string) {
        mutations.unlinkTransfer.mutate(transactionId, {
            onSuccess: () => setToast({ message: "Transfer unlinked" }),
        });
    }

    function syncTransactions() {
        sync.mutate(undefined, {
            onSuccess: (result) => setToast(syncNotice(result)),
        });
    }

    const error =
        transactions.error ??
        categoriesQuery.error ??
        accountsQuery.error ??
        mutations.create.error ??
        mutations.classify.error ??
        mutations.unlinkTransfer.error ??
        sync.error;

    return (
        <Page
            title="Transactions"
            description="Your manual entries and bank activity in one place."
            actions={
                <>
                    <Button
                        icon={RefreshCw}
                        iconClassName={sync.isPending ? "animate-spin" : ""}
                        onClick={syncTransactions}
                        disabled={sync.isPending}
                    >
                        {sync.isPending ? "Syncing…" : "Sync"}
                    </Button>
                    <Button variant="primary" icon={Plus} onClick={() => setDialogOpen(true)}>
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
                    value={categoryId}
                    options={[
                        { value: "all", label: "All categories" },
                        ...categories.map((category) => ({
                            value: category.id,
                            label: category.kind === "income" ? `${category.name} (income)` : category.name,
                        })),
                    ]}
                    ariaLabel="Filter transactions by category"
                    className="w-44"
                    noTopMargin
                    onChange={setCategoryId}
                />
            </FilterPanel>

            {error && <Alert className="mb-4">{error instanceof Error ? error.message : String(error)}</Alert>}

            {transactions.isPending ? (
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
                    onLinkTransfer={openTransferLink}
                    onUnlinkTransfer={unlinkTransfer}
                />
            )}
            <div className="mt-4 text-right text-xs text-fg-muted tabular-nums">
                {counted(transactions.data?.length ?? 0, "transaction", "transactions")}
            </div>

            {dialogOpen && (
                <TransactionDialog
                    accounts={accounts}
                    categories={categories}
                    onClose={() => setDialogOpen(false)}
                    onSave={addTransaction}
                />
            )}
            {linking && (
                <TransferLinkDialog
                    transaction={linking}
                    accounts={accounts}
                    categories={categories}
                    linking={mutations.linkTransfer.isPending}
                    error={mutations.linkTransfer.error}
                    onLink={(counterpartId) => linkTransfer(linking.id, counterpartId)}
                    onClose={() => setLinking(undefined)}
                />
            )}
            {toast && <Toast {...toast} onClose={() => setToast(undefined)} />}
        </Page>
    );
}
