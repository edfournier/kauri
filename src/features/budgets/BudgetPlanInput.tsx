type BudgetPlanInputProps = {
    categoryId: string;
    categoryName: string;
    amountCents: number;
    disabled: boolean;
    onSave: (categoryId: string, amountCents: number) => void;
};

export function BudgetPlanInput({ categoryId, categoryName, amountCents, disabled, onSave }: BudgetPlanInputProps) {
    const defaultValue = amountCents > 0 ? (amountCents / 100).toFixed(2) : "";

    return (
        <div className="relative ml-auto w-full max-w-36">
            <span
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-sm text-stone-400"
            >
                $
            </span>
            <input
                key={`${categoryId}-${amountCents}`}
                aria-label={`Planned amount for ${categoryName}`}
                className="form-input w-full pl-7 text-right tabular-nums"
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
                        onSave(categoryId, nextAmountCents);
                    }
                }}
            />
        </div>
    );
}
