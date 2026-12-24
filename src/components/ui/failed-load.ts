import type { FailedLoad } from "./LoadError";

type LoadedQuery = {
    data: unknown;
    error: Error | null;
    isFetching: boolean;
    refetch: () => Promise<unknown>;
};

export function failedLoad(...queries: LoadedQuery[]): FailedLoad | undefined {
    const failed = queries.filter((query) => query.error && query.data === undefined);
    if (!failed.length) {
        return undefined;
    }

    return {
        retrying: failed.some((query) => query.isFetching),
        retry: () => failed.forEach((query) => void query.refetch()),
    };
}
