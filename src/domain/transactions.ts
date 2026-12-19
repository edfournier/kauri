import type {
    BudgetCategory,
    CategoryKind,
    FinanceTransaction,
    TransactionClassification,
    TransactionDirection,
    TransactionSource,
} from "../gen/bindings";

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

export function classificationOf(transaction: FinanceTransaction): TransactionClassification {
    if (transaction.transfer) {
        return { kind: "transfer" };
    }
    return transaction.categoryId
        ? { kind: "category", categoryId: transaction.categoryId }
        : { kind: "uncategorized" };
}

export function withClassification(
    transaction: FinanceTransaction,
    classification: TransactionClassification,
): FinanceTransaction {
    const transfer = classification.kind === "transfer";
    return {
        ...transaction,
        categoryId: classification.kind === "category" ? classification.categoryId : undefined,
        transfer,
        transferCounterpart: transfer ? transaction.transferCounterpart : undefined,
    };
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

export function displayDate(value: string): string {
    return new Date(`${value}T12:00:00`).toLocaleDateString("en-US", {
        month: "short",
        day: "numeric",
        year: "numeric",
    });
}

export function today(): string {
    const now = new Date();
    return `${currentMonth()}-${String(now.getDate()).padStart(2, "0")}`;
}

export function currentMonth(): string {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}`;
}

export function shiftMonth(month: string, delta: number): string {
    const [year, monthNumber] = month.split("-").map(Number);
    const date = new Date(year, monthNumber - 1 + delta, 1);
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}`;
}

export function monthLabel(month: string): string {
    const [year, monthNumber] = month.split("-").map(Number);
    return new Date(year, monthNumber - 1, 1).toLocaleDateString("en-US", { month: "long", year: "numeric" });
}

export type DateGroup = {
    date: string;
    transactions: FinanceTransaction[];
};

export function groupByDate(transactions: FinanceTransaction[]): DateGroup[] {
    const groups: DateGroup[] = [];

    for (const transaction of transactions) {
        const last = groups.at(-1);
        if (last?.date === transaction.date) {
            last.transactions.push(transaction);
        } else {
            groups.push({ date: transaction.date, transactions: [transaction] });
        }
    }

    return groups;
}

function dateOffset(value: string, days: number): string {
    const date = new Date(`${value}T12:00:00`);
    date.setDate(date.getDate() + days);
    return [date.getFullYear(), date.getMonth() + 1, date.getDate()]
        .map((part, index) => String(part).padStart(index === 0 ? 4 : 2, "0"))
        .join("-");
}

export function dayLabel(value: string, todayValue = today()): string {
    if (value === todayValue) {
        return "Today";
    }
    if (value === dateOffset(todayValue, -1)) {
        return "Yesterday";
    }

    const sameYear = value.slice(0, 4) === todayValue.slice(0, 4);
    return new Date(`${value}T12:00:00`).toLocaleDateString("en-US", {
        weekday: "long",
        month: "short",
        day: "numeric",
        ...(sameYear ? {} : { year: "numeric" }),
    });
}
