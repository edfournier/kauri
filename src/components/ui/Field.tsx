import type { ReactNode } from "react";

type FieldProps = {
    label: string;
    children: ReactNode;
};

export function Field({ label, children }: FieldProps) {
    return (
        <label className="block text-xs font-medium text-stone-700">
            <span className="mb-2.5 block">{label}</span>
            {children}
        </label>
    );
}
