import { useMemo, useState } from "react";
import { Copy, ListChecks } from "lucide-react";
import { Alert } from "../../components/ui/Alert";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { MonthSwitcher } from "../../components/ui/MonthSwitcher";
import { Page } from "../../components/ui/Page";
import { Skeleton } from "../../components/ui/Skeleton";
import { Toast } from "../../components/ui/Toast";
import { calculateBudgetSummary, emptyMonthlyPlan, hasPlannedAmounts } from "../../domain/budget";
import { currentMonth, monthLabel } from "../../domain/transactions";
import type { CategoryKind } from "../../gen/bindings";
import { useCategories, useCategoryMutations } from "../../hooks/use-categories";
import type { CategoryChanges } from "../../hooks/use-categories";
import { useBudgetMutations, useLatestPlannedMonth, useMonthlyPlan } from "../../hooks/use-budget";
import { useTransactions } from "../../hooks/use-transactions";
import { BudgetOverview } from "./BudgetOverview";
import { MonthlyBudgetTable } from "./MonthlyBudgetTable";
import { CategoryManagerDialog } from "./CategoryManagerDialog";

export function BudgetPage() {
    const [month, setMonth] = useState(currentMonth);
    const [kind, setKind] = useState<CategoryKind>("expense");
    const [categoryManagerOpen, setCategoryManagerOpen] = useState(false);
    const [toast, setToast] = useState("");

    const categories = useCategories();
    const monthlyPlan = useMonthlyPlan(month);
    const latestPlannedMonth = useLatestPlannedMonth(month);
    const transactions = useTransactions({ month, query: "", direction: "all", source: "all", categoryId: "all" });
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

    function saveCategoryPlan(categoryId: string, amountCents: number) {
        budgetMutations.setCategoryPlan.mutate({ month, categoryId, amountCents });
    }

    function copyMonthlyPlan(fromMonth: string) {
        budgetMutations.copyMonthlyPlan.mutate(
            { fromMonth, toMonth: month },
            { onSuccess: () => setToast(`Copied ${monthLabel(fromMonth)} plan`) },
        );
    }

    function saveCategoryChanges(changes: CategoryChanges) {
        categoryMutations.saveChanges.mutate(changes, {
            onSuccess: () => {
                setCategoryManagerOpen(false);
                setToast("Categories saved");
            },
        });
    }

    function closeCategoryManager() {
        setCategoryManagerOpen(false);
        categoryMutations.saveChanges.reset();
    }

    const error =
        categories.error ??
        monthlyPlan.error ??
        transactions.error ??
        budgetMutations.setCategoryPlan.error ??
        budgetMutations.copyMonthlyPlan.error;

    const copySource =
        !monthlyPlan.isPlaceholderData && monthlyPlan.data && !hasPlannedAmounts(monthlyPlan.data)
            ? latestPlannedMonth.data
            : undefined;

    const isLoading = categories.isPending || monthlyPlan.isPending || transactions.isPending;
    const switchingMonth = monthlyPlan.isPlaceholderData || transactions.isPlaceholderData;

    return (
        <Page
            title="Budget"
            description="Review and adjust your plan for one month."
            actions={
                <>
                    <MonthSwitcher value={month} onChange={setMonth} ariaLabel="Choose budget month" />
                    <span aria-hidden="true" className="mx-1 hidden h-6 w-px bg-line sm:block" />
                    <Button
                        icon={ListChecks}
                        onClick={() => setCategoryManagerOpen(true)}
                        disabled={categories.isPending}
                    >
                        Manage categories
                    </Button>
                </>
            }
        >
            {error && <Alert className="mb-4">{error instanceof Error ? error.message : String(error)}</Alert>}

            <BudgetOverview summary={isLoading ? undefined : monthlySummary} />

            {isLoading ? (
                <Card aria-label="Loading monthly budget" className="space-y-5 p-5">
                    {[0, 1, 2, 3, 4, 5].map((row) => (
                        <div key={row} className="flex items-center justify-between gap-6">
                            <Skeleton className="h-3.5 w-36" />
                            <Skeleton className="h-4 w-20" />
                            <Skeleton className="h-4 w-20" />
                            <Skeleton className="h-4 w-20" />
                        </div>
                    ))}
                </Card>
            ) : (
                <MonthlyBudgetTable
                    summary={monthlySummary}
                    kind={kind}
                    onKindChange={setKind}
                    saving={budgetMutations.setCategoryPlan.isPending || switchingMonth}
                    onCategoryPlanChange={saveCategoryPlan}
                    actions={
                        copySource && (
                            <Button
                                icon={Copy}
                                onClick={() => copyMonthlyPlan(copySource)}
                                disabled={budgetMutations.copyMonthlyPlan.isPending}
                            >
                                Copy last plan
                            </Button>
                        )
                    }
                />
            )}
            {categoryManagerOpen && (
                <CategoryManagerDialog
                    categories={categories.data ?? []}
                    initialKind={kind}
                    saving={categoryMutations.saveChanges.isPending}
                    error={categoryMutations.saveChanges.error?.message}
                    onClose={closeCategoryManager}
                    onSave={saveCategoryChanges}
                />
            )}
            {toast && <Toast message={toast} onClose={() => setToast("")} />}
        </Page>
    );
}
