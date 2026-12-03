import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { FinanceTransaction, NewTransaction } from "../gen/bindings";
import type { TransactionFilters } from "../domain/transactions";
import { useServices } from "./use-services";

export const transactionKeys = {
    all: ["transactions"] as const,
    list: (filters: TransactionFilters) => ["transactions", filters] as const,
    year: (year: number) => ["transactions", "year", year] as const,
};

export function useTransactions(filters: TransactionFilters) {
    const { transactions: service } = useServices();
    return useQuery({
        queryKey: transactionKeys.list(filters),
        queryFn: () => service.listTransactions(filters),
    });
}

export function useTransactionsForYear(year: number) {
    const { transactions: service } = useServices();
    return useQuery({
        queryKey: transactionKeys.year(year),
        queryFn: () => service.listTransactionsForYear(year),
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
        onMutate: async ({ transactionId, categoryId }) => {
            await queryClient.cancelQueries({ queryKey: transactionKeys.all });
            const previousTransactions = queryClient.getQueriesData<FinanceTransaction[]>({
                queryKey: transactionKeys.all,
            });

            queryClient.setQueriesData<FinanceTransaction[]>({ queryKey: transactionKeys.all }, (current) =>
                current?.map((transaction) =>
                    transaction.id === transactionId ? { ...transaction, categoryId } : transaction,
                ),
            );

            return { previousTransactions };
        },
        onError: (_error, _variables, context) => {
            context?.previousTransactions.forEach(([queryKey, transactions]) => {
                queryClient.setQueryData(queryKey, transactions);
            });
        },
        onSuccess: (updatedTransaction) => {
            queryClient.setQueriesData<FinanceTransaction[]>({ queryKey: transactionKeys.all }, (current) =>
                current?.map((transaction) =>
                    transaction.id === updatedTransaction.id ? updatedTransaction : transaction,
                ),
            );
        },
        onSettled: () => {
            void queryClient.invalidateQueries({ queryKey: transactionKeys.all });
        },
    });

    const syncCreditCards = useMutation({
        mutationFn: () => service.sync(),
        onSuccess: refreshTransactions,
    });

    return { create, updateCategory, syncCreditCards };
}
