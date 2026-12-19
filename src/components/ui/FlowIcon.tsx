import { ArrowLeftRight, CreditCard, DollarSign } from "lucide-react";

export type Flow = "in" | "out" | "transfer";

const flows = {
    in: { Icon: DollarSign, label: "Money in", tone: "border-positive/15 bg-accent-soft text-positive" },
    out: { Icon: CreditCard, label: "Money out", tone: "border-negative/15 bg-negative-soft text-negative" },
    transfer: { Icon: ArrowLeftRight, label: "Transfer", tone: "border-line bg-raised text-fg-muted" },
};

type FlowIconProps = {
    flow: Flow;
};

export function FlowIcon({ flow }: FlowIconProps) {
    const { Icon, label, tone } = flows[flow];

    return (
        <span
            role="img"
            aria-label={label}
            className={`grid shrink-0 place-items-center rounded-full border size-9 ${tone}`}
        >
            <Icon aria-hidden="true" className="size-4" />
        </span>
    );
}
