import type { FinanceTransaction } from "../../domain/transactions";
import { ArrowDownLeft, ArrowUpRight, Undo2 } from "lucide-react";

type TransactionIdentityProps = {
    transaction: FinanceTransaction;
};

export function TransactionIdentity({ transaction }: TransactionIdentityProps) {
    const Icon = transaction.kind === "income" ? ArrowUpRight : transaction.kind === "expense" ? ArrowDownLeft : Undo2;
    const iconColor =
        transaction.kind === "income"
            ? "text-emerald-800"
            : transaction.kind === "expense"
              ? "text-rose-700"
              : "text-stone-600";
    const iconBackground =
        transaction.kind === "income"
            ? "bg-emerald-50"
            : transaction.kind === "expense"
              ? "bg-rose-50"
              : "bg-[#f3f0e8]";

    return (
        <div className="flex min-w-0 items-center gap-3">
            <div
                className={`flex size-9 shrink-0 items-center justify-center rounded-xl ${iconBackground} ${iconColor}`}
            >
                <Icon aria-label={`${transaction.kind} transaction`} role="img" className="size-5" />
            </div>
            <div className="min-w-0">
                <div className="truncate text-sm font-medium">{transaction.description}</div>
                <div className="truncate text-xs text-stone-400">
                    {transaction.accountLabel}
                    {transaction.source === "demo"
                        ? " | Example"
                        : transaction.source === "plaid"
                          ? " | Plaid"
                          : " | Manual"}
                </div>
            </div>
        </div>
    );
}
