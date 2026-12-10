import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { bankKeys } from "./use-banks";
import { transactionKeys } from "./use-transactions";
import { useServices } from "./use-services";
import type { AccountDetails } from "../gen/bindings";

export const accountKeys = {
    all: ["accounts"] as const,
};

export function useAccounts() {
    const { accounts } = useServices();
    return useQuery({
        queryKey: accountKeys.all,
        queryFn: () => accounts.listAccounts(),
    });
}

export function useAccountMutations() {
    const { accounts } = useServices();

    const queryClient = useQueryClient();

    const refreshAccounts = () =>
        Promise.all([
            queryClient.invalidateQueries({ queryKey: accountKeys.all }),
            queryClient.invalidateQueries({ queryKey: transactionKeys.all }),
            queryClient.invalidateQueries({ queryKey: bankKeys.all }),
        ]);

    const create = useMutation({
        mutationFn: (account: AccountDetails) => accounts.createAccount(account),
        onSuccess: refreshAccounts,
    });

    const update = useMutation({
        mutationFn: ({ accountId, changes }: { accountId: string; changes: AccountDetails }) =>
            accounts.updateAccount(accountId, changes),
        onSuccess: refreshAccounts,
    });

    const remove = useMutation({
        mutationFn: (accountId: string) => accounts.deleteAccount(accountId),
        onSuccess: refreshAccounts,
    });

    return { create, update, remove };
}
