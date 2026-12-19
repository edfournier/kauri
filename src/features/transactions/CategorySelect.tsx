import { useRef, useState } from "react";
import type { BudgetCategory, TransactionClassification, TransactionDirection } from "../../gen/bindings";
import { DropdownPopover } from "../../components/ui/DropdownPopover";
import { MenuLabel, MenuOption, MenuSeparator } from "../../components/ui/Menu";
import { categoryGroupsFor } from "../../domain/transactions";
import { ChevronDown } from "lucide-react";

type CategorySelectProps = {
    categories: BudgetCategory[];
    direction: TransactionDirection;
    value: TransactionClassification;
    transactionDescription: string;
    disabled: boolean;
    onChange: (classification: TransactionClassification) => void;
};

export function CategorySelect({
    categories,
    direction,
    value,
    transactionDescription,
    disabled,
    onChange,
}: CategorySelectProps) {
    const [open, setOpen] = useState(false);
    const buttonRef = useRef<HTMLButtonElement>(null);
    const groups = categoryGroupsFor(direction, categories);
    const selectedCategory =
        value.kind === "category" ? categories.find((category) => category.id === value.categoryId) : undefined;
    const uncategorized = value.kind !== "transfer" && !selectedCategory;

    function choose(classification: TransactionClassification) {
        onChange(classification);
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
                className={`relative h-8 w-40 max-w-full overflow-hidden rounded-full border border-line-strong bg-surface px-3 text-left text-xs font-medium transition hover:border-fg-subtle aria-expanded:border-fg-subtle disabled:opacity-100 text-fg`}
            >
                <span className="block truncate pr-5">
                    {value.kind === "transfer" ? "Transfer" : (selectedCategory?.name ?? "Uncategorized")}
                </span>
                <ChevronDown
                    aria-hidden="true"
                    className="absolute top-1/2 right-2.5 size-3.5 -translate-y-1/2 text-fg-subtle"
                />
            </button>
            {open && (
                <DropdownPopover anchorRef={buttonRef} minWidth={192} className="p-1.5" onClose={() => setOpen(false)}>
                    <div role="menu">
                        <MenuOption checked={uncategorized} onClick={() => choose({ kind: "uncategorized" })}>
                            Uncategorized
                        </MenuOption>
                        <MenuOption checked={value.kind === "transfer"} onClick={() => choose({ kind: "transfer" })}>
                            Transfer
                        </MenuOption>
                        {groups.map((group) => (
                            <div key={group.kind} role="group" aria-label={group.title}>
                                <MenuSeparator />
                                <MenuLabel>{group.title}</MenuLabel>
                                {group.categories.map((category) => (
                                    <MenuOption
                                        key={category.id}
                                        checked={category.id === selectedCategory?.id}
                                        onClick={() => choose({ kind: "category", categoryId: category.id })}
                                    >
                                        {category.name}
                                    </MenuOption>
                                ))}
                            </div>
                        ))}
                    </div>
                </DropdownPopover>
            )}
        </div>
    );
}
