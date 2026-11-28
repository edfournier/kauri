import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { NewTransaction, TransactionFilters } from "../../domain/transactions";
import { useServices } from "../../contexts/ServiceContext";

export const transactionKeys = {
    all: ["transactions"] as const,
    list: (filters: TransactionFilters) => ["transactions", filters] as const,
    categories: ["transaction-categories"] as const,
};

export function useTransactions(filters: TransactionFilters) {
    const { transactions: service } = useServices();
    return useQuery({
        queryKey: transactionKeys.list(filters),
        queryFn: () => service.listTransactions(filters),
    });
}

export function useTransactionCategories() {
    const { transactions: service } = useServices();
    return useQuery({
        queryKey: transactionKeys.categories,
        queryFn: () => service.listCategories(),
    });
}

export function useTransactionMutations() {
    const { transactions: service } = useServices();
    const queryClient = useQueryClient();
    const refreshTransactions = () => queryClient.invalidateQueries({ queryKey: transactionKeys.all });

    const create = useMutation({
        mutationFn: (transaction: NewTransaction) => service.createTransaction(transaction),
        onSuccess: refreshTransactions,
    });

    const updateCategory = useMutation({
        mutationFn: ({ transactionId, categoryId }: { transactionId: string; categoryId?: string }) =>
            service.updateTransactionCategory(transactionId, categoryId),
        onSuccess: refreshTransactions,
    });

    const syncCreditCards = useMutation({
        mutationFn: () => service.syncCreditCards(),
        onSuccess: refreshTransactions,
    });

    return { create, updateCategory, syncCreditCards };
}
