import type { ReactNode } from "react";
import { Landmark, PenLine } from "lucide-react";
import { Modal } from "../../components/ui/Modal";

type AddAccountMethodDialogProps = {
    onManual: () => void;
    onPlaid: () => void;
    onClose: () => void;
};

export function AddAccountMethodDialog({ onManual, onPlaid, onClose }: AddAccountMethodDialogProps) {
    return (
        <Modal title="Add account" onClose={onClose}>
            <div className="space-y-3">
                <MethodButton
                    icon={<Landmark aria-hidden="true" className="size-5" />}
                    title="Connect a bank"
                    description="Sign in through Plaid, then choose which of its accounts to add."
                    onClick={onPlaid}
                />
                <MethodButton
                    icon={<PenLine aria-hidden="true" className="size-5" />}
                    title="Add it yourself"
                    description="For cash or any account you track by hand."
                    onClick={onManual}
                />
            </div>
        </Modal>
    );
}

type MethodButtonProps = {
    icon: ReactNode;
    title: string;
    description: string;
    onClick: () => void;
};

function MethodButton({ icon, title, description, onClick }: MethodButtonProps) {
    return (
        <button
            type="button"
            onClick={onClick}
            className="flex w-full items-start gap-3 rounded-2xl border border-stone-200 bg-white px-4 py-4 text-left transition hover:border-emerald-700 hover:bg-emerald-50/40"
        >
            <span className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-emerald-50 text-emerald-900">
                {icon}
            </span>
            <span>
                <span className="block text-sm font-semibold text-stone-900">{title}</span>
                <span className="mt-1 block text-sm text-stone-500">{description}</span>
            </span>
        </button>
    );
}
