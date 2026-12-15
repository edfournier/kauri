import { useEffect, useRef } from "react";
import type { Notice } from "../../domain/notices";

type ToastProps = Notice & {
    onClose: () => void;
};

const variantStyles = {
    success: "bg-emerald-800",
    error: "bg-rose-950",
};

const durationMs = {
    success: 5000,
    error: 10000,
};

export function Toast({ message, variant = "success", onClose }: ToastProps) {
    const onCloseRef = useRef(onClose);

    useEffect(() => {
        onCloseRef.current = onClose;
    });

    useEffect(() => {
        const timeout = setTimeout(() => onCloseRef.current(), durationMs[variant]);
        return () => clearTimeout(timeout);
    }, [message, variant]);

    return (
        <div
            role={variant === "error" ? "alert" : "status"}
            className={`fixed right-4 bottom-5 z-60 flex max-w-sm items-center gap-4 rounded-xl px-4 py-3 text-sm text-white shadow-xl ${variantStyles[variant]}`}
        >
            <span>{message}</span>
            <button onClick={onClose} aria-label="Dismiss" className="text-white/70 hover:text-white">
                ×
            </button>
        </div>
    );
}
