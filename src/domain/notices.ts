export type NoticeVariant = "success" | "info" | "error";

export type Notice = {
    message: string;
    variant?: NoticeVariant;
};
