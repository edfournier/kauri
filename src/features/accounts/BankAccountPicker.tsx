import { useState } from "react";
import type { SyntheticEvent } from "react";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import type { DropdownOption } from "../../components/ui/FilterDropdown";
import { Modal } from "../../components/ui/Modal";
import { accountNumber, accountTypeLabels, canBecomeAccount, suggestedAccountType } from "../../domain/accounts";
import type { Account, BankAccount, BankAccountChanges, BankAccountTarget, BankConnection } from "../../gen/bindings";

const NEW_ACCOUNT = "";

type Choice = {
    bankAccount: BankAccount;
    linked: boolean;
    linkedAccount?: Account;
    selected: boolean;
    existingAccountId: string;
};

type BankAccountPickerProps = {
    connection: BankConnection;
    accounts: Account[];
    afterConnect: boolean;
    saving: boolean;
    error?: string;
    onSkip: () => void;
    onSave: (changes: BankAccountChanges) => void;
};

function sameName(account: Account, bankAccount: BankAccount) {
    const bankName = bankAccount.name.trim() || "Bank account";
    return account.name.localeCompare(bankName, undefined, { sensitivity: "accent" }) === 0;
}

function initialChoices(connection: BankConnection, accounts: Account[], afterConnect: boolean): Choice[] {
    const unlinkedAccounts = accounts.filter((account) => !account.link);
    const suggested = new Set<string>();

    return connection.accounts.filter(canBecomeAccount).map((bankAccount) => {
        const linkedAccount = accounts.find((account) => account.id === bankAccount.accountId);
        const linked = Boolean(bankAccount.accountId);
        const matches = linked
            ? []
            : unlinkedAccounts.filter((account) => sameName(account, bankAccount) && !suggested.has(account.id));
        const match = matches.length === 1 ? matches[0] : undefined;
        if (match) {
            suggested.add(match.id);
        }

        return {
            bankAccount,
            linked,
            linkedAccount,
            selected: afterConnect || linked,
            existingAccountId: match?.id ?? NEW_ACCOUNT,
        };
    });
}

function target(choice: Choice): BankAccountTarget {
    return choice.existingAccountId === NEW_ACCOUNT
        ? { kind: "new", accountType: suggestedAccountType(choice.bankAccount) }
        : { kind: "existing", accountId: choice.existingAccountId };
}

function changesFrom(choices: Choice[]): BankAccountChanges {
    return {
        add: choices
            .filter((choice) => choice.selected && !choice.linked)
            .map((choice) => ({ bankAccountId: choice.bankAccount.id, target: target(choice) })),
        unlink: choices.filter((choice) => !choice.selected && choice.linked).map((choice) => choice.bankAccount.id),
    };
}

