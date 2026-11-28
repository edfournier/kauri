type BrandProps = {
    compact?: boolean;
};

export function Brand({ compact = false }: BrandProps) {
    return (
        <div className="flex items-center gap-3">
            <div className="flex size-10 items-center justify-center rounded-xl bg-emerald-950 font-serif text-xl text-emerald-50">
                k
            </div>
            {!compact ? (
                <div>
                    <div className="text-sm font-semibold tracking-[0.18em] text-stone-800 uppercase">Kauri</div>
                    <div className="mt-0.5 text-[10px] tracking-wide text-stone-400">MONEY, ROOTED</div>
                </div>
            ) : (
                <span className="text-sm font-semibold tracking-[0.18em] text-stone-800 uppercase">Kauri</span>
            )}
        </div>
    );
}
