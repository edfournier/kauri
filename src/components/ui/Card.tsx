import type { HTMLAttributes } from "react";

export function Card({ className = "", children, ...props }: HTMLAttributes<HTMLElement>) {
    return (
        <section
            className={`rounded-2xl border border-line bg-surface shadow-[0_1px_2px_rgb(28_25_23/0.04)] ${className}`}
            {...props}
        >
            {children}
        </section>
    );
}
