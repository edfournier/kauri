import { useState } from "react";
import { Toast } from "../../components/ui/Toast";
import type { Notice } from "../../domain/notices";
import type { FinanceTransaction, NewTransaction } from "../../gen/bindings";
import type { TransactionFilters } from "../../domain/transactions";
import { syncNotice } from "../../domain/banks";
import { useBankMutations } from "../../hooks/use-banks";
import { useAccounts } from "../../hooks/use-accounts";
import { useCategories } from "../../hooks/use-categories";
import { useTransactionMutations, useTransactions } from "../../hooks/use-transactions";
import { useTransactionStore } from "./transaction-store";
import { TransactionDialog } from "./TransactionDialog";
import { TransactionTable } from "./TransactionTable";
import { TransferLinkDialog } from "./TransferLinkDialog";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { CalendarPicker } from "../../components/ui/CalendarPicker";
import { FilterPanel } from "../../components/ui/FilterPanel";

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
        <main className="min-h-screen w-full px-3 py-5 text-stone-900 sm:px-5 lg:px-6 lg:py-8">
            <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <div>
                    <h1 className="mt-1 text-3xl font-semibold tracking-tight">Transactions</h1>
                    <p className="mt-2 text-sm text-stone-500">Your manual entries and bank activity in one place.</p>
                </div>
                <div className="flex flex-wrap gap-2">
                    <button
                        onClick={syncTransactions}
                        disabled={sync.isPending}
                        className="button-secondary disabled:opacity-50"
                    >
                        {sync.isPending ? "Syncing…" : "↻ Sync"}
                    </button>
                    <button onClick={() => setDialogOpen(true)} className="button-primary">
                        + Add transaction
                    </button>
                </div>
            </header>

            <FilterPanel>
                <label className="block text-xs font-medium text-stone-600">
                    Search
                    <input
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="Description, merchant, account"
                        className="form-input mt-2 h-11"
                    />
                </label>
                <label className="block text-xs font-medium text-stone-600">
                    Month
                    <div className="mt-2">
                        <CalendarPicker
                            mode="month"
                            value={month}
                            onChange={setMonth}
                            ariaLabel="Choose transaction month"
                        />
                    </div>
                </label>
                <label className="block text-xs font-medium text-stone-600">
                    Direction
                    <div className="mt-2">
                        <FilterDropdown
                            value={direction}
                            options={directionOptions}
                            ariaLabel="Filter transactions by direction"
                            noTopMargin
                            scrollable={false}
                            onChange={(value) => setDirection(value as TransactionFilters["direction"])}
                        />
                    </div>
                </label>
                <label className="block text-xs font-medium text-stone-600">
                    Source
                    <div className="mt-2">
                        <FilterDropdown
                            value={source}
                            options={sourceOptions}
                            ariaLabel="Filter transactions by source"
                            noTopMargin
                            scrollable={false}
                            onChange={(value) => setSource(value as TransactionFilters["source"])}
                        />
                    </div>
                </label>
                <label className="block text-xs font-medium text-stone-600">
                    Category
                    <div className="mt-2">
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
                            noTopMargin
                            onChange={setCategoryId}
                        />
                    </div>
                </label>
            </FilterPanel>

            {error && (
                <div
                    role="alert"
                    className="mb-4 rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-900"
                >
                    {error instanceof Error ? error.message : String(error)}
                </div>
            )}
            {transactions.isPending ? (
                <div className="rounded-2xl border border-stone-200 bg-white px-6 py-16 text-center text-sm text-stone-500">
                    Loading transactions…
                </div>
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
            <div className="mt-3 text-right text-xs text-stone-400">{transactions.data?.length ?? 0} transactions</div>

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
        </main>
    );
}
