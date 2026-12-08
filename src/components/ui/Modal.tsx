import { useEffect, useId } from "react";
import type { ReactNode } from "react";

type ModalProps = {
    title: string;
    children: ReactNode;
    onClose: () => void;
    width?: string;
};

export function Modal({ title, children, onClose, width = "max-w-lg" }: ModalProps) {
    const titleId = useId();

    useEffect(() => {
        function handleEscape(event: KeyboardEvent) {
            if (event.key === "Escape") {
                onClose();
            }
        }

        document.addEventListener("keydown", handleEscape);
        return () => document.removeEventListener("keydown", handleEscape);
    }, [onClose]);

    return (
        <div
            className="fixed inset-0 z-50 flex items-center justify-center bg-stone-950/35 p-4 backdrop-blur-[2px]"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) {
                    onClose();
                }
            }}
        >
            <section
                role="dialog"
                aria-modal="true"
                aria-labelledby={titleId}
                className={`max-h-[90vh] w-full ${width} overflow-y-auto rounded-3xl bg-[#fffefa] p-6 shadow-2xl sm:p-8`}
            >
                <div className="mb-6 flex items-center justify-between gap-4">
                    <h2 id={titleId} className="text-xl font-semibold text-stone-900">
                        {title}
                    </h2>
                    <button
                        onClick={onClose}
                        aria-label="Close dialog"
                        className="rounded-full p-2 text-stone-500 hover:bg-stone-100"
                    >
                        ×
                    </button>
                </div>
                {children}
            </section>
        </div>
    );
}
