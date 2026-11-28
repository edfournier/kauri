import { useState } from "react";
import { Brand } from "../../components/ui/Brand";
import { Toast } from "../../components/ui/Toast";
import type { NewTransaction, TransactionFilters } from "../../domain/transactions";
import { useTransactionStore } from "./transaction-store";
import { useTransactionCategories, useTransactionMutations, useTransactions } from "./use-transactions";
import { TransactionDialog } from "./TransactionDialog";
import { TransactionTable } from "./TransactionTable";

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
    const categories = useTransactionCategories();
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
        <main className="mx-auto min-h-screen max-w-360 px-4 py-5 text-stone-900 sm:px-7 lg:px-10 lg:py-8">
            <header className="mb-8 flex flex-wrap items-center justify-between gap-4">
                <div>
                    <Brand compact />
                    <p className="mt-7 text-xs font-semibold tracking-[0.16em] text-emerald-800 uppercase">
                        Personal finance, with intention
                    </p>
                    <h1 className="mt-1 text-3xl font-semibold tracking-tight">Transactions</h1>
                    <p className="mt-2 text-sm text-stone-500">Your manual entries and card activity in one place.</p>
                </div>
                <div className="flex flex-wrap gap-2">
                    <button
                        onClick={syncCreditCards}
                        disabled={mutations.syncCreditCards.isPending}
                        className="rounded-full border border-stone-300 bg-white px-4 py-2.5 text-sm font-medium text-stone-700 hover:bg-stone-50 disabled:opacity-50"
                    >
                        {mutations.syncCreditCards.isPending ? "Checking…" : "↻ Sync cards"}
                    </button>
                    <button
                        onClick={() => setDialogOpen(true)}
                        className="rounded-full bg-emerald-950 px-5 py-2.5 text-sm font-medium text-white shadow-sm hover:bg-emerald-800"
                    >
                        + Add transaction
                    </button>
                </div>
            </header>

            <section className="mb-4 grid gap-3 rounded-2xl border border-stone-200 bg-white p-4 sm:grid-cols-2 lg:grid-cols-[160px_minmax(220px,1fr)_160px_160px_180px] lg:items-end">
                <label className="text-xs font-medium text-stone-600">
                    Month
                    <input
                        type="month"
                        value={month}
                        onChange={(event) => setMonth(event.target.value)}
                        className="mt-1.5 w-full rounded-xl border border-stone-200 bg-[#fffefa] px-3 py-2.5 text-sm outline-none focus:border-emerald-700"
                    />
                </label>
                <label className="text-xs font-medium text-stone-600">
                    Search
                    <input
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="Description, merchant, account"
                        className="mt-1.5 w-full rounded-xl border border-stone-200 bg-[#fffefa] px-3 py-2.5 text-sm outline-none focus:border-emerald-700"
                    />
                </label>
                <label className="text-xs font-medium text-stone-600">
                    Type
                    <select
                        value={kind}
                        onChange={(event) => setKind(event.target.value as TransactionFilters["kind"])}
                        className="mt-1.5 w-full rounded-xl border border-stone-200 bg-[#fffefa] px-3 py-2.5 text-sm outline-none focus:border-emerald-700"
                    >
                        <option value="all">All types</option>
                        <option value="expense">Expenses</option>
                        <option value="income">Income</option>
                        <option value="refund">Refunds</option>
                    </select>
                </label>
                <label className="text-xs font-medium text-stone-600">
                    Source
                    <select
                        value={source}
                        onChange={(event) => setSource(event.target.value as TransactionFilters["source"])}
                        className="mt-1.5 w-full rounded-xl border border-stone-200 bg-[#fffefa] px-3 py-2.5 text-sm outline-none focus:border-emerald-700"
                    >
                        <option value="all">All sources</option>
                        <option value="manual">Manual</option>
                        <option value="plaid">Plaid</option>
                        <option value="demo">Example</option>
                    </select>
                </label>
                <label className="text-xs font-medium text-stone-600">
                    Category
                    <select
                        value={categoryId}
                        onChange={(event) => setCategoryId(event.target.value)}
                        className="mt-1.5 w-full rounded-xl border border-stone-200 bg-[#fffefa] px-3 py-2.5 text-sm outline-none focus:border-emerald-700"
                    >
                        <option value="all">All categories</option>
                        {(categories.data ?? []).map((category) => (
                            <option key={category.id} value={category.id}>
                                {category.name}
                            </option>
                        ))}
                    </select>
                </label>
            </section>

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
                    categories={categories.data ?? []}
                    savingCategory={mutations.updateCategory.isPending}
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
                    categories={categories.data ?? []}
                    onClose={() => setDialogOpen(false)}
                    onSave={addTransaction}
                />
            )}
            {toast && <Toast message={toast} onClose={() => setToast("")} />}
        </main>
    );
}
