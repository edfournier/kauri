import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useServices } from "./use-services";
import type { PlaidCredentialsInput } from "../gen/bindings";

export const plaidKeys = {
    all: ["plaid"] as const,
    settings: ["plaid", "settings"] as const,
};

export function usePlaidSettings() {
    const { plaidSettings } = useServices();
    return useQuery({
        queryKey: plaidKeys.settings,
        queryFn: () => plaidSettings.getSettings(),
    });
}

export function usePlaidMutations() {
    const { plaidSettings } = useServices();

    const queryClient = useQueryClient();

    const save = useMutation({
        mutationFn: (credentials: PlaidCredentialsInput) => plaidSettings.saveCredentials(credentials),
        onSuccess: (settings) => queryClient.setQueryData(plaidKeys.settings, settings),
    });

    const clear = useMutation({
        mutationFn: () => plaidSettings.clearCredentials(),
        onSuccess: () => queryClient.invalidateQueries({ queryKey: plaidKeys.all }),
    });

    return { save, clear };
}
