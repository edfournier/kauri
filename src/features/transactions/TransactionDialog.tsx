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
import { Modal } from "../../components/ui/Modal";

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
        <Modal title="Add a transaction" onClose={onClose}>
            <form onSubmit={submit} className="space-y-4">
                <div className="grid grid-cols-2 gap-1 rounded-xl bg-stone-100 p-1">
                    {directions.map((option) => (
                        <button
                            type="button"
                            key={option.value}
                            aria-pressed={direction === option.value}
                            onClick={() => chooseDirection(option.value)}
                            className={`rounded-lg py-2 text-xs font-medium ${direction === option.value ? "bg-white text-emerald-950 shadow-sm" : "text-stone-500"}`}
                        >
                            {option.label}
                        </button>
                    ))}
                </div>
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
                            <span className="absolute top-1/2 left-3 -translate-y-1/2 text-sm text-stone-400">$</span>
                            <input
                                required
                                type="number"
                                min="0.01"
                                step="0.01"
                                value={amount}
                                onChange={(event) => setAmount(event.target.value)}
                                placeholder="0.00"
                                className="form-input pl-7"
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
                        <p className="text-sm text-stone-500">Add an account on the Accounts page first.</p>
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
                {error && (
                    <p role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                )}
                <p className="text-xs leading-5 text-stone-500">
                    For a refund, choose Money in and the expense category it came back to. For money moved between your
                    own accounts, choose Transfer.
                </p>
                <div className="flex justify-end gap-2 pt-2">
                    <button type="button" onClick={onClose} className="button-secondary">
                        Cancel
                    </button>
                    <button type="submit" disabled={!accounts.length} className="button-primary disabled:opacity-50">
                        Save transaction
                    </button>
                </div>
            </form>
        </Modal>
    );
}
