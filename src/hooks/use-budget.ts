import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useServices } from "./use-services";

export const budgetKeys = {
    all: ["budgets"] as const,
    month: (month: string) => ["budgets", "month", month] as const,
    latestPlanned: ["budgets", "latest-planned"] as const,
    latestPlannedBefore: (month: string) => ["budgets", "latest-planned", month] as const,
};

export function useMonthlyPlan(month: string) {
    const { budgets } = useServices();
    return useQuery({
        queryKey: budgetKeys.month(month),
        queryFn: () => budgets.getMonthlyPlan(month),
        placeholderData: keepPreviousData,
    });
}

export function useLatestPlannedMonth(before: string) {
    const { budgets } = useServices();
    return useQuery({
        queryKey: budgetKeys.latestPlannedBefore(before),
        queryFn: () => budgets.getLatestPlannedMonth(before),
    });
}

export function useBudgetMutations() {
    const { budgets } = useServices();

    const queryClient = useQueryClient();
    const refreshMonth = (month: string) =>
        Promise.all([
            queryClient.invalidateQueries({ queryKey: budgetKeys.month(month) }),
            queryClient.invalidateQueries({ queryKey: budgetKeys.latestPlanned }),
        ]);

    const setCategoryPlan = useMutation({
        mutationFn: ({ month, categoryId, amountCents }: { month: string; categoryId: string; amountCents: number }) =>
            budgets.setCategoryPlan(month, categoryId, amountCents),
        onSuccess: (_, { month }) => refreshMonth(month),
    });

    const copyMonthlyPlan = useMutation({
        mutationFn: ({ fromMonth, toMonth }: { fromMonth: string; toMonth: string }) =>
            budgets.copyMonthlyPlan(fromMonth, toMonth),
        onSuccess: (_, { toMonth }) => refreshMonth(toMonth),
    });

    return { setCategoryPlan, copyMonthlyPlan };
}
