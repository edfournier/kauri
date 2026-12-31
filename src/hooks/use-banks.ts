import { useMutation, useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";
import { syncNotice } from "../domain/banks";
import { accountKeys } from "./use-accounts";
import { budgetKeys } from "./use-budget";
import { notify } from "./use-notices";
import { transactionKeys } from "./use-transactions";
import { useServices } from "./use-services";
import type { BankAccountChanges } from "../gen/bindings";

export const bankKeys = {
    all: ["banks"] as const,
    connections: ["banks", "connections"] as const,
};

export function refreshBanks(queryClient: QueryClient) {
    return Promise.all([
        queryClient.invalidateQueries({ queryKey: bankKeys.all }),
        queryClient.invalidateQueries({ queryKey: accountKeys.all }),
    ]);
}

export function useBankConnections() {
    const { banks } = useServices();
    return useQuery({
        queryKey: bankKeys.connections,
        queryFn: () => banks.listConnections(),
    });
}

export function useBankMutations() {
    const { banks } = useServices();

    const queryClient = useQueryClient();

    const loadAccounts = useMutation({
        mutationFn: (connectionId: string) => banks.loadBankAccounts(connectionId),
        onSuccess: () => refreshBanks(queryClient),
    });

    const updateAccounts = useMutation({
        mutationFn: ({ connectionId, changes }: { connectionId: string; changes: BankAccountChanges }) =>
            banks.updateBankAccounts(connectionId, changes),
        onSuccess: () => refreshBanks(queryClient),
    });

    const sync = useMutation({
        mutationFn: () => banks.syncBanks(),
        meta: { errorPrefix: "Couldn't sync" },
        onSuccess: (result) => notify.show(syncNotice(result)),
        onSettled: () =>
            Promise.all([
                refreshBanks(queryClient),
                queryClient.invalidateQueries({ queryKey: transactionKeys.all }),
                queryClient.invalidateQueries({ queryKey: budgetKeys.all }),
            ]),
    });

    const disconnect = useMutation({
        mutationFn: (id: string) => banks.disconnectBank(id),
        onSuccess: () => refreshBanks(queryClient),
    });

    return { loadAccounts, updateAccounts, sync, disconnect };
}
