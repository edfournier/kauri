import type { BudgetService } from "../../contexts/ServiceContext";
import type { BudgetCategory, BudgetCategoryUpdate, MonthlyBudget, NewBudgetCategory } from "../../domain/budgets";

export const categories: BudgetCategory[] = [
    { id: "rent", name: "Rent", type: "expense" },
    { id: "utilities", name: "Utilities", type: "expense" },
    { id: "internet", name: "Internet", type: "expense" },
    { id: "insurance", name: "Insurance", type: "expense" },
    { id: "gas", name: "Gas", type: "expense" },
    { id: "car-maintenance", name: "Car maintenance", type: "expense" },
    { id: "groceries", name: "Groceries", type: "expense" },
    { id: "discretionary", name: "Discretionary", type: "expense" },
    { id: "expenses", name: "Expenses", type: "expense" },
    { id: "income", name: "Income", type: "income" },
    { id: "excess", name: "Excess", type: "excess" },
];

const monthlyBudgets: MonthlyBudget[] = [];
const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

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
        if (categories.some((category) => category.name.toLowerCase() === name.toLowerCase())) {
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

        const category: BudgetCategory = {
            id,
            name,
            type: "expense",
        };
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
        if (categories.some((item) => item.id !== categoryId && item.name.toLowerCase() === name.toLowerCase())) {
            throw new Error("That category name is already in use.");
        }
        category.name = name;
        return { ...category };
    }

    async deleteCategory(categoryId: string): Promise<void> {
        await pause();
        if (["income", "expenses", "excess"].includes(categoryId)) {
            throw new Error("This category cannot be deleted.");
        }

        const categoryIndex = categories.findIndex((category) => category.id === categoryId);
        if (categoryIndex < 0) {
            throw new Error("Category not found.");
        }

        categories.splice(categoryIndex, 1);
        for (let index = monthlyBudgets.length - 1; index >= 0; index -= 1) {
            if (monthlyBudgets[index].categoryId === categoryId) {
                monthlyBudgets.splice(index, 1);
            }
        }
    }

    async listBudgetsForMonth(month: string) {
        await pause();
        return monthlyBudgets.filter((budget) => budget.month === month).map((budget) => ({ ...budget }));
    }

    async setMonthlyBudget(month: string, categoryId: string, amountCents: number) {
        await pause();
        const category = categories.find((item) => item.id === categoryId);
        if (!category || category.id === "expenses" || category.type === "excess") {
            throw new Error("This category does not accept a planned amount.");
        }
        if (!Number.isSafeInteger(amountCents) || amountCents < 0) {
            throw new Error("Planned amounts must be zero or greater.");
        }

        const existing = monthlyBudgets.find((budget) => budget.month === month && budget.categoryId === categoryId);
        if (existing) {
            existing.amountCents = amountCents;
            return { ...existing };
        }

        const budget = { month, categoryId, amountCents };
        monthlyBudgets.push(budget);
        return { ...budget };
    }
}
