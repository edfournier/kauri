import type { ReactNode } from "react";
import { Card } from "./Card";

type StatCardProps = {
    label: string;
    value: ReactNode;
    children?: ReactNode;
};

export function StatCard({ label, value, children }: StatCardProps) {
    return (
        <Card className="flex flex-col p-5">
            <div className="eyebrow">{label}</div>
            <div className="mt-3 text-[28px] leading-none font-semibold tracking-[-0.03em] text-fg">{value}</div>
            {children && <div className="mt-auto pt-4">{children}</div>}
        </Card>
    );
}

export function StatGrid({ children }: { children: ReactNode }) {
    return <div className="mb-6 grid gap-3 sm:grid-cols-3">{children}</div>;
}
