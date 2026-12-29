import { ChevronRight, Landmark, PenLine } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { Modal } from "../../components/ui/Modal";

type AddAccountMethodDialogProps = {
    onManual: () => void;
    onPlaid: () => void;
    onClose: () => void;
};

export function AddAccountMethodDialog({ onManual, onPlaid, onClose }: AddAccountMethodDialogProps) {
    return (
        <Modal title="Add account" description="Choose how this account gets its transactions." onClose={onClose}>
            <div className="space-y-2.5">
                <MethodButton
                    icon={Landmark}
                    title="Connect a bank"
                    description="Sign in through Plaid in your browser, then choose which accounts to add."
                    featured
                    onClick={onPlaid}
                />
                <MethodButton
                    icon={PenLine}
                    title="Add it yourself"
                    description="For cash or any account you track by hand."
                    onClick={onManual}
                />
            </div>
        </Modal>
    );
}

type MethodButtonProps = {
    icon: LucideIcon;
    title: string;
    description: string;
    featured?: boolean;
    onClick: () => void;
};

function MethodButton({ icon: Icon, title, description, featured = false, onClick }: MethodButtonProps) {
    return (
        <button
            type="button"
            onClick={onClick}
            className="group flex w-full items-center gap-4 rounded-xl border border-line bg-surface p-4 text-left transition hover:border-positive/50 hover:bg-accent-soft/40"
        >
            <span
                className={`grid size-11 shrink-0 place-items-center rounded-xl border ${featured ? "border-positive/15 bg-accent-soft text-positive" : "border-line-strong bg-raised text-fg-muted"}`}
            >
                <Icon aria-hidden="true" className="size-5" />
            </span>
            <span className="min-w-0 flex-1">
                <span className="block text-sm font-medium text-fg">{title}</span>
                <span className="mt-1 block text-[13px] text-fg-muted">{description}</span>
            </span>
            <ChevronRight
                aria-hidden="true"
                className="size-4 shrink-0 text-fg-subtle transition group-hover:translate-x-0.5 group-hover:text-positive"
            />
        </button>
    );
}
