import type { ReactNode } from "react";

type FilterPanelProps = {
    children: ReactNode;
};

export function FilterPanel({ children }: FilterPanelProps) {
    return (
        <section aria-label="Filters" className="mb-4 flex flex-wrap items-center gap-2">
            {children}
        </section>
    );
}
