import type { FinanceTransaction } from "../../gen/bindings";
import { ArrowDownLeft, ArrowLeftRight, ArrowUpRight } from "lucide-react";

type TransactionIdentityProps = {
    transaction: FinanceTransaction;
};

function iconFor(transaction: FinanceTransaction) {
    if (transaction.transfer) {
        return { Icon: ArrowLeftRight, label: "Transfer", tone: "bg-stone-100 text-stone-600" };
    }
    return transaction.amountCents > 0
        ? { Icon: ArrowUpRight, label: "Money in", tone: "bg-emerald-50 text-emerald-800" }
        : { Icon: ArrowDownLeft, label: "Money out", tone: "bg-rose-50 text-rose-700" };
}

export function TransactionIdentity({ transaction }: TransactionIdentityProps) {
    const { Icon, label, tone } = iconFor(transaction);

    return (
        <div className="flex min-w-0 items-center gap-3">
            <div className={`flex size-9 shrink-0 items-center justify-center rounded-xl ${tone}`}>
                <Icon aria-label={label} role="img" className="size-5" />
            </div>
            <div className="min-w-0 truncate text-sm">{transaction.description}</div>
        </div>
    );
}
