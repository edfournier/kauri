import { useEffect, useEffectEvent, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { bankName } from "../domain/banks";
import type { BankConnection, BankLinkProgress } from "../gen/bindings";
import { refreshBanks } from "./use-banks";
import { notify } from "./use-notices";
import { useServices } from "./use-services";

const CHECK_INTERVAL_MS = 3_000;

// These only call Kauri's own backend, which handles being offline itself.
const networkMode = "always";

const linkKey = (linkId: string | undefined) => ["bank-link", linkId] as const;

function hasEnded(progress: BankLinkProgress | undefined) {
    return progress !== undefined && progress.status !== "waiting";
}

function notifyAfterLeaving(progress: BankLinkProgress) {
    if (progress.status === "connected") {
        notify.success(
            `Connected ${bankName(progress.connection)}. Choose its accounts under Manage on the Accounts page.`,
        );
    } else if (progress.status === "failed") {
        notify.error(progress.message);
    }
}

export function useConnectBank(onConnected: (connection: BankConnection) => void) {
    const { banks } = useServices();

    const queryClient = useQueryClient();

    const [linkId, setLinkId] = useState<string>();
    const mounted = useRef(false);

    const openLink = useMutation({
        mutationFn: (id: string) => banks.openLink(id),
        networkMode,
    });

    const cancelLink = useMutation({
        mutationFn: (id: string) => banks.cancelLink(id),
        networkMode,
        onMutate: (id) => queryClient.cancelQueries({ queryKey: linkKey(id) }),
        onSuccess: (progress, id) => {
            queryClient.setQueryData(linkKey(id), progress);
            if (!mounted.current) {
                notifyAfterLeaving(progress);
            }
        },
        onSettled: () => refreshBanks(queryClient),
    });

    const startLink = useMutation({
        mutationFn: () => banks.startLink("plaid"),
        networkMode,
        onSuccess: (id) => {
            if (!mounted.current) {
                cancelLink.mutate(id);
                return;
            }
            setLinkId(id);
            openLink.mutate(id);
        },
    });

    const { data: progress } = useQuery({
        queryKey: linkKey(linkId),
        queryFn: () => banks.checkLink(linkId!),
        enabled: (query) => linkId !== undefined && !cancelLink.isPending && !hasEnded(query.state.data),
        networkMode,
        refetchInterval: CHECK_INTERVAL_MS,
        refetchIntervalInBackground: true,
        retry: false,
        gcTime: 0,
    });

    const waiting = linkId !== undefined && !hasEnded(progress);

    const finish = useEffectEvent((result: BankLinkProgress) => {
        switch (result.status) {
            case "connected":
                void refreshBanks(queryClient);
                onConnected(result.connection);
                break;
            case "expired":
                notify.error("The bank sign-in expired. Connect the bank again.");
                break;
            case "failed":
                notify.error(result.message);
                break;
        }
    });

    useEffect(() => {
        if (progress) {
            finish(progress);
        }
    }, [progress]);

    const abandon = useEffectEvent(() => {
        if (waiting) {
            cancelLink.mutate(linkId);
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
        start: () => startLink.mutate(),
        reopen: () => linkId && openLink.mutate(linkId),
        cancel: () => linkId && cancelLink.mutate(linkId),
        waiting,
        canceling: cancelLink.isPending,
        busy: startLink.isPending || waiting,
    };
}
