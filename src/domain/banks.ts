import type { BankSyncResult } from "../gen/bindings";
import type { Notice } from "./notices";
import { counted } from "./text";

export function syncNotice(result: BankSyncResult): Notice {
    if (result.banks === 0) {
        return { message: "Connect a bank on the Accounts page to sync it.", variant: "success" };
    }

    const changes = [
        result.added > 0 && counted(result.added, "new transaction", "new transactions"),
        result.matched > 0 && `${result.matched} matched`,
        result.updated > 0 && `${result.updated} updated`,
        result.removed > 0 && `${result.removed} removed`,
    ].filter((part): part is string => Boolean(part));
    const summary = changes.length > 0 ? changes.join(", ") : "No new transactions";

    if (result.failures.length === 0) {
        return { message: summary, variant: "success" };
    }

    const failures = result.failures.map(
        (failure) => `Couldn't sync ${failure.institutionName ?? "a bank"}. ${failure.message}`,
    );
    const synced = result.failures.length < result.banks ? [`${summary}.`] : [];
    return { message: [...synced, ...failures].join(" "), variant: "error" };
}
