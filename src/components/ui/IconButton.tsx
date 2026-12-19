import type { ButtonHTMLAttributes } from "react";
import type { LucideIcon } from "lucide-react";

type IconButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> & {
    icon: LucideIcon;
    label: string;
    variant?: "ghost" | "outline";
    tone?: "default" | "danger";
};

const variantStyles = {
    ghost: "size-8 rounded-lg",
    outline: "size-10 rounded-xl border border-line bg-surface hover:border-line-strong",
};

const toneStyles = {
    default: "text-fg-subtle hover:bg-tint/[0.06] hover:text-fg",
    danger: "text-fg-subtle hover:bg-negative-soft hover:text-negative",
};

export function IconButton({
    icon: Icon,
    label,
    variant = "ghost",
    tone = "default",
    type = "button",
    className = "",
    ...props
}: IconButtonProps) {
    return (
        <button
            type={type}
            aria-label={label}
            title={label}
            className={`grid shrink-0 place-items-center transition disabled:pointer-events-none disabled:opacity-40 ${variantStyles[variant]} ${toneStyles[tone]} ${className}`}
            {...props}
        >
            <Icon aria-hidden="true" className="size-4" />
        </button>
    );
}
