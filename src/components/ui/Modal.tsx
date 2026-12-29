import { useEffect, useId, useRef } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";

type ModalProps = {
    title: string;
    description?: ReactNode;
    children: ReactNode;
    onClose: () => void;
    width?: string;
    closeOnOutsideClick?: boolean;
};

export function Modal({
    title,
    description,
    children,
    onClose,
    width = "max-w-lg",
    closeOnOutsideClick = true,
}: ModalProps) {
    const titleId = useId();
    const panelRef = useRef<HTMLElement>(null);

    useEffect(() => {
        const panel = panelRef.current;
        if (panel && !panel.contains(document.activeElement)) {
            panel.focus({ preventScroll: true });
        }
    }, []);

    useEffect(() => {
        function handleEscape(event: KeyboardEvent) {
            if (event.key === "Escape") {
                onClose();
            }
        }

        document.addEventListener("keydown", handleEscape);
        return () => document.removeEventListener("keydown", handleEscape);
    }, [onClose]);

    return createPortal(
        <div
            className="fixed inset-0 z-50 flex animate-fade-in items-center justify-center bg-tint/35 p-4 backdrop-blur-[2px]"
            onMouseDown={(event) => {
                if (closeOnOutsideClick && event.target === event.currentTarget) {
                    onClose();
                }
            }}
        >
            <section
                ref={panelRef}
                role="dialog"
                aria-modal="true"
                aria-labelledby={titleId}
                tabIndex={-1}
                className={`relative max-h-[90vh] w-full ${width} animate-pop-in overflow-y-auto outline-none rounded-2xl border border-line bg-surface p-6 shadow-2xl`}
            >
                <header className="mb-6">
                    <div className="flex items-start justify-between gap-4">
                        <h2 id={titleId} className="min-w-0 text-[17px] font-semibold tracking-[-0.015em] text-fg">
                            {title}
                        </h2>
                        <button
                            type="button"
                            onClick={onClose}
                            aria-label="Close dialog"
                            className="-mt-1 -mr-2 grid size-8 shrink-0 place-items-center rounded-lg text-fg-subtle transition hover:bg-tint/6 hover:text-fg"
                        >
                            <X aria-hidden="true" className="size-4" />
                        </button>
                    </div>
                    {description && <div className="mt-1.5 text-sm leading-6 text-fg-muted">{description}</div>}
                </header>
                {children}
            </section>
        </div>,
        document.body,
    );
}

export function ModalFooter({ children }: { children: ReactNode }) {
    return (
        <div className="sticky -bottom-6 -mx-6 -mb-6 mt-6 flex flex-wrap items-center justify-end gap-2 rounded-b-2xl border-t border-line bg-raised px-6 py-4">
            {children}
        </div>
    );
}
