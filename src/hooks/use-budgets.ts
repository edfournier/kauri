import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useServices } from "./use-services";

export const budgetKeys = {
    all: ["budgets"] as const,
    month: (month: string) => ["budgets", "month", month] as const,
};

export function useMonthlyBudgets(month: string) {
    const { budgets } = useServices();
    return useQuery({
        queryKey: budgetKeys.month(month),
        queryFn: () => budgets.listBudgetsForMonth(month),
    });
}

export function useBudgetMutations() {
    const { budgets } = useServices();

    const queryClient = useQueryClient();

    const setMonthlyBudget = useMutation({
        mutationFn: ({ month, categoryId, amountCents }: { month: string; categoryId: string; amountCents: number }) =>
            budgets.setMonthlyBudget(month, categoryId, amountCents),
        onSuccess: () => queryClient.invalidateQueries({ queryKey: budgetKeys.all }),
    });

    return { setMonthlyBudget };
}
