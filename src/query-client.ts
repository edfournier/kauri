import { MutationCache, QueryCache, QueryClient } from "@tanstack/react-query";
import { notify } from "./hooks/use-notices";

declare module "@tanstack/react-query" {
    interface Register {
        mutationMeta: {
            errorPrefix?: string;
        };
    }
}

export function createQueryClient() {
    return new QueryClient({
        queryCache: new QueryCache({
            onError: (error) => notify.error(error),
        }),
        mutationCache: new MutationCache({
            onError: (error, _variables, _context, mutation) => notify.error(error, mutation.meta?.errorPrefix),
        }),
        defaultOptions: {
            queries: {
                staleTime: 30_000,
                retry: 1,
                refetchOnWindowFocus: false,
            },
            mutations: {
                retry: 0,
            },
        },
    });
}
