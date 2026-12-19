import type { ReactNode } from "react";
import { Alert } from "./Alert";
import { Button } from "./Button";
import { Modal, ModalFooter } from "./Modal";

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
    return (
        <Modal title={title} onClose={pending ? () => {} : onCancel} width="max-w-md">
            <div className="text-sm leading-6 text-fg-muted">{children}</div>

            {error && <Alert className="mt-4">{error}</Alert>}

            <ModalFooter>
                <Button onClick={onCancel} disabled={pending}>
                    Cancel
                </Button>
                <Button variant={destructive ? "danger" : "primary"} onClick={onConfirm} disabled={pending}>
                    {pending ? (pendingLabel ?? confirmLabel) : confirmLabel}
                </Button>
            </ModalFooter>
        </Modal>
    );
}
