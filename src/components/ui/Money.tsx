import { formatMoney, formatSignedMoney } from "../../domain/transactions";

type MoneyProps = {
    cents: number;
    signed?: boolean;
    className?: string;
};

export function Money({ cents, signed = false, className = "" }: MoneyProps) {
    return (
        <span className={`tabular-nums ${className}`}>{signed ? formatSignedMoney(cents) : formatMoney(cents)}</span>
    );
}
