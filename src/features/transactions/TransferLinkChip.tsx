import { ArrowLeftRight, Link2, X } from "lucide-react";
import { Button } from "../../components/ui/Button";

type TransferLinkChipProps = {
    linkedAccountName?: string;
    transactionDescription: string;
    disabled: boolean;
    onLink: () => void;
    onUnlink: () => void;
};

export function TransferLinkChip({
    linkedAccountName,
    transactionDescription,
    disabled,
    onLink,
    onUnlink,
}: TransferLinkChipProps) {
    if (!linkedAccountName) {
        return (
            <Button
                variant="ghost"
                size="sm"
                icon={Link2}
                disabled={disabled}
                onClick={onLink}
                aria-label={`Link the other side of ${transactionDescription}`}
            >
                Link
            </Button>
        );
    }

    return (
        <span className="inline-flex h-8 max-w-full items-center gap-1.5 rounded-full border border-line-strong bg-surface pr-1 pl-3 text-xs font-medium text-fg">
            <ArrowLeftRight aria-label="Linked to" role="img" className="size-3.5 shrink-0" />
            <span className="truncate">{linkedAccountName}</span>
            <button
                type="button"
                disabled={disabled}
                onClick={onUnlink}
                aria-label={`Unlink the other side of ${transactionDescription}`}
                className="grid size-6 shrink-0 place-items-center rounded-full text-fg-subtle transition hover:bg-tint/[0.08] hover:text-fg disabled:opacity-50"
            >
                <X aria-hidden="true" className="size-3.5" />
            </button>
        </span>
    );
}
