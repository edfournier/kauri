import type { BudgetCategory, CategoryKind, FinanceTransaction, MonthlyPlan } from "../gen/bindings";

export type PlanLine = {
    plannedCents: number;
    actualCents: number;
};

export type CategoryLine = PlanLine & {
    category: BudgetCategory;
};

export type BudgetSection = {
    lines: CategoryLine[];
    uncategorizedCents: number;
    total: PlanLine;
};

export type BudgetSummary = {
    income: BudgetSection;
    expenses: BudgetSection;
    excess: PlanLine;
};

export function emptyMonthlyPlan(month: string): MonthlyPlan {
    return { month, categoryCents: {} };
}

export function hasPlannedAmounts(plan: MonthlyPlan): boolean {
    return Object.values(plan.categoryCents).some((amountCents) => (amountCents ?? 0) > 0);
}

export function amountUnderPlan(line: PlanLine) {
    return line.plannedCents - line.actualCents;
}

export function amountOverPlan(line: PlanLine) {
    return line.actualCents - line.plannedCents;
}

function budgetEffect(
    transaction: FinanceTransaction,
    categoryKinds: Map<string, CategoryKind>,
): { section: CategoryKind; cents: number } {
    const categoryKind = transaction.categoryId ? categoryKinds.get(transaction.categoryId) : undefined;
    const section = categoryKind ?? (transaction.amountCents > 0 ? "income" : "expense");

    return {
        section,
        cents: section === "income" ? transaction.amountCents : -transaction.amountCents,
    };
}

function section(
    kind: CategoryKind,
    categories: BudgetCategory[],
    plan: MonthlyPlan,
    transactions: FinanceTransaction[],
): BudgetSection {
    const categoryKinds = new Map(categories.map((category) => [category.id, category.kind]));
    const sectionCategories = categories.filter((category) => category.kind === kind);
    const categoryIds = new Set(sectionCategories.map((category) => category.id));
    const actualByCategory = new Map<string, number>();
    let uncategorizedCents = 0;

    for (const transaction of transactions) {
        if (transaction.transfer) {
            continue;
        }

        const effect = budgetEffect(transaction, categoryKinds);
        if (effect.section !== kind) {
            continue;
        }

        const { categoryId } = transaction;
        if (categoryId && categoryIds.has(categoryId)) {
            actualByCategory.set(categoryId, (actualByCategory.get(categoryId) ?? 0) + effect.cents);
        } else {
            uncategorizedCents += effect.cents;
        }
    }

    const lines = sectionCategories.map((category) => ({
        category,
        plannedCents: plan.categoryCents[category.id] ?? 0,
        actualCents: actualByCategory.get(category.id) ?? 0,
    }));

    const total = lines.reduce(
        (sum, line) => ({
            plannedCents: sum.plannedCents + line.plannedCents,
            actualCents: sum.actualCents + line.actualCents,
        }),
        { plannedCents: 0, actualCents: uncategorizedCents },
    );

    return { lines, uncategorizedCents, total };
}

export function calculateBudgetSummary(
    categories: BudgetCategory[],
    plan: MonthlyPlan,
    transactions: FinanceTransaction[],
): BudgetSummary {
    const income = section("income", categories, plan, transactions);
    const expenses = section("expense", categories, plan, transactions);

    return {
        income,
        expenses,
        excess: {
            plannedCents: income.total.plannedCents - expenses.total.plannedCents,
            actualCents: income.total.actualCents - expenses.total.actualCents,
        },
    };
}
