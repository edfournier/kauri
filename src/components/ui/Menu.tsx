import type { ReactNode } from "react";
import { Check } from "lucide-react";

type MenuOptionProps = {
    checked: boolean;
    onClick: () => void;
    children: ReactNode;
};

export function MenuOption({ checked, onClick, children }: MenuOptionProps) {
    return (
        <button
            type="button"
            role="menuitemradio"
            aria-checked={checked}
            onClick={onClick}
            className={`flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-sm transition outline-none hover:bg-tint/[0.045] focus-visible:bg-tint/[0.045] text-fg`}
        >
            <span className="truncate">{children}</span>
            {checked && <Check aria-hidden="true" className="size-4 shrink-0 text-positive" />}
        </button>
    );
}

export function MenuLabel({ children }: { children: ReactNode }) {
    return <div className="eyebrow px-3 pt-2 pb-1">{children}</div>;
}

export function MenuSeparator() {
    return <div role="separator" className="-mx-1.5 my-1.5 h-px bg-line" />;
}
