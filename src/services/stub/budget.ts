import type { BudgetService } from "../../contexts/ServiceContext";
import { hasPlannedAmounts } from "../../domain/budget";
import type { BudgetCategory, BudgetCategoryUpdate, MonthlyPlan, NewBudgetCategory } from "../../gen/bindings";

export const categories: BudgetCategory[] = [
    { id: "salary", name: "Salary", kind: "income" },
    { id: "side-work", name: "Side work", kind: "income" },
    { id: "rent", name: "Rent", kind: "expense" },
    { id: "utilities", name: "Utilities", kind: "expense" },
    { id: "internet", name: "Internet", kind: "expense" },
    { id: "insurance", name: "Insurance", kind: "expense" },
    { id: "gas", name: "Gas", kind: "expense" },
    { id: "car-maintenance", name: "Car Maintenance", kind: "expense" },
    { id: "groceries", name: "Groceries", kind: "expense" },
    { id: "discretionary", name: "Discretionary", kind: "expense" },
];

const categoryPlansByMonth = new Map<string, Record<string, number>>();
const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

function assertValidPlanAmount(amountCents: number) {
    if (!Number.isSafeInteger(amountCents) || amountCents < 0) {
        throw new Error("Planned amounts must be zero or greater.");
    }
}

export class StubBudgetService implements BudgetService {
    async listCategories() {
        await pause();
        return categories.map((category) => ({ ...category }));
    }

    async createCategory(input: NewBudgetCategory): Promise<BudgetCategory> {
        await pause();
        const name = input.name.trim();
        if (!name) {
            throw new Error("Enter a category name.");
        }
        if (
            categories.some(
                (category) => category.kind === input.kind && category.name.toLowerCase() === name.toLowerCase(),
            )
        ) {
            throw new Error("That category already exists.");
        }

        const baseId =
            name
                .toLowerCase()
                .replace(/[^a-z0-9]+/g, "-")
                .replace(/^-|-$/g, "") || "category";
        let id = baseId;
        let suffix = 2;
        while (categories.some((category) => category.id === id)) {
            id = `${baseId}-${suffix}`;
            suffix += 1;
        }

        const category: BudgetCategory = { id, name, kind: input.kind };
        categories.push(category);
        return { ...category };
    }

    async updateCategory(categoryId: string, changes: BudgetCategoryUpdate): Promise<BudgetCategory> {
        await pause();
        const category = categories.find((item) => item.id === categoryId);
        if (!category) {
            throw new Error("Category not found.");
        }

        const name = changes.name.trim();
        if (!name) {
            throw new Error("Enter a category name.");
        }
        if (
            categories.some(
                (item) =>
                    item.id !== categoryId &&
                    item.kind === category.kind &&
                    item.name.toLowerCase() === name.toLowerCase(),
            )
        ) {
            throw new Error("That category name is already in use.");
        }
        category.name = name;
        return { ...category };
    }

    async deleteCategory(categoryId: string): Promise<void> {
        await pause();
        const categoryIndex = categories.findIndex((category) => category.id === categoryId);
        if (categoryIndex < 0) {
            throw new Error("Category not found.");
        }

        categories.splice(categoryIndex, 1);
        for (const categoryPlans of categoryPlansByMonth.values()) {
            delete categoryPlans[categoryId];
        }
    }

    async getMonthlyPlan(month: string): Promise<MonthlyPlan> {
        await pause();
        return {
            month,
            categoryCents: { ...categoryPlansByMonth.get(month) },
        };
    }

    async setCategoryPlan(month: string, categoryId: string, amountCents: number): Promise<void> {
        await pause();
        if (!categories.some((category) => category.id === categoryId)) {
            throw new Error("Category not found.");
        }
        assertValidPlanAmount(amountCents);

        const categoryPlans = categoryPlansByMonth.get(month) ?? {};
        categoryPlans[categoryId] = amountCents;
        categoryPlansByMonth.set(month, categoryPlans);
    }

    async getLatestPlannedMonth(before: string): Promise<string | null> {
        await pause();
        const months = [...categoryPlansByMonth.entries()]
            .filter(([month, categoryCents]) => month < before && hasPlannedAmounts({ month, categoryCents }))
            .map(([month]) => month)
            .sort();
        return months.at(-1) ?? null;
    }

    async copyMonthlyPlan(fromMonth: string, toMonth: string): Promise<MonthlyPlan> {
        await pause();
        if (fromMonth === toMonth) {
            throw new Error("Choose another month to copy from.");
        }

        const current = { month: toMonth, categoryCents: { ...categoryPlansByMonth.get(toMonth) } };
        if (hasPlannedAmounts(current)) {
            throw new Error("This month already has a plan.");
        }

        const source = { month: fromMonth, categoryCents: { ...categoryPlansByMonth.get(fromMonth) } };
        if (!hasPlannedAmounts(source)) {
            throw new Error("That month has no plan to copy.");
        }

        const copied = Object.fromEntries(
            Object.entries(source.categoryCents).filter(([, amountCents]) => (amountCents ?? 0) > 0),
        );
        categoryPlansByMonth.set(toMonth, { ...current.categoryCents, ...copied });
        return { month: toMonth, categoryCents: copied };
    }
}
