type SegmentedOption<T extends string> = {
    value: T;
    label: string;
};

type SegmentedControlProps<T extends string> = {
    value: T;
    options: SegmentedOption<T>[];
    ariaLabel: string;
    onChange: (value: T) => void;
};

export function SegmentedControl<T extends string>({ value, options, ariaLabel, onChange }: SegmentedControlProps<T>) {
    return (
        <div
            role="group"
            aria-label={ariaLabel}
            className="grid auto-cols-fr grid-flow-col gap-1 rounded-xl border border-line bg-canvas p-1"
        >
            {options.map((option) => {
                const active = option.value === value;
                return (
                    <button
                        type="button"
                        key={option.value}
                        aria-pressed={active}
                        onClick={() => onChange(option.value)}
                        className={`h-8 rounded-lg text-[13px] font-medium transition ${active ? "bg-overlay text-accent shadow-sm" : "text-fg-muted hover:text-fg"}`}
                    >
                        {option.label}
                    </button>
                );
            })}
        </div>
    );
}
