import type { ReactNode } from "react";
import { CircleAlert, Info } from "lucide-react";

type AlertTone = "error" | "info";

type AlertProps = {
    tone?: AlertTone;
    className?: string;
    children: ReactNode;
};

const tones = {
    error: { Icon: CircleAlert, box: "border-negative/20 bg-negative-soft", icon: "text-negative" },
    info: { Icon: Info, box: "border-line bg-surface", icon: "text-fg-muted" },
};

export function Alert({ tone = "error", className = "", children }: AlertProps) {
    const { Icon, box, icon } = tones[tone];

    return (
        <div
            role={tone === "error" ? "alert" : "status"}
            className={`flex items-start gap-3 rounded-xl border px-4 py-3 text-sm leading-6 text-fg ${box} ${className}`}
        >
            <Icon aria-hidden="true" className={`mt-1 size-4 shrink-0 ${icon}`} />
            <div className="min-w-0">{children}</div>
        </div>
    );
}
