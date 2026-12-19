import type { ReactNode } from "react";

export function SelectionList({ children }: { children: ReactNode }) {
    return (
        <ul className="divide-y divide-line overflow-hidden rounded-xl border border-line bg-surface">{children}</ul>
    );
}

type SelectionRowProps = {
    selected: boolean;
    control: ReactNode;
    children: ReactNode;
};

export function SelectionRow({ selected, control, children }: SelectionRowProps) {
    return (
        <li>
            <label
                className={`flex min-h-16 cursor-pointer items-center gap-3 px-4 py-2.5 text-sm transition ${selected ? "bg-accent-soft/60 shadow-[inset_2px_0_0_var(--color-positive)]" : "hover:bg-tint/[0.025]"}`}
            >
                {control}
                {children}
            </label>
        </li>
    );
}
