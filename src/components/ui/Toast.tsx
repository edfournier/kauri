type ToastProps = {
    message: string;
    onClose: () => void;
};

export function Toast({ message, onClose }: ToastProps) {
    return (
        <div
            role="alert"
            className="fixed right-4 bottom-5 z-60 flex max-w-sm items-center gap-4 rounded-xl bg-rose-950 px-4 py-3 text-sm text-white shadow-xl"
        >
            <span>{message}</span>
            <button onClick={onClose} aria-label="Dismiss" className="text-white/70 hover:text-white">
                ×
            </button>
        </div>
    );
}
