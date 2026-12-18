import type { ReactNode } from "react";

export function SelectionList({ children }: { children: ReactNode }) {
    return <ul className="divide-y divide-stone-100 overflow-hidden rounded-xl border border-stone-200">{children}</ul>;
}

type SelectionRowProps = {
    selected: boolean;
    children: ReactNode;
};

export function SelectionRow({ selected, children }: SelectionRowProps) {
    return (
        <li
            className={`flex min-h-16 items-center gap-3 px-4 py-2.5 transition ${selected ? "bg-emerald-50/60" : "hover:bg-stone-50"}`}
        >
            {children}
        </li>
    );
}
