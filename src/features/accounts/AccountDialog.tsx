import { useState } from "react";
import type { SyntheticEvent } from "react";
import { Field } from "../../components/ui/Field";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { Alert } from "../../components/ui/Alert";
import { Button } from "../../components/ui/Button";
import { Modal, ModalFooter } from "../../components/ui/Modal";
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
        <Modal title={account ? "Edit account" : "Add account"} onClose={onClose} width="max-w-md">
            <form onSubmit={submit} className="space-y-5">
                <Field label="Account name" hint={connected ? "Connected accounts keep their bank’s name." : undefined}>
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
                        className={`form-input ${connected ? "cursor-default border-dashed text-fg-muted hover:border-line focus:border-line" : ""}`}
                    />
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
                {shownError && <Alert>{shownError}</Alert>}
                <ModalFooter>
                    <Button onClick={onClose}>Cancel</Button>
                    <Button type="submit" variant="primary" disabled={saving}>
                        {account ? "Save account" : "Add account"}
                    </Button>
                </ModalFooter>
            </form>
        </Modal>
    );
}
