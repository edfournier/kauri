import type { BudgetCategory, CategoryKind, TransactionDirection, TransactionSource } from "../gen/bindings";

export type TransactionFilters = {
    month: string;
    query: string;
    direction: TransactionDirection | "all";
    source: TransactionSource | "all";
    categoryId: string;
};

export function directionOf(amountCents: number): TransactionDirection {
    return amountCents > 0 ? "in" : "out";
}

export type CategoryGroup = {
    kind: CategoryKind;
    title: string;
    categories: BudgetCategory[];
};

export function categoryGroupsFor(direction: TransactionDirection, categories: BudgetCategory[]): CategoryGroup[] {
    const income = { kind: "income" as const, title: "Income", categories: [] as BudgetCategory[] };
    const expenses = { kind: "expense" as const, title: "Expenses", categories: [] as BudgetCategory[] };
    for (const category of categories) {
        (category.kind === "income" ? income : expenses).categories.push(category);
    }

    const groups = direction === "in" ? [income, expenses] : [expenses, income];
    return groups.filter((group) => group.categories.length > 0);
}

export function formatMoney(cents: number): string {
    return new Intl.NumberFormat("en-US", {
        style: "currency",
        currency: "USD",
    }).format(cents / 100);
}

export function formatSignedMoney(cents: number): string {
    return `${cents > 0 ? "+" : "-"}${formatMoney(Math.abs(cents))}`;
}

export function today(): string {
    const now = new Date();
    return `${currentMonth()}-${String(now.getDate()).padStart(2, "0")}`;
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
