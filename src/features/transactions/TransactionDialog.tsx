import { useState } from "react";
import type { SyntheticEvent } from "react";
import type { BudgetCategory } from "../../domain/budgets";
import type { NewTransaction, TransactionKind } from "../../domain/transactions";
import { Field } from "../../components/ui/Field";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { CalendarPicker } from "../../components/ui/CalendarPicker";
import { Modal } from "../../components/ui/Modal";

const kinds: TransactionKind[] = ["expense", "income", "refund"];

type TransactionDialogProps = {
    categories: BudgetCategory[];
    onClose: () => void;
    onSave: (transaction: NewTransaction) => void;
};

export function TransactionDialog({ categories, onClose, onSave }: TransactionDialogProps) {
    const [kind, setKind] = useState<TransactionKind>("expense");
    const [description, setDescription] = useState("");
    const [date, setDate] = useState(() => new Date().toISOString().slice(0, 10));
    const [amount, setAmount] = useState("");

    const [categoryId, setCategoryId] = useState(categories[0]?.id ?? "");
    const [error, setError] = useState("");

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        const cents = Math.round(Number(amount) * 100);
        if (!description.trim() || !date || !Number.isFinite(cents) || cents <= 0) {
            setError("Add a description, date, and amount greater than zero.");
            return;
        }
        onSave({
            date,
            description: description.trim(),
            merchant: description.trim(),
            amountCents: cents,
            kind,
            status: "posted",
            categoryId: kind === "income" ? undefined : categoryId || undefined,
            accountLabel: kind === "income" ? "Manual income" : "Manual",
        });
    }

    return (
        <Modal title="Add a transaction" onClose={onClose}>
            <form onSubmit={submit} className="space-y-4">
                <div className="grid grid-cols-3 gap-1 rounded-xl bg-stone-100 p-1">
                    {kinds.map((value) => (
                        <button
                            type="button"
                            key={value}
                            onClick={() => setKind(value)}
                            className={`rounded-lg py-2 text-xs font-medium capitalize ${kind === value ? "bg-white text-emerald-950 shadow-sm" : "text-stone-500"}`}
                        >
                            {value}
                        </button>
                    ))}
                </div>
                <Field label="Description">
                    <input
                        autoFocus
                        required
                        value={description}
                        onChange={(event) => setDescription(event.target.value)}
                        placeholder={
                            kind === "income"
                                ? "e.g. Paycheck"
                                : kind === "refund"
                                  ? "e.g. Returned item"
                                  : "e.g. Grocery store"
                        }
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
                <div className={kind === "income" ? "invisible" : undefined} aria-hidden={kind === "income"}>
                    <Field label="Category">
                        <FilterDropdown
                            value={categoryId}
                            ariaLabel="Transaction category"
                            noTopMargin
                            onChange={setCategoryId}
                            options={[
                                { value: "", label: "Uncategorized" },
                                ...categories.map((category) => ({ value: category.id, label: category.name })),
                            ]}
                        />
                    </Field>
                </div>
                {error && (
                    <p role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                )}
                <p className="text-xs leading-5 text-stone-500">Add income manually without linking a bank account.</p>
                <div className="flex justify-end gap-2 pt-2">
                    <button type="button" onClick={onClose} className="button-secondary">
                        Cancel
                    </button>
                    <button type="submit" className="button-primary">
                        Save transaction
                    </button>
                </div>
            </form>
        </Modal>
    );
}
