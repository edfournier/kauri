import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { CircleAlert, CircleCheck, Info, X } from "lucide-react";
import type { Notice } from "../../domain/notices";
import { useNotices } from "../../hooks/use-notices";

type ToastProps = Notice & {
    onClose: () => void;
};

const variants = {
    success: { Icon: CircleCheck, icon: "text-positive" },
    info: { Icon: Info, icon: "text-fg-muted" },
    error: { Icon: CircleAlert, icon: "text-negative" },
};

const durationMs = {
    success: 5000,
    info: 5000,
    error: 10000,
};

export function Toaster() {
    const notices = useNotices((state) => state.notices);
    const dismiss = useNotices((state) => state.dismiss);

    if (!notices.length) {
        return null;
    }

    return createPortal(
        <div className="pointer-events-none fixed right-5 bottom-5 z-80 flex w-full max-w-sm flex-col items-end gap-2">
            {notices.map((notice) => (
                <Toast key={notice.id} {...notice} onClose={() => dismiss(notice.id)} />
            ))}
        </div>,
        document.body,
    );
}

function Toast({ message, variant = "success", onClose }: ToastProps) {
    const onCloseRef = useRef(onClose);
    const { Icon, icon } = variants[variant];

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
            className="pointer-events-auto flex animate-toast-in items-start gap-3 rounded-xl border border-line-strong bg-overlay py-3 pr-3 pl-4 text-sm text-fg shadow-xl"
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
        </div>
    );
}
