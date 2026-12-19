type BrandProps = {
    compact?: boolean;
};

export function Brand({ compact = false }: BrandProps) {
    return (
        <div className="flex items-center gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-accent font-serif text-xl text-accent-soft">
                k
            </div>
            {!compact && <span className="text-sm font-semibold tracking-[0.18em] text-fg uppercase">Kauri</span>}
        </div>
    );
}
