import { useState } from "react";
import type { SyntheticEvent } from "react";
import { Field } from "../../components/ui/Field";
import { Modal } from "../../components/ui/Modal";
import type { CategoryKind, NewBudgetCategory } from "../../gen/bindings";

const kinds: { value: CategoryKind; label: string; placeholder: string }[] = [
    { value: "expense", label: "Expense", placeholder: "e.g. Pet care" },
    { value: "income", label: "Income", placeholder: "e.g. Salary" },
];

type CategoryDialogProps = {
    saving: boolean;
    onClose: () => void;
    onSave: (category: NewBudgetCategory) => void;
};

export function CategoryDialog({ saving, onClose, onSave }: CategoryDialogProps) {
    const [kind, setKind] = useState<CategoryKind>("expense");
    const [name, setName] = useState("");

    const [error, setError] = useState("");

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        const normalizedName = name.trim();
        if (!normalizedName) {
            setError("Enter a category name.");
            return;
        }
        onSave({ name: normalizedName, kind });
    }

    return (
        <Modal title="Add category" onClose={onClose}>
            <form onSubmit={submit} className="space-y-4">
                <div className="grid grid-cols-2 gap-1 rounded-xl bg-stone-100 p-1">
                    {kinds.map((option) => (
                        <button
                            type="button"
                            key={option.value}
                            onClick={() => setKind(option.value)}
                            aria-pressed={kind === option.value}
                            className={`rounded-lg py-2 text-xs font-medium ${kind === option.value ? "bg-white text-emerald-950 shadow-sm" : "text-stone-500"}`}
                        >
                            {option.label}
                        </button>
                    ))}
                </div>
                <Field label="Category name">
                    <input
                        autoFocus
                        required
                        maxLength={40}
                        value={name}
                        onChange={(event) => {
                            setName(event.target.value);
                            setError("");
                        }}
                        placeholder={kinds.find((option) => option.value === kind)?.placeholder}
                        className="form-input"
                    />
                </Field>
                {error && (
                    <p role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                )}
                <div className="flex justify-end gap-2 pt-2">
                    <button type="button" onClick={onClose} className="button-secondary">
                        Cancel
                    </button>
                    <button type="submit" disabled={saving} className="button-primary disabled:opacity-50">
                        Add category
                    </button>
                </div>
            </form>
        </Modal>
    );
}
