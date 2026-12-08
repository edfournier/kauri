import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useServices } from "./use-services";
import type { PlaidLinkSuccess } from "../gen/bindings";

export const bankKeys = {
    all: ["banks"] as const,
    connections: ["banks", "connections"] as const,
};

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

    const linkToken = useMutation({
        mutationFn: () => banks.createLinkToken(),
    });

    const connect = useMutation({
        mutationFn: (link: PlaidLinkSuccess) => banks.connectBank(link),
        onSuccess: () => queryClient.invalidateQueries({ queryKey: bankKeys.all }),
    });

    const disconnect = useMutation({
        mutationFn: (id: string) => banks.disconnectBank(id),
        onSuccess: () => queryClient.invalidateQueries({ queryKey: bankKeys.all }),
    });

    return { linkToken, connect, disconnect };
}
