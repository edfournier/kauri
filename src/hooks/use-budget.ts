import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useServices } from "./use-services";

export const budgetKeys = {
    all: ["budgets"] as const,
    month: (month: string) => ["budgets", "month", month] as const,
};

export function useMonthlyPlan(month: string) {
    const { budgets } = useServices();
    return useQuery({
        queryKey: budgetKeys.month(month),
        queryFn: () => budgets.getMonthlyPlan(month),
    });
}

export function useBudgetMutations() {
    const { budgets } = useServices();

    const queryClient = useQueryClient();
    const refreshMonth = (month: string) => queryClient.invalidateQueries({ queryKey: budgetKeys.month(month) });

    const setCategoryPlan = useMutation({
        mutationFn: ({ month, categoryId, amountCents }: { month: string; categoryId: string; amountCents: number }) =>
            budgets.setCategoryPlan(month, categoryId, amountCents),
        onSuccess: (_, { month }) => refreshMonth(month),
    });

    return { setCategoryPlan };
}
