import { useMemo, useState } from "react";
import { CalendarPicker } from "../../components/ui/CalendarPicker";
import { FilterPanel } from "../../components/ui/FilterPanel";
import { Toast } from "../../components/ui/Toast";
import type { BudgetCategoryUpdate } from "../../domain/budgets";
import { calculateBudgetSummary, emptyMonthlyPlan } from "../../domain/budgets";
import { currentMonth } from "../../domain/transactions";
import { useCategories, useCategoryMutations } from "../../hooks/use-categories";
import { useBudgetMutations, useMonthlyPlan } from "../../hooks/use-budgets";
import { useTransactions } from "../../hooks/use-transactions";
import { MonthlyBudgetTable } from "./MonthlyBudgetTable";
import { CategoryDialog } from "./CategoryDialog";
import { CategoryManagerDialog } from "./CategoryManagerDialog";

export function BudgetPage() {
    const [month, setMonth] = useState(currentMonth);
    const [categoryDialogOpen, setCategoryDialogOpen] = useState(false);
    const [categoryManagerOpen, setCategoryManagerOpen] = useState(false);
    const [toast, setToast] = useState("");

    const categories = useCategories();
    const monthlyPlan = useMonthlyPlan(month);
    const transactions = useTransactions({ month, query: "", kind: "all", source: "all", categoryId: "all" });
    const budgetMutations = useBudgetMutations();
    const categoryMutations = useCategoryMutations();

    const monthlySummary = useMemo(
        () =>
            calculateBudgetSummary(
                categories.data ?? [],
                monthlyPlan.data ?? emptyMonthlyPlan(month),
                transactions.data ?? [],
            ),
        [categories.data, monthlyPlan.data, month, transactions.data],
    );

    function saveIncomePlan(amountCents: number) {
        budgetMutations.setPlannedIncome.mutate({ month, amountCents });
    }

    function saveCategoryPlan(categoryId: string, amountCents: number) {
        budgetMutations.setCategoryPlan.mutate({ month, categoryId, amountCents });
    }

    function addCategory(name: string) {
        categoryMutations.create.mutate(
            { name },
            {
                onSuccess: (category) => {
                    setCategoryDialogOpen(false);
                    setToast(`${category.name} category added.`);
                },
            },
        );
    }

    function updateCategory(categoryId: string, changes: BudgetCategoryUpdate) {
        categoryMutations.update.mutate(
            { categoryId, changes },
            { onSuccess: (category) => setToast(`${category.name} updated.`) },
        );
    }

    function deleteCategory(categoryId: string) {
        const category = categories.data?.find((item) => item.id === categoryId);
        categoryMutations.remove.mutate(categoryId, {
            onSuccess: () => setToast(`${category?.name ?? "Category"} deleted.`),
        });
    }

    const error =
        categories.error ??
        monthlyPlan.error ??
        transactions.error ??
        categoryMutations.create.error ??
        categoryMutations.update.error ??
        categoryMutations.remove.error ??
        budgetMutations.setPlannedIncome.error ??
        budgetMutations.setCategoryPlan.error;

    const isLoading = categories.isPending || monthlyPlan.isPending || transactions.isPending;

    return (
        <main className="min-h-screen w-full px-3 py-5 text-stone-900 sm:px-5 lg:px-6 lg:py-8">
            <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <div>
                    <h1 className="mt-1 text-3xl font-semibold tracking-tight">Budget</h1>
                    <p className="mt-2 text-sm text-stone-500">Review and adjust your plan for one month.</p>
                </div>
                <div className="flex flex-wrap gap-2">
                    <button
                        onClick={() => setCategoryManagerOpen(true)}
                        disabled={categories.isPending}
                        className="button-secondary disabled:opacity-50"
                    >
                        Manage categories
                    </button>
                    <button
                        onClick={() => setCategoryDialogOpen(true)}
                        disabled={categories.isPending}
                        className="button-primary disabled:opacity-50"
                    >
                        + Add category
                    </button>
                </div>
            </header>

            <FilterPanel>
                <div className="w-40 max-w-full">
                    <label className="block text-xs font-medium text-stone-600">Month</label>
                    <div className="mt-2">
                        <CalendarPicker
                            mode="month"
                            value={month}
                            onChange={setMonth}
                            ariaLabel="Choose budget month"
                        />
                    </div>
                </div>
            </FilterPanel>

            {error && (
                <div
                    role="alert"
                    className="mb-4 rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-900"
                >
                    {error instanceof Error ? error.message : String(error)}
                </div>
            )}

            {isLoading ? (
                <div className="rounded-2xl border border-stone-200 bg-white px-6 py-16 text-center text-sm text-stone-500">
                    Loading monthly budget…
                </div>
            ) : (
                <MonthlyBudgetTable
                    summary={monthlySummary}
                    saving={budgetMutations.setPlannedIncome.isPending || budgetMutations.setCategoryPlan.isPending}
                    onIncomePlanChange={saveIncomePlan}
                    onCategoryPlanChange={saveCategoryPlan}
                />
            )}

            {categoryDialogOpen && (
                <CategoryDialog
                    saving={categoryMutations.create.isPending}
                    onClose={() => setCategoryDialogOpen(false)}
                    onSave={addCategory}
                />
            )}
            {categoryManagerOpen && (
                <CategoryManagerDialog
                    categories={categories.data ?? []}
                    saving={categoryMutations.update.isPending || categoryMutations.remove.isPending}
                    error={
                        categoryMutations.update.error instanceof Error
                            ? categoryMutations.update.error.message
                            : categoryMutations.remove.error instanceof Error
                              ? categoryMutations.remove.error.message
                              : undefined
                    }
                    onClose={() => setCategoryManagerOpen(false)}
                    onUpdate={updateCategory}
                    onDelete={deleteCategory}
                />
            )}
            {toast && <Toast message={toast} onClose={() => setToast("")} />}
        </main>
    );
}
