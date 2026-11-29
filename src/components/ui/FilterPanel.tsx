import type { ReactNode } from "react";

type FilterPanelProps = {
    children: ReactNode;
};

export function FilterPanel({ children }: FilterPanelProps) {
    return (
        <section className="mb-4 grid gap-3 rounded-2xl border border-stone-200 bg-white p-4 sm:grid-cols-2 lg:grid-cols-[minmax(220px,1fr)_160px_160px_160px_180px] lg:items-end">
            {children}
        </section>
    );
}
