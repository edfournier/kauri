import { useState } from "react";
import type { SyntheticEvent } from "react";
import type { Account, BudgetCategory, FinanceTransaction } from "../../gen/bindings";
import { Modal } from "../../components/ui/Modal";
import { SelectionList, SelectionRow } from "../../components/ui/SelectionList";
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
    const [chosenId, setChosenId] = useState<string>();

    const options = candidates.data ?? [];
    const selectedId = options.some((candidate) => candidate.id === chosenId) ? chosenId : options[0]?.id;
    const shownError = error ?? candidates.error;

    function categoryLabel(candidate: FinanceTransaction) {
        if (candidate.transfer) {
            return "Transfer";
        }
        return categories.find((category) => category.id === candidate.categoryId)?.name ?? "Uncategorized";
    }

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        if (selectedId) {
            onLink(selectedId);
        }
    }

    return (
        <Modal title="Link transfer" onClose={onClose} width="max-w-4xl">
            <form onSubmit={submit} className="space-y-4">
                {options.length > 0 && (
                    <p className="text-sm leading-6 text-stone-500">Select the other side of this transfer.</p>
                )}

                {candidates.isPending ? (
                    <p className="text-sm text-stone-500">Looking for the other side…</p>
                ) : options.length ? (
                    <SelectionList>
                        {options.map((candidate) => {
                            const selected = candidate.id === selectedId;
                            return (
                                <SelectionRow key={candidate.id} selected={selected}>
                                    <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 text-sm">
                                        <input
                                            type="radio"
                                            name="transfer-counterpart"
                                            checked={selected}
                                            onChange={() => setChosenId(candidate.id)}
                                            className="size-4 shrink-0 accent-emerald-800"
                                        />
                                        <span title={candidate.description} className="truncate text-stone-800">
                                            {candidate.description}
                                        </span>
                                    </label>

                                    <span className="w-28 shrink-0 truncate text-xs text-stone-500">
                                        {accountName(accounts, candidate.accountId)}
                                    </span>

                                    <span className="w-24 shrink-0 text-xs text-stone-500">
                                        {displayDate(candidate.date)}
                                    </span>

                                    <span className="w-24 shrink-0 truncate text-xs text-stone-500">
                                        {categoryLabel(candidate)}
                                    </span>

                                    <span className="w-24 shrink-0 text-right text-sm text-stone-700 tabular-nums">
                                        {formatSignedMoney(candidate.amountCents)}
                                    </span>
                                </SelectionRow>
                            );
                        })}
                    </SelectionList>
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
                        {options.length ? "Cancel" : "Close"}
                    </button>
                    {options.length > 0 && (
                        <button
                            type="submit"
                            disabled={linking || !selectedId}
                            className="button-primary disabled:opacity-50"
                        >
                            {linking ? "Linking…" : "Link"}
                        </button>
                    )}
                </div>
            </form>
        </Modal>
    );
}
