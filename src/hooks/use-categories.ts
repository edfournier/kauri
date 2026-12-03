import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { budgetKeys } from "./use-budget";
import { transactionKeys } from "./use-transactions";
import { useServices } from "./use-services";
import type { BudgetCategoryUpdate, NewBudgetCategory } from "../gen/bindings";

export const categoryKeys = {
    all: ["categories"] as const,
};

export function useCategories() {
    const { budgets } = useServices();
    return useQuery({
        queryKey: categoryKeys.all,
        queryFn: () => budgets.listCategories(),
    });
}

export function useCategoryMutations() {
    const { budgets } = useServices();

    const queryClient = useQueryClient();

    const refreshCategories = () =>
        Promise.all([
            queryClient.invalidateQueries({ queryKey: categoryKeys.all }),
            queryClient.invalidateQueries({ queryKey: budgetKeys.all }),
            queryClient.invalidateQueries({ queryKey: transactionKeys.all }),
        ]);

    const create = useMutation({
        mutationFn: (category: NewBudgetCategory) => budgets.createCategory(category),
        onSuccess: refreshCategories,
    });

    const update = useMutation({
        mutationFn: ({ categoryId, changes }: { categoryId: string; changes: BudgetCategoryUpdate }) =>
            budgets.updateCategory(categoryId, changes),
        onSuccess: refreshCategories,
    });

    const remove = useMutation({
        mutationFn: (categoryId: string) => budgets.deleteCategory(categoryId),
        onSuccess: refreshCategories,
    });

    return { create, update, remove };
}
