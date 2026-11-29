import type { FinanceTransaction } from "./transactions";

export type BudgetCategoryType = "expense" | "income" | "excess";

export type BudgetCategory = {
    id: string;
    name: string;
    type: BudgetCategoryType;
};

export type NewBudgetCategory = {
    name: string;
};

export type BudgetCategoryUpdate = {
    name: string;
};

export type MonthlyBudget = {
    month: string;
    categoryId: string;
    amountCents: number;
};

export type BudgetLine = {
    id: string;
    name: string;
    type: BudgetCategoryType | "uncategorized";
    plannedCents: number;
    actualCents: number;
    editable: boolean;
};

export type BudgetTotals = {
    plannedSpendingCents: number;
    actualSpendingCents: number;
    plannedIncomeCents: number;
    actualIncomeCents: number;
    plannedExcessCents: number;
    actualExcessCents: number;
};

export type BudgetSummary = BudgetTotals & {
    lines: BudgetLine[];
};

export type MonthlyBudgetSummary = {
    month: string;
    summary: BudgetSummary;
};

export type YearlyBudgetSummary = {
    months: MonthlyBudgetSummary[];
    totals: BudgetTotals;
    lines: BudgetLine[];
};

export function calculateBudgetSummary(
    categories: BudgetCategory[],
    budgets: MonthlyBudget[],
    transactions: FinanceTransaction[],
): BudgetSummary {
    const plannedByCategory = new Map(budgets.map((budget) => [budget.categoryId, budget.amountCents]));
    const categoryById = new Map(categories.map((category) => [category.id, category]));

    const actualByCategory = new Map<string, number>();
    let plannedSpendingCents = 0;
    let actualSpendingCents = 0;
    let actualIncomeCents = 0;

    for (const category of categories) {
        if (category.type === "expense" && category.id !== "expenses") {
            plannedSpendingCents += plannedByCategory.get(category.id) ?? 0;
        }
    }

    for (const transaction of transactions) {
        if (transaction.kind === "income") {
            actualIncomeCents += transaction.amountCents;
            continue;
        }

        const amount = transaction.kind === "refund" ? -transaction.amountCents : transaction.amountCents;
        const category = transaction.categoryId ? categoryById.get(transaction.categoryId) : undefined;
        if (category?.type === "income") {
            continue;
        }

        actualSpendingCents += amount;
        if (category?.type === "expense") {
            actualByCategory.set(category.id, (actualByCategory.get(category.id) ?? 0) + amount);
        } else {
            actualByCategory.set("uncategorized", (actualByCategory.get("uncategorized") ?? 0) + amount);
        }
    }

    const incomeCategory = categories.find((category) => category.type === "income");
    const excessCategory = categories.find((category) => category.type === "excess");
    const expensesCategory = categories.find((category) => category.id === "expenses");
    const plannedIncomeCents = incomeCategory ? (plannedByCategory.get(incomeCategory.id) ?? 0) : 0;
    const plannedExcessCents = plannedIncomeCents - plannedSpendingCents;

    const lines: BudgetLine[] = [];

    if (incomeCategory) {
        lines.push({
            ...incomeCategory,
            plannedCents: plannedIncomeCents,
            actualCents: actualIncomeCents,
            editable: true,
        });
    }

    lines.push(
        ...categories
            .filter((category) => category.type === "expense" && category.id !== "expenses")
            .map((category) => ({
                ...category,
                plannedCents: plannedByCategory.get(category.id) ?? 0,
                actualCents: actualByCategory.get(category.id) ?? 0,
                editable: true,
            })),
    );

    lines.push({
        ...(expensesCategory ?? {
            id: "expenses",
            name: "Expenses",
            type: "expense" as const,
        }),
        plannedCents: plannedSpendingCents,
        actualCents: actualSpendingCents,
        editable: false,
    });

    const uncategorizedActualCents = actualByCategory.get("uncategorized") ?? 0;
    lines.push({
        id: "uncategorized",
        name: "Uncategorized expenses",
        type: "uncategorized",
        plannedCents: 0,
        actualCents: uncategorizedActualCents,
        editable: false,
    });

    lines.push({
        id: excessCategory?.id ?? "excess",
        name: excessCategory?.name ?? "Excess",
        type: "excess",
        plannedCents: plannedExcessCents,
        actualCents: actualIncomeCents - actualSpendingCents,
        editable: false,
    });

    return {
        lines,
        plannedSpendingCents,
        actualSpendingCents,
        plannedIncomeCents,
        actualIncomeCents,
        plannedExcessCents,
        actualExcessCents: actualIncomeCents - actualSpendingCents,
    };
}

export function calculateYearlyBudgetSummary(
    year: number,
    categories: BudgetCategory[],
    budgets: MonthlyBudget[],
    transactions: FinanceTransaction[],
): YearlyBudgetSummary {
    const budgetsByMonth = new Map<string, MonthlyBudget[]>();

    for (const budget of budgets) {
        const monthBudgets = budgetsByMonth.get(budget.month) ?? [];
        monthBudgets.push(budget);
        budgetsByMonth.set(budget.month, monthBudgets);
    }

    const transactionsByMonth = new Map<string, FinanceTransaction[]>();

    for (const transaction of transactions) {
        const month = transaction.date.slice(0, 7);
        const monthTransactions = transactionsByMonth.get(month) ?? [];
        monthTransactions.push(transaction);
        transactionsByMonth.set(month, monthTransactions);
    }

    const months = Array.from({ length: 12 }, (_, index) => {
        const month = `${year}-${String(index + 1).padStart(2, "0")}`;
        return {
            month,
            summary: calculateBudgetSummary(
                categories,
                budgetsByMonth.get(month) ?? [],
                transactionsByMonth.get(month) ?? [],
            ),
        };
    });

    const totals = months.reduce<BudgetTotals>(
        (yearTotals, { summary }) => ({
            plannedSpendingCents: yearTotals.plannedSpendingCents + summary.plannedSpendingCents,
            actualSpendingCents: yearTotals.actualSpendingCents + summary.actualSpendingCents,
            plannedIncomeCents: yearTotals.plannedIncomeCents + summary.plannedIncomeCents,
            actualIncomeCents: yearTotals.actualIncomeCents + summary.actualIncomeCents,
            plannedExcessCents: yearTotals.plannedExcessCents + summary.plannedExcessCents,
            actualExcessCents: yearTotals.actualExcessCents + summary.actualExcessCents,
        }),
        {
            plannedSpendingCents: 0,
            actualSpendingCents: 0,
            plannedIncomeCents: 0,
            actualIncomeCents: 0,
            plannedExcessCents: 0,
            actualExcessCents: 0,
        },
    );

    const annualLines = new Map<string, BudgetLine>();
    for (const { summary } of months) {
        for (const line of summary.lines) {
            const existing = annualLines.get(line.id);
            if (existing) {
                existing.plannedCents += line.plannedCents;
                existing.actualCents += line.actualCents;
            } else {
                annualLines.set(line.id, { ...line });
            }
        }
    }

    return { months, totals, lines: [...annualLines.values()] };
}
