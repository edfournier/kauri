import { useState } from "react";
import { Undo2, X } from "lucide-react";
import type { BudgetCategory } from "../../gen/bindings";
import type { CategoryChanges } from "../../hooks/use-categories";
import { Modal } from "../../components/ui/Modal";

type CategoryManagerDialogProps = {
    categories: BudgetCategory[];
    saving: boolean;
    error?: string;
    onClose: () => void;
    onSave: (changes: CategoryChanges) => void;
};

export function CategoryManagerDialog({ categories, saving, error, onClose, onSave }: CategoryManagerDialogProps) {
    const [names, setNames] = useState<Record<string, string>>({});
    const [deleted, setDeleted] = useState<Set<string>>(new Set());

    const nameOf = (category: BudgetCategory) => names[category.id] ?? category.name;
    const kept = categories.filter((category) => !deleted.has(category.id));
    const renames = kept
        .filter((category) => nameOf(category).trim() !== category.name)
        .map((category) => ({ categoryId: category.id, name: nameOf(category).trim() }));
    const deletions = categories.filter((category) => deleted.has(category.id)).map((category) => category.id);

    const groups = [
        { title: "Income", categories: categories.filter((category) => category.kind === "income") },
        { title: "Expenses", categories: categories.filter((category) => category.kind === "expense") },
    ].filter((group) => group.categories.length > 0);

    const hasBlankName = renames.some((rename) => !rename.name);
    const hasChanges = renames.length > 0 || deletions.length > 0;

    function toggleDeleted(categoryId: string) {
        setDeleted((current) => {
            const next = new Set(current);
            if (!next.delete(categoryId)) {
                next.add(categoryId);
            }
            return next;
        });
    }

    return (
        <Modal title="Manage categories" onClose={onClose}>
            <p className="mb-4 text-sm text-stone-500">
                Rename categories or remove ones you no longer use. Removed categories are cleared from their
                transactions.
            </p>

            {error && (
                <p role="alert" className="mb-3 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-800">
                    {error}
                </p>
            )}

            {categories.length > 0 ? (
                <div className="max-h-[60vh] space-y-5 overflow-y-auto pr-3">
                    {groups.map((group) => (
                        <section key={group.title}>
                            <h3 className="mb-1 text-xs font-semibold text-stone-500">{group.title}</h3>
                            <ul className="space-y-2">
                                {group.categories.map((category) =>
                                    deleted.has(category.id) ? (
                                        <li key={category.id} className="flex items-center gap-3 py-1.5">
                                            <span className="min-w-40 flex-1 px-3 text-sm text-stone-400 line-through">
                                                {category.name}
                                            </span>
                                            <button
                                                type="button"
                                                onClick={() => toggleDeleted(category.id)}
                                                className="flex items-center gap-1 text-xs font-medium text-stone-600 hover:text-stone-900"
                                            >
                                                <Undo2 aria-hidden="true" className="size-3.5" />
                                                Undo
                                            </button>
                                        </li>
                                    ) : (
                                        <li key={category.id} className="flex items-center gap-3 py-1.5">
                                            <input
                                                aria-label={`${category.name} category name`}
                                                value={nameOf(category)}
                                                maxLength={40}
                                                onChange={(event) =>
                                                    setNames((current) => ({
                                                        ...current,
                                                        [category.id]: event.target.value,
                                                    }))
                                                }
                                                className="form-input min-w-40 flex-1"
                                            />
                                            <button
                                                type="button"
                                                onClick={() => toggleDeleted(category.id)}
                                                aria-label={`Remove ${category.name}`}
                                                className="rounded-full p-1.5 text-stone-400 hover:bg-rose-50 hover:text-rose-700"
                                            >
                                                <X aria-hidden="true" className="size-4" />
                                            </button>
                                        </li>
                                    ),
                                )}
                            </ul>
                        </section>
                    ))}
                </div>
            ) : (
                <p className="rounded-xl bg-stone-50 px-4 py-8 text-center text-sm text-stone-500">
                    No categories yet.
                </p>
            )}

            {hasBlankName && <p className="mt-3 text-xs text-rose-700">Category names can&apos;t be blank.</p>}

            <div className="mt-6 flex justify-end gap-2">
                <button type="button" onClick={onClose} disabled={saving} className="button-secondary">
                    Cancel
                </button>
                <button
                    type="button"
                    onClick={() => onSave({ renames, deletions })}
                    disabled={saving || !hasChanges || hasBlankName}
                    className="button-primary disabled:opacity-50"
                >
                    {saving ? "Saving…" : "Save"}
                </button>
            </div>
        </Modal>
    );
}
