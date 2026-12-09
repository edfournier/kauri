import type { FinanceTransaction } from "../../gen/bindings";
import { ArrowDownLeft, ArrowUpRight } from "lucide-react";

type TransactionIdentityProps = {
    transaction: FinanceTransaction;
};

export function TransactionIdentity({ transaction }: TransactionIdentityProps) {
    const moneyIn = transaction.amountCents > 0;
    const Icon = moneyIn ? ArrowUpRight : ArrowDownLeft;

    return (
        <div className="flex min-w-0 items-center gap-3">
            <div
                className={`flex size-9 shrink-0 items-center justify-center rounded-xl ${moneyIn ? "bg-emerald-50 text-emerald-800" : "bg-rose-50 text-rose-700"}`}
            >
                <Icon aria-label={moneyIn ? "Money in" : "Money out"} role="img" className="size-5" />
            </div>
            <div className="min-w-0 truncate text-sm">{transaction.description}</div>
        </div>
    );
}
