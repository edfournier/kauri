import { useState } from "react";
import type { SyntheticEvent } from "react";
import type {
    Account,
    BudgetCategory,
    NewTransaction,
    TransactionClassification,
    TransactionDirection,
} from "../../gen/bindings";
import { categoryGroupsFor, today } from "../../domain/transactions";
import { Field } from "../../components/ui/Field";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { CalendarPicker } from "../../components/ui/CalendarPicker";
import { Alert } from "../../components/ui/Alert";
import { Button } from "../../components/ui/Button";
import { Modal, ModalFooter } from "../../components/ui/Modal";
import { SegmentedControl } from "../../components/ui/SegmentedControl";

const directions: { value: TransactionDirection; label: string; placeholder: string }[] = [
    { value: "out", label: "Money out", placeholder: "e.g. Grocery store" },
    { value: "in", label: "Money in", placeholder: "e.g. Paycheck or a refund" },
];

const uncategorizedOption = "uncategorized";
const transferOption = "transfer";
const categoryOptionPrefix = "category:";

function categoryOption(categoryId: string) {
    return `${categoryOptionPrefix}${categoryId}`;
}

function classificationFor(option: string): TransactionClassification {
    if (option === transferOption) {
        return { kind: "transfer" };
    }
    return option.startsWith(categoryOptionPrefix)
        ? { kind: "category", categoryId: option.slice(categoryOptionPrefix.length) }
        : { kind: "uncategorized" };
}

function suggestedCategory(direction: TransactionDirection, categories: BudgetCategory[]) {
    const categoryId = categoryGroupsFor(direction, categories)[0]?.categories[0]?.id;
    return categoryId ? categoryOption(categoryId) : uncategorizedOption;
}

type TransactionDialogProps = {
    accounts: Account[];
    categories: BudgetCategory[];
    onClose: () => void;
    onSave: (transaction: NewTransaction) => void;
};

export function TransactionDialog({ accounts, categories, onClose, onSave }: TransactionDialogProps) {
    const [direction, setDirection] = useState<TransactionDirection>("out");
    const [description, setDescription] = useState("");
    const [date, setDate] = useState(today);
    const [amount, setAmount] = useState("");
    const [chosenAccountId, setAccountId] = useState("");
    const [categoryChoice, setCategoryChoice] = useState(() => suggestedCategory("out", categories));
    const [error, setError] = useState("");

    const accountId = accounts.some((account) => account.id === chosenAccountId)
        ? chosenAccountId
        : (accounts[0]?.id ?? "");
    const groups = categoryGroupsFor(direction, categories);
    const categoryOptions = groups.flatMap((group, index) =>
        group.categories.map((category) => ({
            value: categoryOption(category.id),
            label: index === 0 ? category.name : `${category.name} (${group.kind})`,
        })),
    );

    function chooseDirection(next: TransactionDirection) {
        setDirection(next);
        const preferredKind = next === "in" ? "income" : "expense";
        const classification = classificationFor(categoryChoice);
        if (classification.kind === "transfer") {
            return;
        }

        const selectedId = classification.kind === "category" ? classification.categoryId : undefined;
        const selected = categories.find((category) => category.id === selectedId);
        if (selected?.kind !== preferredKind) {
            setCategoryChoice(suggestedCategory(next, categories));
        }
    }

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        const cents = Math.round(Number(amount) * 100);
        if (!description.trim() || !date || !Number.isFinite(cents) || cents <= 0) {
            setError("Add a description, date, and amount greater than zero.");
            return;
        }
        if (!accountId) {
            setError("Choose an account.");
            return;
        }
        onSave({
            date,
            description: description.trim(),
            merchant: description.trim(),
            amountCents: direction === "in" ? cents : -cents,
            status: "posted",
            classification: classificationFor(categoryChoice),
            accountId,
        });
    }

    return (
        <Modal
            title="Add a transaction"
            description="For a refund, choose Money in and the expense category it came back to. For money moved between your own accounts, choose Transfer."
            onClose={onClose}
        >
            <form onSubmit={submit} className="space-y-5">
                <SegmentedControl
                    value={direction}
                    options={directions}
                    ariaLabel="Direction"
                    onChange={chooseDirection}
                />
                <Field label="Description">
                    <input
                        autoFocus
                        required
                        value={description}
                        onChange={(event) => setDescription(event.target.value)}
                        placeholder={directions.find((option) => option.value === direction)?.placeholder}
                        className="form-input"
                    />
                </Field>
                <div className="grid grid-cols-2 gap-3">
                    <Field label="Amount">
                        <div className="relative">
                            <span className="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-sm text-fg">
                                $
                            </span>
                            <input
                                required
                                type="number"
                                min="0.01"
                                step="0.01"
                                value={amount}
                                onChange={(event) => setAmount(event.target.value)}
                                placeholder="0.00"
                                className="form-input pl-7 tabular-nums"
                            />
                        </div>
                    </Field>
                    <Field label="Date">
                        <CalendarPicker
                            mode="date"
                            value={date}
                            onChange={setDate}
                            ariaLabel="Choose transaction date"
                        />
                    </Field>
                </div>
                <Field label="Account">
                    {accounts.length ? (
                        <FilterDropdown
                            value={accountId}
                            ariaLabel="Transaction account"
                            noTopMargin
                            onChange={setAccountId}
                            options={accounts.map((account) => ({ value: account.id, label: account.name }))}
                        />
                    ) : (
                        <p className="text-sm font-normal text-fg-muted">Add an account on the Accounts page first.</p>
                    )}
                </Field>
                <Field label="Category">
                    <FilterDropdown
                        value={categoryChoice}
                        ariaLabel="Transaction category"
                        noTopMargin
                        onChange={setCategoryChoice}
                        options={[
                            { value: uncategorizedOption, label: "Uncategorized" },
                            { value: transferOption, label: "Transfer" },
                            ...categoryOptions,
                        ]}
                    />
                </Field>
                {error && <Alert>{error}</Alert>}
                <ModalFooter>
                    <Button onClick={onClose}>Cancel</Button>
                    <Button type="submit" variant="primary" disabled={!accounts.length}>
                        Save transaction
                    </Button>
                </ModalFooter>
            </form>
        </Modal>
    );
}