export function BankAccountPicker({
    connection,
    accounts,
    afterConnect,
    saving,
    error,
    onSkip,
    onSave,
}: BankAccountPickerProps) {
    const [choices, setChoices] = useState(() => initialChoices(connection, accounts, afterConnect));

    const bankName = connection.institutionName ?? "your bank";

    const unlinkedAccounts = accounts.filter((account) => !account.link);
    const changes = changesFrom(choices);
    const changed = changes.add.length + changes.unlink.length > 0;

    function change(index: number, changes: Partial<Choice>) {
        setChoices((current) =>
            current.map((choice, i) => {
                if (i !== index) {
                    return choice;
                }
                const next = { ...choice, ...changes };
                const takenElsewhere = current.some(
                    (other, j) =>
                        j !== index &&
                        other.selected &&
                        other.existingAccountId !== NEW_ACCOUNT &&
                        other.existingAccountId === next.existingAccountId,
                );
                return next.selected && takenElsewhere ? { ...next, existingAccountId: NEW_ACCOUNT } : next;
            }),
        );
    }

    function targetOptions(index: number): DropdownOption[] {
        const takenElsewhere = new Set(
            choices.filter((choice, i) => i !== index && choice.selected).map((choice) => choice.existingAccountId),
        );
        return [
            { value: NEW_ACCOUNT, label: "New account" },
            ...unlinkedAccounts
                .filter((account) => !takenElsewhere.has(account.id))
                .map((account) => ({
                    value: account.id,
                    label: `Link to ${account.name} (${accountTypeLabels[account.accountType]})`,
                })),
        ];
    }

    function typeOf(choice: Choice) {
        const existing = unlinkedAccounts.find((account) => account.id === choice.existingAccountId);
        return (choice.linkedAccount ?? existing)?.accountType ?? suggestedAccountType(choice.bankAccount);
    }

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        onSave(changes);
    }

    return (
        <Modal
            title={`${afterConnect ? "Add" : "Manage"} accounts from ${bankName}`}
            onClose={onSkip}
            width="max-w-2xl"
        >
            <form onSubmit={submit} className="space-y-4">
                {choices.length > 0 && (
                    <div className="space-y-2 text-sm leading-6 text-stone-500">
                        <p>
                            Select which accounts to link. Linked accounts bring their transactions into Kauri. You can
                            link to an existing manual account so its history continues.
                        </p>
                        <p>Unselect an account to unlink it, and it becomes a manually tracked account.</p>
                    </div>
                )}

                {choices.length ? (
                    <ul className="divide-y divide-stone-100 rounded-xl border border-stone-200">
                        {choices.map((choice, index) => (
                            <ChoiceRow
                                key={choice.bankAccount.id}
                                choice={choice}
                                accountType={accountTypeLabels[typeOf(choice)]}
                                targetOptions={unlinkedAccounts.length ? targetOptions(index) : undefined}
                                onChange={(changes) => change(index, changes)}
                            />
                        ))}
                    </ul>
                ) : (
                    <p className="text-sm text-stone-500">This bank has no accounts Kauri can add.</p>
                )}

                {error && (
                    <p role="alert" className="text-xs text-rose-700">
                        {error}
                    </p>
                )}

                <div className="flex justify-end gap-2 pt-2">
                    <button type="button" onClick={onSkip} className="button-secondary">
                        {!choices.length ? "Done" : afterConnect ? "Skip for now" : "Cancel"}
                    </button>
                    {choices.length > 0 && (
                        <button
                            type="submit"
                            disabled={saving || !changed}
                            className="button-primary disabled:opacity-50"
                        >
                            {saving ? "Saving…" : "Save"}
                        </button>
                    )}
                </div>
            </form>
        </Modal>
    );
}

type ChoiceRowProps = {
    choice: Choice;
    accountType: string;
    targetOptions?: DropdownOption[];
    onChange: (changes: Partial<Choice>) => void;
};

function ChoiceRow({ choice, accountType, targetOptions, onChange }: ChoiceRowProps) {
    const { bankAccount, linked, selected } = choice;
    const muted = selected ? "text-stone-500" : "text-stone-400";

    return (
        <li className="flex items-center gap-3 px-4 py-2.5">
            <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 text-sm">
                <input
                    type="checkbox"
                    checked={selected}
                    onChange={(event) => onChange({ selected: event.target.checked })}
                    className="size-4 shrink-0 accent-emerald-800"
                />
                <span className={`truncate ${selected ? "text-stone-800" : "text-stone-400"}`}>{bankAccount.name}</span>
            </label>

            <span className={`w-16 shrink-0 font-mono text-sm ${muted}`}>{accountNumber(bankAccount.mask)}</span>

            <span className={`w-24 shrink-0 text-xs ${muted}`}>{accountType}</span>

            <div className="flex h-11 w-48 shrink-0 items-center text-xs text-stone-500 [&>*]:w-full">
                {linked ? (
                    selected ? (
                        "Linked"
                    ) : (
                        "Moves to \u201cManual\u201d"
                    )
                ) : !selected ? null : targetOptions ? (
                    <FilterDropdown
                        value={choice.existingAccountId}
                        options={targetOptions}
                        ariaLabel={`Link ${bankAccount.name} to`}
                        noTopMargin
                        onChange={(existingAccountId) => onChange({ existingAccountId })}
                    />
                ) : (
                    "New account"
                )}
            </div>
        </li>
    );
}
