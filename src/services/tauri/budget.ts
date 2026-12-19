import type { BudgetService } from "../../contexts/ServiceContext";
import type { BudgetCategoryUpdate, NewBudgetCategory } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriBudgetService implements BudgetService {
    listCategories() {
        return call(commands.listCategories());
    }

    createCategory(category: NewBudgetCategory) {
        return call(commands.createCategory(category));
    }

    updateCategory(categoryId: string, changes: BudgetCategoryUpdate) {
        return call(commands.updateCategory(categoryId, changes));
    }

    async deleteCategory(categoryId: string) {
        await call(commands.deleteCategory(categoryId));
    }

    getMonthlyPlan(month: string) {
        return call(commands.getMonthlyPlan(month));
    }

    async setCategoryPlan(month: string, categoryId: string, amountCents: number) {
        await call(commands.setCategoryPlan(month, categoryId, amountCents));
    }

    getLatestPlannedMonth(before: string) {
        return call(commands.getLatestPlannedMonth(before));
    }

    copyMonthlyPlan(fromMonth: string, toMonth: string) {
        return call(commands.copyMonthlyPlan(fromMonth, toMonth));
    }
}
