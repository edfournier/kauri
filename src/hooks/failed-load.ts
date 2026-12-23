type LoadedQuery = {
    data: unknown;
    error: Error | null;
    isFetching: boolean;
    refetch: () => Promise<unknown>;
};

export type FailedLoad = {
    retrying: boolean;
    retry: () => void;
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
