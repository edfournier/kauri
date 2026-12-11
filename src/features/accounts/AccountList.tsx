import { Pencil, Trash2 } from "lucide-react";
import { accountNumber, accountTypeLabels } from "../../domain/accounts";
import type { Account } from "../../gen/bindings";

const columns = "grid-cols-[minmax(160px,2fr)_minmax(110px,1fr)_minmax(90px,1fr)_88px]";

type AccountListProps = {
    accounts: Account[];
    onEdit: (account: Account) => void;
    onDelete?: (account: Account) => void;
};

export function AccountList({ accounts, onEdit, onDelete }: AccountListProps) {
    return (
        <>
            <div
                className={`grid ${columns} gap-4 border-b border-stone-100 px-5 py-3 text-[10px] font-semibold tracking-[0.14em] text-stone-400 uppercase`}
            >
                <span>Account</span>
                <span>Account number</span>
                <span>Type</span>
                <span className="sr-only">Actions</span>
            </div>
            <ul className="divide-y divide-stone-100">
                {accounts.map((account) => (
                    <li key={account.id} className={`grid ${columns} items-center gap-4 px-5 py-3`}>
                        <span className="truncate text-sm">{account.name}</span>
                        <span className="font-mono text-xs text-stone-500">{accountNumber(account.link?.mask)}</span>
                        <span className="text-xs text-stone-500">{accountTypeLabels[account.accountType]}</span>
                        <span className="flex justify-end gap-1">
                            <button
                                type="button"
                                aria-label={`Edit ${account.name}`}
                                onClick={() => onEdit(account)}
                                className="grid size-8 place-items-center rounded-lg text-stone-500 hover:bg-stone-100 hover:text-stone-800"
                            >
                                <Pencil aria-hidden="true" className="size-4" />
                            </button>
                            {onDelete && (
                                <button
                                    type="button"
                                    aria-label={`Delete ${account.name}`}
                                    onClick={() => onDelete(account)}
                                    className="grid size-8 place-items-center rounded-lg text-stone-500 hover:bg-rose-50 hover:text-rose-700"
                                >
                                    <Trash2 aria-hidden="true" className="size-4" />
                                </button>
                            )}
                        </span>
                    </li>
                ))}
            </ul>
        </>
    );
}
