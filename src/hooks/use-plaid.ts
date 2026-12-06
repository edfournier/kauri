import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useServices } from "./use-services";
import type { PlaidCredentialsInput } from "../gen/bindings";

export const plaidKeys = {
    all: ["plaid"] as const,
    settings: ["plaid", "settings"] as const,
};

export function usePlaidSettings() {
    const { plaid } = useServices();
    return useQuery({
        queryKey: plaidKeys.settings,
        queryFn: () => plaid.getSettings(),
    });
}

export function usePlaidMutations() {
    const { plaid } = useServices();

    const queryClient = useQueryClient();

    const save = useMutation({
        mutationFn: (credentials: PlaidCredentialsInput) => plaid.saveCredentials(credentials),
        onSuccess: (settings) => queryClient.setQueryData(plaidKeys.settings, settings),
    });

    const clear = useMutation({
        mutationFn: () => plaid.clearCredentials(),
        onSuccess: () => queryClient.invalidateQueries({ queryKey: plaidKeys.all }),
    });

    return { save, clear };
}
