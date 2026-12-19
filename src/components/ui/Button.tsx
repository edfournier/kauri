import type { ButtonHTMLAttributes } from "react";
import type { LucideIcon } from "lucide-react";

type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";
type ButtonSize = "sm" | "md";

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
    variant?: ButtonVariant;
    size?: ButtonSize;
    icon?: LucideIcon;
    iconClassName?: string;
};

const variantStyles: Record<ButtonVariant, string> = {
    primary: "bg-accent text-on-accent shadow-sm hover:bg-accent-hover",
    secondary: "border border-line-strong bg-surface text-fg hover:bg-raised",
    ghost: "text-fg hover:bg-tint/[0.06]",
    danger: "bg-negative text-on-accent shadow-sm hover:bg-negative/90",
};

const sizeStyles: Record<ButtonSize, string> = {
    sm: "h-8 gap-1.5 px-3 text-[13px]",
    md: "h-10 gap-2 px-4.5 text-sm",
};

export function Button({
    variant = "secondary",
    size = "md",
    icon: Icon,
    iconClassName = "",
    type = "button",
    className = "",
    children,
    ...props
}: ButtonProps) {
    return (
        <button
            type={type}
            className={`inline-flex shrink-0 items-center justify-center rounded-full font-medium whitespace-nowrap transition select-none active:scale-[0.98] disabled:pointer-events-none disabled:opacity-40 ${variantStyles[variant]} ${sizeStyles[size]} ${className}`}
            {...props}
        >
            {Icon && (
                <Icon aria-hidden="true" className={`${size === "sm" ? "size-3.5" : "size-4"} ${iconClassName}`} />
            )}
            {children}
        </button>
    );
}
