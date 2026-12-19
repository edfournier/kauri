import { useRef, useState } from "react";
import { DropdownPopover } from "./DropdownPopover";
import { MenuOption } from "./Menu";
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
                className="flex h-10 w-full items-center justify-between rounded-xl border border-line bg-surface px-3.5 text-sm text-fg transition outline-none hover:border-line-strong focus-visible:border-positive/70 aria-expanded:border-line-strong"
            >
                <span className="truncate">{selectedOption?.label ?? "Select an option"}</span>
                <ChevronDown aria-hidden="true" className="ml-2 size-4 shrink-0 text-fg-subtle" />
            </button>
            {open && (
                <DropdownPopover
                    anchorRef={buttonRef}
                    scrollable={scrollable}
                    className="p-1.5"
                    onClose={() => setOpen(false)}
                >
                    <div role="menu">
                        {options.map((option) => (
                            <MenuOption
                                key={option.value}
                                checked={option.value === value}
                                onClick={() => {
                                    onChange(option.value);
                                    setOpen(false);
                                }}
                            >
                                {option.label}
                            </MenuOption>
                        ))}
                    </div>
                </DropdownPopover>
            )}
        </div>
    );
}
