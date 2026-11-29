import type { BudgetCategory } from "../../domain/budgets";
import type { FinanceTransaction } from "../../domain/transactions";
import { formatMoney } from "../../domain/transactions";
import { CategorySelect } from "./CategorySelect";
import { TransactionIdentity } from "./TransactionIdentity";

function displayDate(value: string) {
    return new Date(`${value}T12:00:00`).toLocaleDateString("en-US", {
        month: "short",
        day: "numeric",
        year: "numeric",
    });
}

function amountSign(transaction: FinanceTransaction) {
    if (transaction.kind === "income" || transaction.kind === "refund") {
        return "+";
    }
    return "-";
}

type TransactionTableProps = {
    transactions: FinanceTransaction[];
    categories: BudgetCategory[];
    savingCategoryId?: string;
    onCategoryChange: (transactionId: string, categoryId?: string) => void;
};

export function TransactionTable({
    transactions,
    categories,
    savingCategoryId,
    onCategoryChange,
}: TransactionTableProps) {
    if (!transactions.length) {
        return (
            <div className="rounded-2xl border border-stone-200 bg-white px-6 py-16 text-center">
                <div className="text-sm font-semibold text-stone-800">No transactions match these filters</div>
                <p className="mx-auto mt-2 max-w-md text-sm leading-6 text-stone-500">
                    Try another month or search, or add a transaction.
                </p>
            </div>
        );
    }

    const expenseCategories = categories.filter(
        (category) => category.type === "expense" && category.id !== "expenses",
    );

    return (
        <section className="relative rounded-2xl border border-stone-200 bg-white">
            <div className="hidden grid-cols-[minmax(200px,1.5fr)_minmax(130px,1fr)_125px_130px] gap-4 border-b border-stone-100 px-5 py-3 text-[10px] font-semibold tracking-[0.14em] text-stone-400 uppercase md:grid">
                <span>Description</span>
                <span>Category</span>
                <span>Date</span>
                <span className="text-right">Amount</span>
            </div>
            <div className="divide-y divide-stone-100">
                {transactions.map((transaction) => {
                    const incomeCategory = categories.find((category) => category.type === "income");
                    return (
                        <div
                            key={transaction.id}
                            className="grid grid-cols-1 items-center gap-2 px-4 py-4 md:grid-cols-[minmax(200px,1.5fr)_minmax(130px,1fr)_125px_130px] md:gap-4 md:px-5"
                        >
                            <TransactionIdentity transaction={transaction} />
                            <div className="pl-12 text-xs text-stone-600 md:pl-0">
                                {transaction.kind === "income" ? (
                                    <span className="flex h-8 w-36 items-center rounded-full border border-stone-200 bg-white px-3 text-xs font-medium text-stone-700">
                                        {incomeCategory?.name ?? "Income"}
                                    </span>
                                ) : (
                                    <CategorySelect
                                        categories={expenseCategories}
                                        value={transaction.categoryId}
                                        transactionDescription={transaction.description}
                                        disabled={savingCategoryId === transaction.id}
                                        onChange={(categoryId) => onCategoryChange(transaction.id, categoryId)}
                                    />
                                )}
                            </div>
                            <div className="pl-12 text-xs text-stone-500 md:pl-0">{displayDate(transaction.date)}</div>
                            <div
                                className={`pl-12 text-sm font-normal tabular-nums md:pl-0 md:text-right ${transaction.kind === "expense" ? "text-rose-700" : "text-emerald-800"}`}
                            >
                                {amountSign(transaction)}
                                {formatMoney(transaction.amountCents)}
                                {transaction.status === "pending" && (
                                    <span className="ml-1.5 rounded-full bg-amber-50 px-2 py-0.5 text-[10px] font-medium text-amber-800">
                                        Pending
                                    </span>
                                )}
                            </div>
                        </div>
                    );
                })}
            </div>
        </section>
    );
}
