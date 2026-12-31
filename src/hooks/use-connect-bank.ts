import { useEffect, useEffectEvent, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { bankName } from "../domain/banks";
import type { BankConnection, BankSignInStatus } from "../gen/bindings";
import { refreshBanks } from "./use-banks";
import { notify } from "./use-notices";
import { useServices } from "./use-services";

const CHECK_INTERVAL_MS = 3_000;

// These only call Kauri's own backend, which handles being offline itself.
const networkMode = "always";

const signInKey = (signInId: string | undefined) => ["bank-sign-in", signInId] as const;

function hasEnded(status: BankSignInStatus | undefined) {
    return status !== undefined && status.kind !== "waiting";
}

function repairedMessage(connection: BankConnection) {
    return `Signed in to ${bankName(connection)} again`;
}

function notifyAfterLeaving(status: BankSignInStatus) {
    if (status.kind === "connected") {
        notify.success(
            `Connected ${bankName(status.connection)}. Press "Manage" on the Accounts page to choose its accounts.`,
        );
    } else if (status.kind === "repaired") {
        notify.success(repairedMessage(status.connection));
    } else if (status.kind === "failed") {
        notify.error(status.message);
    }
}

type ConnectBankOptions = {
    onConnected: (connection: BankConnection) => void;
    onRepaired: (connection: BankConnection) => void;
};

/** Runs a bank sign-in from start to finish, for a new bank or to repair one that needs signing in again. */
export function useConnectBank({ onConnected, onRepaired }: ConnectBankOptions) {
    const { banks } = useServices();

    const queryClient = useQueryClient();

    const [signInId, setSignInId] = useState<string>();
    const [repairing, setRepairing] = useState<BankConnection>();
    const mounted = useRef(false);

    const openSignIn = useMutation({
        mutationFn: (id: string) => banks.openSignIn(id),
        networkMode,
    });

    const cancelSignIn = useMutation({
        mutationFn: (id: string) => banks.cancelSignIn(id),
        networkMode,
        onMutate: (id) => queryClient.cancelQueries({ queryKey: signInKey(id) }),
        onSuccess: (status, id) => {
            queryClient.setQueryData(signInKey(id), status);
            if (!mounted.current) {
                notifyAfterLeaving(status);
            }
        },
        onSettled: () => refreshBanks(queryClient),
    });

    const startSignIn = useMutation({
        mutationFn: (connection: BankConnection | undefined) =>
            connection ? banks.startRepair(connection.id) : banks.startSignIn("plaid"),
        networkMode,
        onSuccess: (id, connection) => {
            if (!mounted.current) {
                cancelSignIn.mutate(id);
                return;
            }
            setSignInId(id);
            setRepairing(connection);
            openSignIn.mutate(id);
        },
    });

    const { data: status } = useQuery({
        queryKey: signInKey(signInId),
        queryFn: () => banks.checkSignIn(signInId!),
        enabled: (query) => signInId !== undefined && !cancelSignIn.isPending && !hasEnded(query.state.data),
        networkMode,
        refetchInterval: CHECK_INTERVAL_MS,
        refetchIntervalInBackground: true,
        retry: false,
        gcTime: 0,
    });

    const waiting = signInId !== undefined && !hasEnded(status);

    const finish = useEffectEvent((result: BankSignInStatus) => {
        switch (result.kind) {
            case "connected":
                void refreshBanks(queryClient);
                onConnected(result.connection);
                break;
            case "repaired":
                void refreshBanks(queryClient);
                notify.success(repairedMessage(result.connection));
                onRepaired(result.connection);
                break;
            case "expired":
                notify.error("The bank sign-in expired. Start it again.");
                break;
            case "failed":
                notify.error(result.message);
                break;
        }
    });

    useEffect(() => {
        if (status) {
            finish(status);
        }
    }, [status]);

    const abandon = useEffectEvent(() => {
        if (waiting) {
            cancelSignIn.mutate(signInId);
        }
    });

    useEffect(() => {
        mounted.current = true;
        return () => {
            mounted.current = false;
            abandon();
        };
    }, []);

    return {
        start: () => startSignIn.mutate(undefined),
        repair: (connection: BankConnection) => startSignIn.mutate(connection),
        reopen: () => signInId && openSignIn.mutate(signInId),
        cancel: () => signInId && cancelSignIn.mutate(signInId),
        waiting,
        repairing,
        canceling: cancelSignIn.isPending,
        busy: startSignIn.isPending || waiting,
    };
}
