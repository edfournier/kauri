import { useRef, useState } from "react";
import type { ReactNode } from "react";
import type { BudgetCategory, TransactionClassification, TransactionDirection } from "../../gen/bindings";
import { DropdownPopover } from "../../components/ui/DropdownPopover";
import { categoryGroupsFor } from "../../domain/transactions";
import { ChevronDown } from "lucide-react";

type CategorySelectProps = {
    categories: BudgetCategory[];
    direction: TransactionDirection;
    value: TransactionClassification;
    linkedAccountName?: string;
    transactionDescription: string;
    disabled: boolean;
    onChange: (classification: TransactionClassification) => void;
    onLinkTransfer: () => void;
    onUnlinkTransfer: () => void;
};

type MenuItemProps = {
    checked?: boolean;
    onClick: () => void;
    children: ReactNode;
};

function MenuItem({ checked, onClick, children }: MenuItemProps) {
    return (
        <button
            type="button"
            role={checked === undefined ? "menuitem" : "menuitemradio"}
            aria-checked={checked}
            onClick={onClick}
            className="flex w-full rounded-lg p-1.5 text-left hover:bg-stone-100 focus-visible:outline-2 focus-visible:outline-emerald-800"
        >
            <span className="block truncate rounded-md px-2.5 py-2 text-left text-xs text-stone-700">{children}</span>
        </button>
    );
}

export function CategorySelect({
    categories,
    direction,
    value,
    linkedAccountName,
    transactionDescription,
    disabled,
    onChange,
    onLinkTransfer,
    onUnlinkTransfer,
}: CategorySelectProps) {
    const [open, setOpen] = useState(false);
    const buttonRef = useRef<HTMLButtonElement>(null);
    const groups = categoryGroupsFor(direction, categories);
    const selectedCategory =
        value.kind === "category" ? categories.find((category) => category.id === value.categoryId) : undefined;

    function choose(classification: TransactionClassification) {
        onChange(classification);
        setOpen(false);
    }

    function act(action: () => void) {
        action();
        setOpen(false);
    }

    return (
        <div className="relative inline-flex max-w-full">
            <button
                ref={buttonRef}
                type="button"
                aria-label={`Category for ${transactionDescription}`}
                aria-haspopup="menu"
                aria-expanded={open}
                disabled={disabled}
                onClick={() => setOpen((current) => !current)}
                onKeyDown={(event) => {
                    if (event.key === "Escape") {
                        setOpen(false);
                    }
                }}
                className="relative h-8 w-36 max-w-full overflow-hidden rounded-full border border-stone-200 bg-white px-3 text-left text-xs font-medium text-stone-700 transition hover:border-stone-400 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-800 disabled:opacity-100"
            >
                <span className="block truncate pr-5">
                    {value.kind === "transfer"
                        ? linkedAccountName
                            ? `Transfer · ${linkedAccountName}`
                            : "Transfer"
                        : (selectedCategory?.name ?? "Uncategorized")}
                </span>
                <span
                    aria-hidden="true"
                    className="absolute top-1/2 right-1 grid size-4 -translate-y-1/2 place-items-center rounded-full bg-white text-stone-700 shadow-sm"
                >
                    <ChevronDown aria-hidden="true" className="size-3" />
                </span>
            </button>
            {open && (
                <DropdownPopover
                    anchorRef={buttonRef}
                    minWidth={192}
                    className="rounded-xl border border-stone-200 bg-white p-1.5 shadow-xl"
                    onClose={() => setOpen(false)}
                >
                    <div role="menu">
                        <MenuItem
                            checked={value.kind !== "transfer" && !selectedCategory}
                            onClick={() => choose({ kind: "uncategorized" })}
                        >
                            Uncategorized
                        </MenuItem>
                        <MenuItem checked={value.kind === "transfer"} onClick={() => choose({ kind: "transfer" })}>
                            Transfer
                        </MenuItem>
                        {value.kind === "transfer" &&
                            (linkedAccountName ? (
                                <MenuItem onClick={() => act(onUnlinkTransfer)}>Unlink other side</MenuItem>
                            ) : (
                                <MenuItem onClick={() => act(onLinkTransfer)}>Link other side…</MenuItem>
                            ))}
                        {groups.map((group) => (
                            <div key={group.kind} role="group" aria-label={group.title}>
                                <div className="px-4 pt-2.5 pb-1 text-[10px] font-semibold tracking-[0.14em] text-stone-400 uppercase">
                                    {group.title}
                                </div>
                                {group.categories.map((category) => (
                                    <MenuItem
                                        key={category.id}
                                        checked={category.id === selectedCategory?.id}
                                        onClick={() => choose({ kind: "category", categoryId: category.id })}
                                    >
                                        {category.name}
                                    </MenuItem>
                                ))}
                            </div>
                        ))}
                    </div>
                </DropdownPopover>
            )}
        </div>
    );
}
