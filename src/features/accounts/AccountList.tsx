import { Pencil, Trash2 } from "lucide-react";
import { IconButton } from "../../components/ui/IconButton";
import { accountNumber, accountTypeLabels } from "../../domain/accounts";
import type { Account } from "../../gen/bindings";

const columns = "grid-cols-[minmax(160px,2fr)_minmax(110px,1fr)_minmax(90px,1fr)_76px]";

type AccountListProps = {
    accounts: Account[];
    onEdit: (account: Account) => void;
    onDelete?: (account: Account) => void;
};

export function AccountList({ accounts, onEdit, onDelete }: AccountListProps) {
    return (
        <>
            <div className={`grid ${columns} eyebrow gap-4 px-5 py-2.5`}>
                <span>Account</span>
                <span>Account number</span>
                <span>Type</span>
                <span className="sr-only">Actions</span>
            </div>
            <ul className="divide-y divide-line/70 border-t border-line/70">
                {accounts.map((account) => {
                    return (
                        <li
                            key={account.id}
                            className={`group grid ${columns} items-center gap-4 px-5 py-3 transition-colors hover:bg-tint/[0.022]`}
                        >
                            <span className="truncate text-sm font-medium text-fg">{account.name}</span>
                            <span className="text-sm text-fg">{accountNumber(account.link?.mask)}</span>
                            <span className="text-sm text-fg">{accountTypeLabels[account.accountType]}</span>
                            <span className="flex justify-end gap-0.5 opacity-60 transition group-focus-within:opacity-100 group-hover:opacity-100">
                                <IconButton
                                    icon={Pencil}
                                    label={`Edit ${account.name}`}
                                    onClick={() => onEdit(account)}
                                />
                                {onDelete && (
                                    <IconButton
                                        icon={Trash2}
                                        label={`Delete ${account.name}`}
                                        tone="danger"
                                        onClick={() => onDelete(account)}
                                    />
                                )}
                            </span>
                        </li>
                    );
                })}
            </ul>
        </>
    );
}
