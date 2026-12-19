import { useRef, useState } from "react";
import { Plus, Undo2, X } from "lucide-react";
import type { BudgetCategory, CategoryKind } from "../../gen/bindings";
import type { CategoryChanges } from "../../hooks/use-categories";
import { Alert } from "../../components/ui/Alert";
import { Button } from "../../components/ui/Button";
import { IconButton } from "../../components/ui/IconButton";
import { Modal, ModalFooter } from "../../components/ui/Modal";
import { SegmentedControl } from "../../components/ui/SegmentedControl";
import { categoryKindTabs } from "./kinds";

type CategoryManagerDialogProps = {
    categories: BudgetCategory[];
    initialKind: CategoryKind;
    saving: boolean;
    error?: string;
    onClose: () => void;
    onSave: (changes: CategoryChanges) => void;
};

type DraftCategory = {
    key: number;
    kind: CategoryKind;
    name: string;
};

function hasDuplicateName(names: string[]) {
    const normalized = names.map((name) => name.toLowerCase());
    return new Set(normalized).size !== normalized.length;
}

export function CategoryManagerDialog({
    categories,
    initialKind,
    saving,
    error,
    onClose,
    onSave,
}: CategoryManagerDialogProps) {
    const [kind, setKind] = useState(initialKind);
    const [names, setNames] = useState<Record<string, string>>({});
    const [deleted, setDeleted] = useState<Set<string>>(new Set());
    const [drafts, setDrafts] = useState<DraftCategory[]>([]);
    const nextDraftKey = useRef(0);

    const nameOf = (category: BudgetCategory) => names[category.id] ?? category.name;
    const kept = categories.filter((category) => !deleted.has(category.id));

    const renames = kept
        .filter((category) => nameOf(category).trim() !== category.name)
        .map((category) => ({ categoryId: category.id, name: nameOf(category).trim() }));
    const deletions = categories.filter((category) => deleted.has(category.id)).map((category) => category.id);
    const additions = drafts
        .map((draft) => ({ kind: draft.kind, name: draft.name.trim() }))
        .filter((addition) => addition.name);

    const shownCategories = categories.filter((category) => category.kind === kind);
    const shownDrafts = drafts.filter((draft) => draft.kind === kind);

    const hasBlankName = renames.some((rename) => !rename.name);
    const hasDuplicate = categoryKindTabs.some((tab) =>
        hasDuplicateName([
            ...kept.filter((category) => category.kind === tab.value).map((category) => nameOf(category).trim()),
            ...additions.filter((addition) => addition.kind === tab.value).map((addition) => addition.name),
        ]),
    );
    const hasChanges = renames.length > 0 || deletions.length > 0 || additions.length > 0;

    function toggleDeleted(categoryId: string) {
        setDeleted((current) => {
            const next = new Set(current);
            if (!next.delete(categoryId)) {
                next.add(categoryId);
            }
            return next;
        });
    }

    function addDraft() {
        const key = nextDraftKey.current++;
        setDrafts((current) => [...current, { key, kind, name: "" }]);
    }

    function renameDraft(key: number, name: string) {
        setDrafts((current) => current.map((draft) => (draft.key === key ? { ...draft, name } : draft)));
    }

    function removeDraft(key: number) {
        setDrafts((current) => current.filter((draft) => draft.key !== key));
    }

    return (
        <Modal
            title="Manage categories"
            description="Add, rename or remove categories. Removed categories are cleared from their transactions."
            onClose={onClose}
        >
            {error && <Alert className="mb-4">{error}</Alert>}

            <SegmentedControl value={kind} options={categoryKindTabs} ariaLabel="Category kind" onChange={setKind} />

            <ul className="mt-4 space-y-1.5">
                {shownCategories.map((category) =>
                    deleted.has(category.id) ? (
                        <li
                            key={category.id}
                            className="flex h-10 animate-fade-in items-center gap-2 rounded-xl border border-dashed border-negative/20 bg-negative-soft/60 pr-1"
                        >
                            <span className="min-w-40 flex-1 truncate px-3.5 text-sm text-fg-muted line-through">
                                {category.name}
                            </span>
                            <Button variant="ghost" size="sm" icon={Undo2} onClick={() => toggleDeleted(category.id)}>
                                Undo
                            </Button>
                        </li>
                    ) : (
                        <li key={category.id} className="flex items-center gap-2">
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
                            <IconButton
                                icon={X}
                                label={`Remove ${category.name}`}
                                tone="danger"
                                onClick={() => toggleDeleted(category.id)}
                            />
                        </li>
                    ),
                )}
                {shownDrafts.map((draft) => (
                    <li key={draft.key} className="flex items-center gap-2">
                        <input
                            autoFocus
                            aria-label="New category name"
                            placeholder="New category name"
                            value={draft.name}
                            maxLength={40}
                            onChange={(event) => renameDraft(draft.key, event.target.value)}
                            className="form-input min-w-40 flex-1"
                        />
                        <IconButton
                            icon={X}
                            label="Remove new category"
                            tone="danger"
                            onClick={() => removeDraft(draft.key)}
                        />
                    </li>
                ))}
            </ul>

            <Button
                variant="ghost"
                size="sm"
                icon={Plus}
                onClick={addDraft}
                className={shownCategories.length || shownDrafts.length ? "mt-2" : ""}
            >
                Add category
            </Button>

            {hasBlankName && <p className="mt-3 text-xs text-negative">Category names can&apos;t be blank.</p>}
            {hasDuplicate && <p className="mt-3 text-xs text-negative">Each category name can only be used once.</p>}

            <ModalFooter>
                <Button onClick={onClose} disabled={saving}>
                    Cancel
                </Button>
                <Button
                    variant="primary"
                    onClick={() => onSave({ deletions, renames, additions })}
                    disabled={saving || !hasChanges || hasBlankName || hasDuplicate}
                >
                    {saving ? "Saving…" : "Save"}
                </Button>
            </ModalFooter>
        </Modal>
    );
}
