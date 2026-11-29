import { useMemo, useState } from "react";
import { Toast } from "../../components/ui/Toast";
import type { NewTransaction, TransactionFilters } from "../../domain/transactions";
import { useCategories } from "../../hooks/use-categories";
import { useTransactionMutations, useTransactions } from "../../hooks/use-transactions";
import { useTransactionStore } from "./transaction-store";
import { TransactionDialog } from "./TransactionDialog";
import { TransactionTable } from "./TransactionTable";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { CalendarPicker } from "../../components/ui/CalendarPicker";
import { FilterPanel } from "../../components/ui/FilterPanel";

const typeOptions = [
    { value: "all", label: "All types" },
    { value: "expense", label: "Expenses" },
    { value: "income", label: "Income" },
    { value: "refund", label: "Refunds" },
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
    const kind = useTransactionStore((state) => state.kind);
    const source = useTransactionStore((state) => state.source);
    const categoryId = useTransactionStore((state) => state.categoryId);

    const setMonth = useTransactionStore((state) => state.setMonth);
    const setQuery = useTransactionStore((state) => state.setQuery);
    const setKind = useTransactionStore((state) => state.setKind);
    const setSource = useTransactionStore((state) => state.setSource);
    const setCategoryId = useTransactionStore((state) => state.setCategoryId);

    const [dialogOpen, setDialogOpen] = useState(false);
    const [toast, setToast] = useState("");

    const filters: TransactionFilters = {
        month,
        query,
        kind,
        source,
        categoryId,
    };

    const transactions = useTransactions(filters);
    const categories = useCategories();

    const expenseCategories = useMemo(
        () => (categories.data ?? []).filter((category) => category.type === "expense" && category.id !== "expenses"),
        [categories.data],
    );

    const mutations = useTransactionMutations();

    function addTransaction(transaction: NewTransaction) {
        mutations.create.mutate(transaction, {
            onSuccess: () => {
                setDialogOpen(false);
                setToast("Transaction added.");
            },
        });
    }

    function syncCreditCards() {
        mutations.syncCreditCards.mutate(undefined, {
            onSuccess: (result) => setToast(result.message),
        });
    }

    const error =
        transactions.error ??
        categories.error ??
        mutations.create.error ??
        mutations.updateCategory.error ??
        mutations.syncCreditCards.error;

    return (
        <main className="min-h-screen w-full px-3 py-5 text-stone-900 sm:px-5 lg:px-6 lg:py-8">
            <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <div>
                    <h1 className="mt-1 text-3xl font-semibold tracking-tight">Transactions</h1>
                    <p className="mt-2 text-sm text-stone-500">Your manual entries and card activity in one place.</p>
                </div>
                <div className="flex flex-wrap gap-2">
                    <button
                        onClick={syncCreditCards}
                        disabled={mutations.syncCreditCards.isPending}
                        className="button-secondary disabled:opacity-50"
                    >
                        {mutations.syncCreditCards.isPending ? "Checking…" : "↻ Sync cards"}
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
                    Type
                    <div className="mt-2">
                        <FilterDropdown
                            value={kind}
                            options={typeOptions}
                            ariaLabel="Filter transactions by type"
                            noTopMargin
                            scrollable={false}
                            onChange={(value) => setKind(value as TransactionFilters["kind"])}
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
                                ...expenseCategories.map((category) => ({ value: category.id, label: category.name })),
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
                    transactions={transactions.data ?? []}
                    categories={expenseCategories}
                    savingCategoryId={
                        mutations.updateCategory.isPending
                            ? mutations.updateCategory.variables?.transactionId
                            : undefined
                    }
                    onCategoryChange={(transactionId, nextCategoryId) =>
                        mutations.updateCategory.mutate({
                            transactionId,
                            categoryId: nextCategoryId,
                        })
                    }
                />
            )}
            <div className="mt-3 text-right text-xs text-stone-400">{transactions.data?.length ?? 0} transactions</div>

            {dialogOpen && (
                <TransactionDialog
                    categories={expenseCategories}
                    onClose={() => setDialogOpen(false)}
                    onSave={addTransaction}
                />
            )}
            {toast && <Toast message={toast} onClose={() => setToast("")} />}
        </main>
    );
}
