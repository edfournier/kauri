import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { FinanceTransaction, NewTransaction, TransactionClassification } from "../gen/bindings";
import type { TransactionFilters } from "../domain/transactions";
import { withClassification } from "../domain/transactions";
import { useServices } from "./use-services";

export const transactionKeys = {
    all: ["transactions"] as const,
    list: (filters: TransactionFilters) => ["transactions", filters] as const,
    year: (year: number) => ["transactions", "year", year] as const,
    transferCandidates: (transactionId: string) => ["transactions", "transfer-candidates", transactionId] as const,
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

export function useTransferCandidates(transactionId: string) {
    const { transactions: service } = useServices();
    return useQuery({
        queryKey: transactionKeys.transferCandidates(transactionId),
        queryFn: () => service.listTransferCandidates(transactionId),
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

    const classify = useMutation({
        mutationFn: ({
            transactionId,
            classification,
        }: {
            transactionId: string;
            classification: TransactionClassification;
        }) => service.classifyTransaction(transactionId, classification),
        onMutate: async ({ transactionId, classification }) => {
            await queryClient.cancelQueries({ queryKey: transactionKeys.all });
            const previousTransactions = queryClient.getQueriesData<FinanceTransaction[]>({
                queryKey: transactionKeys.all,
            });

            queryClient.setQueriesData<FinanceTransaction[]>({ queryKey: transactionKeys.all }, (current) =>
                current?.map((transaction) =>
                    transaction.id === transactionId ? withClassification(transaction, classification) : transaction,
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

    const linkTransfer = useMutation({
        mutationFn: ({ transactionId, counterpartId }: { transactionId: string; counterpartId: string }) =>
            service.linkTransfer(transactionId, counterpartId),
        onSuccess: refreshTransactions,
    });

    const unlinkTransfer = useMutation({
        mutationFn: (transactionId: string) => service.unlinkTransfer(transactionId),
        onSuccess: refreshTransactions,
    });

    return { create, classify, linkTransfer, unlinkTransfer };
}
