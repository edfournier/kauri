import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { budgetKeys } from "./use-budget";
import { transactionKeys } from "./use-transactions";
import { useServices } from "./use-services";
import type { NewBudgetCategory } from "../gen/bindings";

export type CategoryChanges = {
    renames: { categoryId: string; name: string }[];
    deletions: string[];
};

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

    const saveChanges = useMutation({
        mutationFn: async ({ renames, deletions }: CategoryChanges) => {
            for (const { categoryId, name } of renames) {
                await budgets.updateCategory(categoryId, { name });
            }
            for (const categoryId of deletions) {
                await budgets.deleteCategory(categoryId);
            }
        },
        onSettled: refreshCategories,
    });

    return { create, saveChanges };
}
