import type { ReactNode } from "react";

type FieldProps = {
    label: string;
    hint?: ReactNode;
    children: ReactNode;
};

export function Field({ label, hint, children }: FieldProps) {
    return (
        <label className="block text-[13px] font-medium text-fg-muted">
            <span className="mb-2 block">{label}</span>
            {children}
            {hint && <span className="mt-2 block text-xs font-normal text-fg-muted">{hint}</span>}
        </label>
    );
}
