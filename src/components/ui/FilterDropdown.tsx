import { useRef, useState } from "react";
import { DropdownPopover } from "./DropdownPopover";
import { ChevronDown } from "lucide-react";

export type DropdownOption = {
    value: string;
    label: string;
};

type FilterDropdownProps = {
    value: string;
    options: DropdownOption[];
    ariaLabel: string;
    className?: string;
    noTopMargin?: boolean;
    scrollable?: boolean;
    onChange: (value: string) => void;
};

export function FilterDropdown({
    value,
    options,
    ariaLabel,
    className = "",
    noTopMargin = false,
    scrollable = true,
    onChange,
}: FilterDropdownProps) {
    const [open, setOpen] = useState(false);
    const buttonRef = useRef<HTMLButtonElement>(null);
    const selectedOption = options.find((option) => option.value === value);

    return (
        <div className={`relative ${noTopMargin ? "" : "mt-1.5"} ${className}`}>
            <button
                ref={buttonRef}
                type="button"
                aria-label={ariaLabel}
                aria-haspopup="menu"
                aria-expanded={open}
                onClick={() => setOpen((current) => !current)}
                onKeyDown={(event) => {
                    if (event.key === "Escape") {
                        setOpen(false);
                    }
                }}
                className="flex h-11 w-full items-center justify-between rounded-xl border border-stone-200 bg-white px-3 text-sm text-stone-800 outline-none transition hover:border-stone-300 focus-visible:border-emerald-700 focus-visible:ring-2 focus-visible:ring-emerald-800/10"
            >
                <span className="truncate">{selectedOption?.label ?? "Select an option"}</span>
                <ChevronDown aria-hidden="true" className="ml-2 size-4 shrink-0 text-stone-600" />
            </button>
            {open && (
                <DropdownPopover
                    anchorRef={buttonRef}
                    scrollable={scrollable}
                    className="rounded-xl border border-stone-200 bg-white p-1.5 shadow-xl"
                    onClose={() => setOpen(false)}
                >
                    <div role="menu">
                        {options.map((option) => (
                            <button
                                key={option.value}
                                type="button"
                                role="menuitemradio"
                                aria-checked={option.value === value}
                                onClick={() => {
                                    onChange(option.value);
                                    setOpen(false);
                                }}
                                className={`w-full rounded-lg px-3 py-2 text-left text-sm transition hover:bg-stone-100 focus-visible:outline-2 focus-visible:outline-emerald-800 ${option.value === value ? "bg-stone-100 font-medium text-stone-900" : "text-stone-700"}`}
                            >
                                {option.label}
                            </button>
                        ))}
                    </div>
                </DropdownPopover>
            )}
        </div>
    );
}
