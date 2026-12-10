import { useState } from "react";
import type { SyntheticEvent } from "react";
import { FilterDropdown } from "../../components/ui/FilterDropdown";
import { Modal } from "../../components/ui/Modal";
import { accountNumber, accountTypeLabels, canBecomeAccount, suggestedAccountType } from "../../domain/accounts";
import type { AccountType, BankAccount, BankAccountChoice, BankConnection } from "../../gen/bindings";

const typeOptions = Object.entries(accountTypeLabels).map(([value, label]) => ({ value, label }));

type Choice = {
    bankAccount: BankAccount;
    selected: boolean;
    accountType: AccountType;
};

type BankAccountPickerProps = {
    connection: BankConnection;
    saving: boolean;
    error?: string;
    onSkip: () => void;
    onAdd: (choices: BankAccountChoice[]) => void;
};

function initialChoices(connection: BankConnection): Choice[] {
    return connection.accounts
        .filter((bankAccount) => !bankAccount.accountId && canBecomeAccount(bankAccount))
        .map((bankAccount) => ({
            bankAccount,
            selected: true,
            accountType: suggestedAccountType(bankAccount),
        }));
}

export function BankAccountPicker({ connection, saving, error, onSkip, onAdd }: BankAccountPickerProps) {
    const [choices, setChoices] = useState(() => initialChoices(connection));

    const bankName = connection.institutionName ?? "your bank";
    const selected = choices.filter((choice) => choice.selected);

    function change(index: number, changes: Partial<Choice>) {
        setChoices((current) => current.map((choice, i) => (i === index ? { ...choice, ...changes } : choice)));
    }

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();
        onAdd(
            selected.map((choice) => ({
                bankAccountId: choice.bankAccount.id,
                target: { kind: "new", accountType: choice.accountType },
            })),
        );
    }

    return (
        <Modal title={`Add accounts from ${bankName}`} onClose={onSkip} width="max-w-2xl">
            <form onSubmit={submit} className="space-y-4">
                {choices.length ? (
                    <ul className="divide-y divide-stone-100 rounded-xl border border-stone-200">
                        {choices.map((choice, index) => (
                            <ChoiceRow
                                key={choice.bankAccount.id}
                                choice={choice}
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
                        {choices.length ? "Skip for now" : "Done"}
                    </button>
                    {choices.length > 0 && (
                        <button
                            type="submit"
                            disabled={saving || selected.length === 0}
                            className="button-primary disabled:opacity-50"
                        >
                            {saving
                                ? "Adding…"
                                : selected.length === 1
                                  ? "Add 1 account"
                                  : `Add ${selected.length} accounts`}
                        </button>
                    )}
                </div>
            </form>
        </Modal>
    );
}

type ChoiceRowProps = {
    choice: Choice;
    onChange: (changes: Partial<Choice>) => void;
};

function ChoiceRow({ choice, onChange }: ChoiceRowProps) {
    const { bankAccount } = choice;
    const muted = choice.selected ? "" : "text-stone-400";

    return (
        <li className="flex items-center gap-3 px-4 py-2.5">
            <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 text-sm">
                <input
                    type="checkbox"
                    checked={choice.selected}
                    onChange={(event) => onChange({ selected: event.target.checked })}
                    className="size-4 shrink-0 accent-emerald-800"
                />
                <span className={`truncate ${choice.selected ? "text-stone-800" : "text-stone-400"}`}>
                    {bankAccount.name}
                </span>
            </label>

            <span className={`w-16 shrink-0 font-mono text-sm ${muted || "text-stone-500"}`}>
                {accountNumber(bankAccount.mask)}
            </span>

            <div className={`w-40 shrink-0 ${choice.selected ? "" : "invisible"}`}>
                <FilterDropdown
                    value={choice.accountType}
                    options={typeOptions}
                    ariaLabel={`Type for ${bankAccount.name}`}
                    noTopMargin
                    scrollable={false}
                    onChange={(value) => onChange({ accountType: value as AccountType })}
                />
            </div>
        </li>
    );
}
