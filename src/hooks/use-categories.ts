import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { budgetKeys } from "./use-budget";
import { transactionKeys } from "./use-transactions";
import { useServices } from "./use-services";
import type { NewBudgetCategory } from "../gen/bindings";

export type CategoryChanges = {
    deletions: string[];
    renames: { categoryId: string; name: string }[];
    additions: NewBudgetCategory[];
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

    const saveChanges = useMutation({
        mutationFn: async ({ deletions, renames, additions }: CategoryChanges) => {
            for (const categoryId of deletions) {
                await budgets.deleteCategory(categoryId);
            }
            for (const { categoryId, name } of renames) {
                await budgets.updateCategory(categoryId, { name });
            }
            for (const category of additions) {
                await budgets.createCategory(category);
            }
        },
        onSettled: refreshCategories,
    });

    return { saveChanges };
}
