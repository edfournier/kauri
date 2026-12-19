import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { CircleAlert, CircleCheck, X } from "lucide-react";
import type { Notice } from "../../domain/notices";

type ToastProps = Notice & {
    onClose: () => void;
};

const variants = {
    success: { Icon: CircleCheck, icon: "text-positive" },
    error: { Icon: CircleAlert, icon: "text-negative" },
};

const durationMs = {
    success: 5000,
    error: 10000,
};

export function Toast({ message, variant = "success", onClose }: ToastProps) {
    const onCloseRef = useRef(onClose);
    const { Icon, icon } = variants[variant];

    useEffect(() => {
        onCloseRef.current = onClose;
    });

    useEffect(() => {
        const timeout = setTimeout(() => onCloseRef.current(), durationMs[variant]);
        return () => clearTimeout(timeout);
    }, [message, variant]);

    return createPortal(
        <div
            role={variant === "error" ? "alert" : "status"}
            className="fixed right-5 bottom-5 z-60 flex animate-toast-in max-w-sm items-start gap-3 rounded-xl border border-line-strong bg-overlay py-3 pr-3 pl-4 text-sm text-fg shadow-xl"
        >
            <Icon aria-hidden="true" className={`mt-0.5 size-4 shrink-0 ${icon}`} />
            <span className="leading-5">{message}</span>
            <button
                type="button"
                onClick={onClose}
                aria-label="Dismiss"
                className="grid size-5 shrink-0 place-items-center rounded-full text-fg-subtle transition hover:text-fg"
            >
                <X aria-hidden="true" className="size-3.5" />
            </button>
        </div>,
        document.body,
    );
}
