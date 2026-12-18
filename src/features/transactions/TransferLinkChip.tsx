import { ArrowLeftRight, Link2, X } from "lucide-react";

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
            <button
                type="button"
                disabled={disabled}
                onClick={onLink}
                aria-label={`Link the other side of ${transactionDescription}`}
                className="inline-flex h-6 max-w-full items-center gap-1 rounded-full border border-dashed border-stone-300 px-2 text-[11px] font-medium text-stone-500 transition hover:border-stone-500 hover:text-stone-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-800 disabled:opacity-50"
            >
                <Link2 aria-hidden="true" className="size-3 shrink-0" />
                <span className="truncate">Link</span>
            </button>
        );
    }

    return (
        <span className="inline-flex h-6 max-w-full items-center gap-1 rounded-full bg-stone-100 pr-0.5 pl-2 text-[11px] font-medium text-stone-600">
            <ArrowLeftRight aria-label="Linked to" role="img" className="size-3 shrink-0" />
            <span className="truncate">{linkedAccountName}</span>
            <button
                type="button"
                disabled={disabled}
                onClick={onUnlink}
                aria-label={`Unlink the other side of ${transactionDescription}`}
                className="grid size-5 shrink-0 place-items-center rounded-full text-stone-500 transition hover:bg-stone-200 hover:text-stone-800 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-800 disabled:opacity-50"
            >
                <X aria-hidden="true" className="size-3" />
            </button>
        </span>
    );
}
