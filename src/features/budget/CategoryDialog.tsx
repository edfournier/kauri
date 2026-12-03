import { useState } from "react";
import type { SyntheticEvent } from "react";
import { Field } from "../../components/ui/Field";
import { Modal } from "../../components/ui/Modal";

type CategoryDialogProps = {
    saving: boolean;
    onClose: () => void;
    onSave: (name: string) => void;
};

export function CategoryDialog({ saving, onClose, onSave }: CategoryDialogProps) {
    const [name, setName] = useState("");

    const [error, setError] = useState("");

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        const normalizedName = name.trim();
        if (!normalizedName) {
            setError("Enter a category name.");
            return;
        }
        onSave(normalizedName);
    }

    return (
        <Modal title="Add category" onClose={onClose}>
            <form onSubmit={submit} className="space-y-4">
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
                        placeholder="e.g. Pet care"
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
