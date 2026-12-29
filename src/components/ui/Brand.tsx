import logo from "../../assets/logo.svg";

type BrandProps = {
    compact?: boolean;
};

export function Brand({ compact = false }: BrandProps) {
    return (
        <div className="flex items-center gap-3">
            <img src={logo} alt={compact ? "Kauri" : ""} className="size-10 shrink-0" />
            {!compact && <span className="text-sm font-semibold tracking-[0.18em] text-fg uppercase">Kauri</span>}
        </div>
    );
}
