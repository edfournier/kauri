import { FlowIcon } from "../../components/ui/FlowIcon";
import type { Flow } from "../../components/ui/FlowIcon";
import type { FinanceTransaction } from "../../gen/bindings";

type TransactionIdentityProps = {
    transaction: FinanceTransaction;
    accountName: string;
};

function flowOf(transaction: FinanceTransaction): Flow {
    if (transaction.transfer) {
        return "transfer";
    }
    return transaction.amountCents > 0 ? "in" : "out";
}

export function TransactionIdentity({ transaction, accountName }: TransactionIdentityProps) {
    return (
        <div className="flex min-w-0 items-center gap-4">
            <FlowIcon flow={flowOf(transaction)} />
            <div className="min-w-0">
                <div title={transaction.description} className="truncate text-sm font-medium text-fg">
                    {transaction.description}
                </div>
                <div className="mt-0.5 truncate text-xs text-fg-muted">{accountName}</div>
            </div>
        </div>
    );
}
