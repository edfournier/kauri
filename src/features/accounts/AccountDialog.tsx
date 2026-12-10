import { useState } from "react";
import type { SyntheticEvent } from "react";
import { Field } from "../../components/ui/Field";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { Modal } from "../../components/ui/Modal";
import { accountTypeLabels } from "../../domain/accounts";
import type { Account, AccountDetails, AccountType } from "../../gen/bindings";

const typeOptions = Object.entries(accountTypeLabels).map(([value, label]) => ({ value, label }));

type AccountDialogProps = {
    account?: Account;
    saving: boolean;
    error?: string;
    onClose: () => void;
    onSave: (details: AccountDetails) => void;
};

export function AccountDialog({ account, saving, error, onClose, onSave }: AccountDialogProps) {
    const [name, setName] = useState(account?.name ?? "");
    const [accountType, setAccountType] = useState<AccountType>(account?.accountType ?? "checking");
    const [validationError, setValidationError] = useState("");

    const connected = account?.link != null;

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        const normalizedName = name.trim();
        if (!normalizedName) {
            setValidationError("Enter an account name.");
            return;
        }
        onSave({ name: normalizedName, accountType });
    }

    const shownError = validationError || error;

    return (
        <Modal title={account ? "Edit account" : "Add account"} onClose={onClose}>
            <form onSubmit={submit} className="space-y-4">
                <Field label="Account name">
                    <input
                        autoFocus={!connected}
                        required
                        readOnly={connected}
                        maxLength={60}
                        value={name}
                        onChange={(event) => {
                            setName(event.target.value);
                            setValidationError("");
                        }}
                        placeholder="e.g. Everyday checking"
                        className={`form-input ${connected ? "bg-stone-50 text-stone-500" : ""}`}
                    />
                    {connected && (
                        <p className="mt-1.5 text-xs text-stone-500">Connected accounts keep their bank&apos;s name.</p>
                    )}
                </Field>
                <Field label="Type">
                    <FilterDropdown
                        value={accountType}
                        options={typeOptions}
                        ariaLabel="Account type"
                        noTopMargin
                        scrollable={false}
                        onChange={(value) => setAccountType(value as AccountType)}
                    />
                </Field>
                {shownError && (
                    <p role="alert" className="text-xs text-rose-700">
                        {shownError}
                    </p>
                )}
                <div className="flex justify-end gap-2 pt-2">
                    <button type="button" onClick={onClose} className="button-secondary">
                        Cancel
                    </button>
                    <button type="submit" disabled={saving} className="button-primary disabled:opacity-50">
                        {account ? "Save account" : "Add account"}
                    </button>
                </div>
            </form>
        </Modal>
    );
}
