import { create } from "zustand";
import type { Notice } from "../domain/notices";

export type ShownNotice = Notice & { id: number };

type NoticeState = {
    notices: ShownNotice[];
    show: (notice: Notice) => void;
    dismiss: (id: number) => void;
};

const maxNotices = 3;

let nextId = 0;

export const useNotices = create<NoticeState>((set) => ({
    notices: [],
    show: (notice) =>
        set((state) => {
            const others = state.notices.filter((shown) => shown.message !== notice.message);
            return { notices: [...others, { ...notice, id: nextId++ }].slice(-maxNotices) };
        }),
    dismiss: (id) => set((state) => ({ notices: state.notices.filter((shown) => shown.id !== id) })),
}));

function errorMessage(error: unknown) {
    const message = error instanceof Error ? error.message : String(error);
    return message.trim() || "Something went wrong.";
}

export const notify = {
    show: (notice: Notice) => useNotices.getState().show(notice),
    success: (message: string) => notify.show({ message, variant: "success" }),
    info: (message: string) => notify.show({ message, variant: "info" }),
    error: (error: unknown, prefix?: string) => {
        const message = errorMessage(error);
        notify.show({ message: prefix ? `${prefix}: ${message}` : message, variant: "error" });
    },
};
