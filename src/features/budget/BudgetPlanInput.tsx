type BudgetPlanInputProps = {
    label: string;
    amountCents: number;
    disabled: boolean;
    onSave: (amountCents: number) => void;
};

export function BudgetPlanInput({ label, amountCents, disabled, onSave }: BudgetPlanInputProps) {
    const defaultValue = amountCents > 0 ? (amountCents / 100).toFixed(2) : "";

    return (
        <div className="relative ml-auto w-full max-w-28">
            <span
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-sm text-fg"
            >
                $
            </span>
            <input
                key={amountCents}
                aria-label={`Planned amount for ${label}`}
                className="form-input h-9 pl-7 text-right tabular-nums placeholder:text-fg"
                type="number"
                min="0"
                step="0.01"
                placeholder="0.00"
                defaultValue={defaultValue}
                disabled={disabled}
                onBlur={(event) => {
                    const rawValue = event.currentTarget.value.trim();
                    const dollars = rawValue === "" ? 0 : Number(rawValue);
                    if (!Number.isFinite(dollars) || dollars < 0) {
                        event.currentTarget.value = defaultValue;
                        return;
                    }

                    const nextAmountCents = Math.round(dollars * 100);
                    if (nextAmountCents !== amountCents) {
                        onSave(nextAmountCents);
                    }
                }}
            />
        </div>
    );
}
