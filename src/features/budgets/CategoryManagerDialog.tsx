import { useState } from "react";
import type { BudgetCategory, BudgetCategoryUpdate } from "../../domain/budgets";
import { Modal } from "../../components/ui/Modal";

type CategoryManagerDialogProps = {
    categories: BudgetCategory[];
    saving: boolean;
    error?: string;
    onClose: () => void;
    onUpdate: (categoryId: string, changes: BudgetCategoryUpdate) => void;
    onDelete: (categoryId: string) => void;
};

type CategoryEditorRowProps = {
    category: BudgetCategory;
    saving: boolean;
    onUpdate: CategoryManagerDialogProps["onUpdate"];
    onDelete: CategoryManagerDialogProps["onDelete"];
};

function CategoryEditorRow({ category, saving, onUpdate, onDelete }: CategoryEditorRowProps) {
    const [name, setName] = useState(category.name);
    const [confirmDelete, setConfirmDelete] = useState(false);
    const changed = name.trim() !== category.name;
    const isSummary = ["expenses", "income", "excess"].includes(category.id);
    const canDelete = !isSummary;

    return (
        <li className="flex flex-wrap items-center gap-3 py-1.5">
            <input
                aria-label={`${category.name} category name`}
                value={name}
                maxLength={40}
                disabled={isSummary}
                onChange={(event) => setName(event.target.value)}
                className="form-input min-w-40 flex-1"
            />
            {confirmDelete ? (
                <div className="flex items-center gap-2 text-xs">
                    <span className="text-rose-700">Delete category?</span>
                    <button
                        type="button"
                        disabled={saving}
                        onClick={() => onDelete(category.id)}
                        className="font-semibold text-rose-700 hover:text-rose-900 disabled:opacity-50"
                    >
                        Confirm
                    </button>
                    <button
                        type="button"
                        onClick={() => setConfirmDelete(false)}
                        className="text-stone-500 hover:text-stone-800"
                    >
                        Cancel
                    </button>
                </div>
            ) : (
                <div className="flex items-center gap-3">
                    <button
                        type="button"
                        disabled={saving || !changed || !name.trim()}
                        onClick={() => onUpdate(category.id, { name: isSummary ? category.name : name.trim() })}
                        className="text-xs font-semibold text-emerald-800 hover:text-emerald-950 disabled:opacity-40"
                    >
                        Save
                    </button>
                    {canDelete && (
                        <button
                            type="button"
                            disabled={saving}
                            onClick={() => setConfirmDelete(true)}
                            className="text-xs font-medium text-rose-700 hover:text-rose-900 disabled:opacity-50"
                        >
                            Delete
                        </button>
                    )}
                </div>
            )}
        </li>
    );
}

export function CategoryManagerDialog({
    categories,
    saving,
    error,
    onClose,
    onUpdate,
    onDelete,
}: CategoryManagerDialogProps) {
    return (
        <Modal title="Manage categories" onClose={onClose}>
            <p className="mb-4 text-sm text-stone-500">Edit category names, or remove categories you no longer use.</p>
            {error && (
                <p role="alert" className="mb-3 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-800">
                    {error}
                </p>
            )}
            {categories.length > 0 ? (
                <ul className="max-h-[60vh] space-y-2 overflow-y-auto pr-3">
                    {categories.map((category) => (
                        <CategoryEditorRow
                            key={category.id}
                            category={category}
                            saving={saving}
                            onUpdate={onUpdate}
                            onDelete={onDelete}
                        />
                    ))}
                </ul>
            ) : (
                <p className="rounded-xl bg-stone-50 px-4 py-8 text-center text-sm text-stone-500">
                    No categories yet.
                </p>
            )}
            <div className="mt-4 flex justify-end">
                <button type="button" onClick={onClose} className="button-secondary">
                    Done
                </button>
            </div>
        </Modal>
    );
}
