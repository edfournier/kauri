import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { Card } from "./Card";

type EmptyStateProps = {
    icon: LucideIcon;
    title: string;
    children?: ReactNode;
    action?: ReactNode;
};

export function EmptyState({ icon: Icon, title, children, action }: EmptyStateProps) {
    return (
        <Card className="px-6 py-16 text-center">
            <div className="mx-auto grid size-12 place-items-center rounded-2xl border border-line-strong bg-raised text-fg-muted">
                <Icon aria-hidden="true" className="size-5" />
            </div>
            <div className="mt-5 text-[15px] font-medium text-fg">{title}</div>
            {children && <div className="mx-auto mt-2 max-w-md text-sm leading-6 text-fg-muted">{children}</div>}
            {action && <div className="mt-6 flex justify-center">{action}</div>}
        </Card>
    );
}
