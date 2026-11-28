export type TransactionKind = "expense" | "income" | "refund";
export type TransactionStatus = "posted" | "pending";
export type TransactionSource = "manual" | "plaid" | "demo";

export type TransactionCategory = {
    id: string;
    name: string;
    color: string;
};

export type FinanceTransaction = {
    id: string;
    date: string;
    description: string;
    merchant?: string;
    amountCents: number;
    kind: TransactionKind;
    status: TransactionStatus;
    categoryId?: string;
    categoryHint?: string;
    accountLabel: string;
    source: TransactionSource;
};

export type TransactionFilters = {
    month: string;
    query: string;
    kind: TransactionKind | "all";
    source: TransactionSource | "all";
    categoryId: string;
};

export type NewTransaction = Omit<FinanceTransaction, "id" | "source">;

export function formatMoney(cents: number): string {
    return new Intl.NumberFormat("en-US", {
        style: "currency",
        currency: "USD",
    }).format(cents / 100);
}

export function currentMonth(): string {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}`;
}

export function monthLabel(month: string): string {
    const [year, monthNumber] = month.split("-").map(Number);
    return new Date(year, monthNumber - 1, 1).toLocaleDateString("en-US", {
        month: "long",
        year: "numeric",
    });
}

export function shiftMonth(month: string, delta: number): string {
    const [year, monthNumber] = month.split("-").map(Number);
    const date = new Date(year, monthNumber - 1 + delta, 1);
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}`;
}
