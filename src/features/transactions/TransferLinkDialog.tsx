import type { Account, BudgetCategory, FinanceTransaction } from "../../gen/bindings";
import { Modal } from "../../components/ui/Modal";
import { accountName } from "../../domain/accounts";
import { displayDate, formatSignedMoney } from "../../domain/transactions";
import { useTransferCandidates } from "../../hooks/use-transactions";

type TransferLinkDialogProps = {
    transaction: FinanceTransaction;
    accounts: Account[];
    categories: BudgetCategory[];
    linking: boolean;
    error: Error | null;
    onLink: (counterpartId: string) => void;
    onClose: () => void;
};

export function TransferLinkDialog({
    transaction,
    accounts,
    categories,
    linking,
    error,
    onLink,
    onClose,
}: TransferLinkDialogProps) {
    const candidates = useTransferCandidates(transaction.id);
    const shownError = error ?? candidates.error;

    function categoryName(categoryId?: string | null) {
        return categories.find((category) => category.id === categoryId)?.name;
    }

    return (
        <Modal title="Link the other side" onClose={onClose} width="max-w-2xl">
            <div className="space-y-4">
                <div className="space-y-2 text-sm leading-6 text-stone-500">
                    <p>
                        Choose the other side of {transaction.description} ({formatSignedMoney(transaction.amountCents)}{" "}
                        in {accountName(accounts, transaction.accountId)}, {displayDate(transaction.date)}). It's a
                        transaction in another account with the opposite amount.
                    </p>
                    <p>Linking marks it as a transfer too, and clears its category.</p>
                </div>

                {candidates.isPending ? (
                    <p className="text-sm text-stone-500">Looking for the other side…</p>
                ) : candidates.data?.length ? (
                    <ul className="divide-y divide-stone-100 rounded-xl border border-stone-200">
                        {candidates.data.map((candidate) => {
                            const category = categoryName(candidate.categoryId);
                            return (
                                <li key={candidate.id} className="flex items-center gap-3 px-4 py-2.5">
                                    <div className="min-w-0 flex-1">
                                        <div className="truncate text-sm text-stone-800">{candidate.description}</div>
                                        <div className="truncate text-xs text-stone-500">
                                            {accountName(accounts, candidate.accountId)} · {displayDate(candidate.date)}
                                            {candidate.transfer ? " · Transfer" : category ? ` · ${category}` : ""}
                                        </div>
                                    </div>
                                    <div className="shrink-0 text-sm text-stone-600 tabular-nums">
                                        {formatSignedMoney(candidate.amountCents)}
                                    </div>
                                    <button
                                        type="button"
                                        disabled={linking}
                                        onClick={() => onLink(candidate.id)}
                                        className="button-secondary shrink-0 disabled:opacity-50"
                                    >
                                        Link
                                    </button>
                                </li>
                            );
                        })}
                    </ul>
                ) : (
                    !candidates.error && (
                        <p className="text-sm text-stone-500">
                            No transaction in another account has the opposite amount. You can link it later, for
                            example once the other account is added.
                        </p>
                    )
                )}

                {shownError && (
                    <p role="alert" className="text-xs text-rose-700">
                        {shownError.message}
                    </p>
                )}

                <div className="flex justify-end gap-2 pt-2">
                    <button type="button" onClick={onClose} className="button-secondary">
                        Cancel
                    </button>
                </div>
            </div>
        </Modal>
    );
}
