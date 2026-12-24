import { Pencil, ReceiptText, Trash2 } from "lucide-react";
import type { Account, BudgetCategory, FinanceTransaction, TransactionClassification } from "../../gen/bindings";
import { Badge } from "../../components/ui/Badge";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { IconButton } from "../../components/ui/IconButton";
import { Money } from "../../components/ui/Money";
import { Skeleton } from "../../components/ui/Skeleton";
import { accountName } from "../../domain/accounts";
import { classificationOf, dayLabel, directionOf, groupByDate, isBankOwned } from "../../domain/transactions";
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
    onEdit: (transaction: FinanceTransaction) => void;
    onDelete: (transaction: FinanceTransaction) => void;
};

const rowColumns = "md:grid-cols-[minmax(0,1fr)_22rem_9rem_4rem]";

function amountTone(transaction: FinanceTransaction) {
    if (transaction.transfer) {
        return "text-fg";
    }
    return transaction.amountCents < 0 ? "text-negative" : "text-positive";
}

export function TransactionTable({
    transactions,
    accounts,
    categories,
    savingId,
    onClassify,
    onLinkTransfer,
    onUnlinkTransfer,
    onEdit,
    onDelete,
}: TransactionTableProps) {
    if (!transactions.length) {
        return (
            <EmptyState icon={ReceiptText} title="No transactions match these filters">
                Try another month or search, or add a transaction.
            </EmptyState>
        );
    }

    return (
        <div className="space-y-5">
            {groupByDate(transactions).map((group) => (
                <section key={group.date} aria-label={dayLabel(group.date)}>
                    <h3 className="mb-2 px-1 text-xs font-medium text-fg-muted">{dayLabel(group.date)}</h3>

                    <Card className="overflow-clip">
                        <ul className="divide-y divide-line/70">
                            {group.transactions.map((transaction) => {
                                const saving = savingId === transaction.id;
                                return (
                                    <li
                                        key={transaction.id}
                                        className={`group grid grid-cols-1 items-center gap-3 px-5 py-3 transition-colors hover:bg-tint/2 md:gap-6 ${rowColumns} ${saving ? "opacity-70" : ""}`}
                                    >
                                        <TransactionIdentity
                                            transaction={transaction}
                                            accountName={accountName(accounts, transaction.accountId)}
                                        />

                                        <div className="flex min-w-0 flex-wrap items-center gap-1.5 pl-13 md:pl-0">
                                            <CategorySelect
                                                categories={categories}
                                                direction={directionOf(transaction.amountCents)}
                                                value={classificationOf(transaction)}
                                                transactionDescription={transaction.description}
                                                disabled={saving}
                                                onChange={(classification) =>
                                                    onClassify(transaction.id, classification)
                                                }
                                            />
                                            {transaction.transfer && (
                                                <TransferLinkChip
                                                    linkedAccountName={
                                                        transaction.transferCounterpart
                                                            ? accountName(
                                                                  accounts,
                                                                  transaction.transferCounterpart.accountId,
                                                              )
                                                            : undefined
                                                    }
                                                    transactionDescription={transaction.description}
                                                    disabled={saving}
                                                    onLink={() => onLinkTransfer(transaction)}
                                                    onUnlink={() => onUnlinkTransfer(transaction.id)}
                                                />
                                            )}
                                        </div>

                                        <div
                                            className={`flex items-center gap-2 pl-13 text-sm font-medium md:justify-end md:pl-0 ${amountTone(transaction)}`}
                                        >
                                            {transaction.status === "pending" && <Badge tone="warning">Pending</Badge>}
                                            <Money cents={transaction.amountCents} signed />
                                        </div>

                                        <div className="flex gap-0.5 pl-13 opacity-60 transition group-focus-within:opacity-100 group-hover:opacity-100 md:justify-end md:pl-0">
                                            {!isBankOwned(transaction) && (
                                                <>
                                                    <IconButton
                                                        icon={Pencil}
                                                        label={`Edit ${transaction.description}`}
                                                        disabled={saving}
                                                        onClick={() => onEdit(transaction)}
                                                    />
                                                    <IconButton
                                                        icon={Trash2}
                                                        label={`Delete ${transaction.description}`}
                                                        tone="danger"
                                                        disabled={saving}
                                                        onClick={() => onDelete(transaction)}
                                                    />
                                                </>
                                            )}
                                        </div>
                                    </li>
                                );
                            })}
                        </ul>
                    </Card>
                </section>
            ))}
        </div>
    );
}

export function TransactionTableSkeleton() {
    return (
        <div className="space-y-5" aria-label="Loading transactions">
            {[3, 4].map((rows, group) => (
                <section key={group}>
                    <Skeleton className="mx-1 mb-3 h-3 w-24" />
                    <Card className="overflow-clip">
                        <ul className="divide-y divide-line/70">
                            {Array.from({ length: rows }, (_, index) => (
                                <li
                                    key={index}
                                    className={`grid grid-cols-1 items-center gap-6 px-5 py-3.5 ${rowColumns}`}
                                >
                                    <div className="flex items-center gap-4">
                                        <Skeleton className="size-9 rounded-full" />
                                        <div className="space-y-2">
                                            <Skeleton className="h-3.5 w-48" />
                                            <Skeleton className="h-3 w-24" />
                                        </div>
                                    </div>
                                    <Skeleton className="hidden h-8 w-40 rounded-full md:block" />
                                    <Skeleton className="ml-auto hidden h-4 w-20 md:block" />
                                    <span />
                                </li>
                            ))}
                        </ul>
                    </Card>
                </section>
            ))}
        </div>
    );
}
