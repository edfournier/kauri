import type { FinanceTransaction } from "./transactions";

export type BudgetCategory = {
    id: string;
    name: string;
};

export type NewBudgetCategory = {
    name: string;
};

export type BudgetCategoryUpdate = {
    name: string;
};

export type MonthlyPlan = {
    month: string;
    incomeCents: number;
    categoryCents: Record<string, number>;
};

export type PlanLine = {
    plannedCents: number;
    actualCents: number;
};

export type CategoryLine = PlanLine & {
    category: BudgetCategory;
};

export type BudgetSummary = {
    income: PlanLine;
    categories: CategoryLine[];
    totals: {
        expenses: PlanLine;
        uncategorizedCents: number;
        excess: PlanLine;
    };
};

export function emptyMonthlyPlan(month: string): MonthlyPlan {
    return { month, incomeCents: 0, categoryCents: {} };
}

export function amountUnderPlan(line: PlanLine) {
    return line.plannedCents - line.actualCents;
}

export function amountOverPlan(line: PlanLine) {
    return line.actualCents - line.plannedCents;
}

export function calculateBudgetSummary(
    categories: BudgetCategory[],
    plan: MonthlyPlan,
    transactions: FinanceTransaction[],
): BudgetSummary {
    const categoryIds = new Set(categories.map((category) => category.id));
    const actualByCategory = new Map<string, number>();
    let actualIncomeCents = 0;
    let uncategorizedCents = 0;

    for (const transaction of transactions) {
        if (transaction.kind === "income") {
            actualIncomeCents += transaction.amountCents;
            continue;
        }

        const amount = transaction.kind === "refund" ? -transaction.amountCents : transaction.amountCents;
        const { categoryId } = transaction;
        if (categoryId && categoryIds.has(categoryId)) {
            actualByCategory.set(categoryId, (actualByCategory.get(categoryId) ?? 0) + amount);
        } else {
            uncategorizedCents += amount;
        }
    }

    const categoryLines = categories.map((category) => ({
        category,
        plannedCents: plan.categoryCents[category.id] ?? 0,
        actualCents: actualByCategory.get(category.id) ?? 0,
    }));

    const expenses = categoryLines.reduce(
        (total, line) => ({
            plannedCents: total.plannedCents + line.plannedCents,
            actualCents: total.actualCents + line.actualCents,
        }),
        { plannedCents: 0, actualCents: uncategorizedCents },
    );

    const income = { plannedCents: plan.incomeCents, actualCents: actualIncomeCents };

    return {
        income,
        categories: categoryLines,
        totals: {
            expenses,
            uncategorizedCents,
            excess: {
                plannedCents: income.plannedCents - expenses.plannedCents,
                actualCents: income.actualCents - expenses.actualCents,
            },
        },
    };
}
