import type { FinanceTransaction } from "../../domain/transactions";

type TransactionIdentityProps = {
    transaction: FinanceTransaction;
};

export function TransactionIdentity({ transaction }: TransactionIdentityProps) {
    return (
        <div className="flex min-w-0 items-center gap-3">
            <div
                className={`flex size-9 shrink-0 items-center justify-center rounded-xl text-sm font-semibold ${transaction.kind === "income" ? "bg-emerald-50 text-emerald-800" : "bg-[#f3f0e8] text-stone-600"}`}
            >
                {transaction.kind === "income"
                    ? "↙"
                    : (transaction.merchant ?? transaction.description).slice(0, 1).toUpperCase()}
            </div>
            <div className="min-w-0">
                <div className="truncate text-sm font-medium">{transaction.description}</div>
                <div className="truncate text-xs text-stone-400">
                    {transaction.accountLabel}
                    {transaction.source === "demo"
                        ? " · Example"
                        : transaction.source === "plaid"
                          ? " · Plaid"
                          : " · Manual"}
                </div>
            </div>
        </div>
    );
}
