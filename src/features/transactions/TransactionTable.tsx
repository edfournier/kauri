import type { Account, BudgetCategory, FinanceTransaction, TransactionClassification } from "../../gen/bindings";
import { accountName } from "../../domain/accounts";
import { classificationOf, directionOf, displayDate, formatSignedMoney } from "../../domain/transactions";
import { CategorySelect } from "./CategorySelect";
import { TransactionIdentity } from "./TransactionIdentity";
import { TransferLinkChip } from "./TransferLinkChip";

type TransactionTableProps = {
    transactions: FinanceTransaction[];
    accounts: Account[];
    categories: BudgetCategory[];
    savingId?: string;
    onClassify: (transactionId: string, classification: TransactionClassification) => void;
    onLinkTransfer: (transaction: FinanceTransaction) => void;
    onUnlinkTransfer: (transactionId: string) => void;
};

function amountTone(transaction: FinanceTransaction) {
    if (transaction.transfer) {
        return "text-stone-600";
    }
    return transaction.amountCents < 0 ? "text-rose-700" : "text-emerald-800";
}

export function TransactionTable({
    transactions,
    accounts,
    categories,
    savingId,
    onClassify,
    onLinkTransfer,
    onUnlinkTransfer,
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

    return (
        <section className="relative rounded-2xl border border-stone-200 bg-white">
            <div className="hidden grid-cols-[minmax(200px,1.5fr)_minmax(130px,1fr)_minmax(110px,0.8fr)_125px_130px] gap-4 border-b border-stone-100 px-5 py-3 text-[10px] font-semibold tracking-[0.14em] text-stone-400 uppercase md:grid">
                <span>Description</span>
                <span>Category</span>
                <span>Account</span>
                <span>Date</span>
                <span className="text-right">Amount</span>
            </div>
            <div className="divide-y divide-stone-100">
                {transactions.map((transaction) => {
                    const saving = savingId === transaction.id;
                    return (
                        <div
                            key={transaction.id}
                            className="grid grid-cols-1 items-center gap-2 px-4 py-4 md:grid-cols-[minmax(200px,1.5fr)_minmax(130px,1fr)_minmax(110px,0.8fr)_125px_130px] md:gap-4 md:px-5"
                        >
                            <TransactionIdentity transaction={transaction} />
                            <div className="flex flex-wrap items-center gap-1.5 pl-12 text-xs text-stone-600 md:pl-0">
                                <CategorySelect
                                    categories={categories}
                                    direction={directionOf(transaction.amountCents)}
                                    value={classificationOf(transaction)}
                                    transactionDescription={transaction.description}
                                    disabled={saving}
                                    onChange={(classification) => onClassify(transaction.id, classification)}
                                />
                                {transaction.transfer && (
                                    <TransferLinkChip
                                        linkedAccountName={
                                            transaction.transferCounterpart
                                                ? accountName(accounts, transaction.transferCounterpart.accountId)
                                                : undefined
                                        }
                                        transactionDescription={transaction.description}
                                        disabled={saving}
                                        onLink={() => onLinkTransfer(transaction)}
                                        onUnlink={() => onUnlinkTransfer(transaction.id)}
                                    />
                                )}
                            </div>
                            <div className="truncate pl-12 text-xs text-stone-500 md:pl-0">
                                {accountName(accounts, transaction.accountId)}
                            </div>
                            <div className="pl-12 text-xs text-stone-500 md:pl-0">{displayDate(transaction.date)}</div>
                            <div
                                className={`pl-12 text-sm font-normal tabular-nums md:pl-0 md:text-right ${amountTone(transaction)}`}
                            >
                                {formatSignedMoney(transaction.amountCents)}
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
