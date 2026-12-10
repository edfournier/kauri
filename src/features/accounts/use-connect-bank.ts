import { useEffect, useState } from "react";
import { usePlaidLink } from "react-plaid-link";
import type { BankConnection } from "../../gen/bindings";
import { useBankMutations } from "../../hooks/use-banks";

function errorMessage(error: unknown) {
    return error instanceof Error ? error.message : undefined;
}

export function useConnectBank(onConnected: (connection: BankConnection) => void) {
    const [linkToken, setLinkToken] = useState<string | null>(null);
    const [linkError, setLinkError] = useState<string>();

    const mutations = useBankMutations();

    const { open, ready } = usePlaidLink({
        token: linkToken,
        onSuccess: (publicToken, metadata) => {
            setLinkToken(null);
            if (!publicToken) {
                setLinkError("Plaid didn't finish connecting the bank. Try connecting again.");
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
                setLinkError(error.display_message ?? error.error_message);
            }
        },
    });

    useEffect(() => {
        if (linkToken && ready) {
            open();
        }
    }, [linkToken, ready, open]);

    function start() {
        setLinkError(undefined);
        mutations.connect.reset();
        mutations.linkToken.mutate(undefined, {
            onSuccess: (token) => setLinkToken(token.linkToken),
        });
    }

    return {
        start,
        busy: mutations.linkToken.isPending || linkToken !== null || mutations.connect.isPending,
        connecting: mutations.connect.isPending,
        error: linkError ?? errorMessage(mutations.linkToken.error) ?? errorMessage(mutations.connect.error),
    };
}
