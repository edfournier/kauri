import { useEffect, useState } from "react";
import { usePlaidLink } from "react-plaid-link";
import type { BankConnection } from "../gen/bindings";
import { useBankMutations } from "./use-banks";
import { notify } from "./use-notices";

export function useConnectBank(onConnected: (connection: BankConnection) => void) {
    const [linkToken, setLinkToken] = useState<string | null>(null);

    const mutations = useBankMutations();

    const { open, ready } = usePlaidLink({
        token: linkToken,
        onSuccess: (publicToken, metadata) => {
            setLinkToken(null);
            if (!publicToken) {
                notify.error("Plaid didn't finish connecting the bank. Try connecting again.");
                return;
            }

            const link = {
                publicToken,
                institutionId: metadata.institution?.institution_id,
                institutionName: metadata.institution?.name,
            };
            mutations.connect.mutate(link, { onSuccess: onConnected });
        },
        onExit: (error) => {
            setLinkToken(null);
            if (error) {
                notify.error(error.display_message ?? error.error_message);
            }
        },
    });

    useEffect(() => {
        if (linkToken && ready) {
            open();
        }
    }, [linkToken, ready, open]);

    function start() {
        mutations.linkToken.mutate(undefined, {
            onSuccess: (token) => setLinkToken(token.linkToken),
        });
    }

    return {
        start,
        busy: mutations.linkToken.isPending || linkToken !== null || mutations.connect.isPending,
        connecting: mutations.connect.isPending,
    };
}
