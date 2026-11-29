import { useRef, useState } from "react";
import type { BudgetCategory } from "../../domain/budgets";
import { DropdownPopover } from "../../components/ui/DropdownPopover";
import { ChevronDown } from "lucide-react";

type CategorySelectProps = {
    categories: BudgetCategory[];
    value?: string;
    transactionDescription: string;
    disabled: boolean;
    onChange: (categoryId?: string) => void;
};

export function CategorySelect({ categories, value, transactionDescription, disabled, onChange }: CategorySelectProps) {
    const [open, setOpen] = useState(false);
    const buttonRef = useRef<HTMLButtonElement>(null);
    const selectedCategory = categories.find((category) => category.id === value);

    function selectCategory(categoryId?: string) {
        onChange(categoryId);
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
                <span className="block truncate pr-5">{selectedCategory?.name ?? "Uncategorized"}</span>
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
                        <button
                            type="button"
                            role="menuitemradio"
                            aria-checked={!selectedCategory}
                            onClick={() => selectCategory()}
                            className="flex w-full rounded-lg p-1.5 text-left hover:bg-stone-100 focus-visible:outline-2 focus-visible:outline-emerald-800"
                        >
                            <span className="block truncate rounded-md px-2.5 py-2 text-left text-xs text-stone-700">
                                Uncategorized
                            </span>
                        </button>
                        {categories.map((category) => (
                            <button
                                key={category.id}
                                type="button"
                                role="menuitemradio"
                                aria-checked={category.id === selectedCategory?.id}
                                onClick={() => selectCategory(category.id)}
                                className="flex w-full rounded-lg p-1.5 text-left hover:bg-stone-100 focus-visible:outline-2 focus-visible:outline-emerald-800"
                            >
                                <span className="block truncate rounded-md px-2.5 py-2 text-left text-xs text-stone-700">
                                    {category.name}
                                </span>
                            </button>
                        ))}
                    </div>
                </DropdownPopover>
            )}
        </div>
    );
}
