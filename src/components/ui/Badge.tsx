import type { ReactNode } from "react";

type BadgeTone = "accent" | "warning";

type BadgeProps = {
    tone: BadgeTone;
    className?: string;
    children: ReactNode;
};

const toneStyles: Record<BadgeTone, string> = {
    accent: "border-positive/15 bg-accent-soft text-positive",
    warning: "border-warning/15 bg-warning-soft text-warning",
};

export function Badge({ tone, className = "", children }: BadgeProps) {
    return (
        <span
            className={`inline-flex items-center gap-1 rounded-full border px-2 py-px text-[11px] font-medium whitespace-nowrap ${toneStyles[tone]} ${className}`}
        >
            {children}
        </span>
    );
}
