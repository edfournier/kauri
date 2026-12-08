import type { ReactNode } from "react";
import { Modal } from "./Modal";

type ConfirmDialogProps = {
    title: string;
    children: ReactNode;
    confirmLabel: string;
    pendingLabel?: string;
    pending?: boolean;
    error?: string;
    destructive?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
};

export function ConfirmDialog({
    title,
    children,
    confirmLabel,
    pendingLabel,
    pending = false,
    error,
    destructive = false,
    onConfirm,
    onCancel,
}: ConfirmDialogProps) {
    const confirmClass = destructive
        ? "rounded-full bg-rose-800 px-5 py-2.5 text-sm font-medium text-white transition hover:bg-rose-700"
        : "button-primary";

    return (
        <Modal title={title} onClose={pending ? () => {} : onCancel} width="max-w-md">
            <div className="text-sm text-stone-600">{children}</div>

            {error && (
                <p role="alert" className="mt-4 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-800">
                    {error}
                </p>
            )}

            <div className="mt-6 flex justify-end gap-2">
                <button type="button" onClick={onCancel} disabled={pending} className="button-secondary">
                    Cancel
                </button>
                <button
                    type="button"
                    onClick={onConfirm}
                    disabled={pending}
                    className={`${confirmClass} disabled:opacity-50`}
                >
                    {pending ? (pendingLabel ?? confirmLabel) : confirmLabel}
                </button>
            </div>
        </Modal>
    );
}
