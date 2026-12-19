import { useState } from "react";
import type { SyntheticEvent } from "react";
import type { Account, BudgetCategory, FinanceTransaction } from "../../gen/bindings";
import { Alert } from "../../components/ui/Alert";
import { Button } from "../../components/ui/Button";
import { Modal, ModalFooter } from "../../components/ui/Modal";
import { Money } from "../../components/ui/Money";
import { Skeleton } from "../../components/ui/Skeleton";
import { SelectionList, SelectionRow } from "../../components/ui/SelectionList";
import { accountName } from "../../domain/accounts";
import { displayDate } from "../../domain/transactions";
import { TransactionIdentity } from "./TransactionIdentity";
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
        <Modal
            title="Link transfer"
            description={options.length > 0 ? "Select the other side of this transfer." : undefined}
            onClose={onClose}
            width="max-w-4xl"
        >
            <form onSubmit={submit} className="space-y-4">
                <div className="flex items-center justify-between gap-4 rounded-xl border border-line bg-surface px-4 py-3">
                    <TransactionIdentity
                        transaction={transaction}
                        accountName={`${accountName(accounts, transaction.accountId)} · ${displayDate(transaction.date)}`}
                    />
                    <Money cents={transaction.amountCents} signed className="text-sm font-medium text-fg" />
                </div>

                {candidates.isPending ? (
                    <div aria-label="Looking for the other side" className="space-y-2">
                        <Skeleton className="h-16 w-full rounded-xl" />
                        <Skeleton className="h-16 w-full rounded-xl" />
                    </div>
                ) : options.length ? (
                    <SelectionList>
                        {options.map((candidate) => {
                            const selected = candidate.id === selectedId;
                            return (
                                <SelectionRow
                                    key={candidate.id}
                                    selected={selected}
                                    control={
                                        <input
                                            type="radio"
                                            name="transfer-counterpart"
                                            aria-label={candidate.description}
                                            checked={selected}
                                            onChange={() => setChosenId(candidate.id)}
                                            className="form-check"
                                        />
                                    }
                                >
                                    <span
                                        title={candidate.description}
                                        className="min-w-0 flex-1 truncate font-medium text-fg"
                                    >
                                        {candidate.description}
                                    </span>

                                    <span className="w-32 shrink-0 truncate text-xs text-fg">
                                        {accountName(accounts, candidate.accountId)}
                                    </span>

                                    <span className="w-24 shrink-0 text-xs text-fg tabular-nums">
                                        {displayDate(candidate.date)}
                                    </span>

                                    <span className="w-28 shrink-0 truncate text-xs text-fg">
                                        {categoryLabel(candidate)}
                                    </span>

                                    <Money
                                        cents={candidate.amountCents}
                                        signed
                                        className="w-28 shrink-0 text-right text-sm font-medium text-fg"
                                    />
                                </SelectionRow>
                            );
                        })}
                    </SelectionList>
                ) : (
                    !candidates.error && (
                        <Alert tone="info">
                            No transaction in another account has the opposite amount. You can link it later, for
                            example once the other account is added.
                        </Alert>
                    )
                )}

                {shownError && <Alert>{shownError.message}</Alert>}

                <ModalFooter>
                    <Button onClick={onClose}>{options.length ? "Cancel" : "Close"}</Button>
                    {options.length > 0 && (
                        <Button type="submit" variant="primary" disabled={linking || !selectedId}>
                            {linking ? "Linking…" : "Link"}
                        </Button>
                    )}
                </ModalFooter>
            </form>
        </Modal>
    );
}
