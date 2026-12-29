import type { BankConnection, BankSyncResult } from "../gen/bindings";
import type { Notice } from "./notices";
import { counted } from "./text";

export function bankName(connection: BankConnection) {
    return connection.institutionName ?? "your bank";
}

export function syncNotice(result: BankSyncResult): Notice {
    if (result.banks === 0) {
        return { message: "Connect a bank on the Accounts page to sync it.", variant: "info" };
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

const relativeUnits: [Intl.RelativeTimeFormatUnit, number][] = [
    ["day", 86_400_000],
    ["hour", 3_600_000],
    ["minute", 60_000],
];

export function lastSyncedLabel(lastSyncedAt: string | null | undefined, now = new Date()): string {
    if (!lastSyncedAt) {
        return "Not synced yet";
    }

    const elapsed = now.getTime() - new Date(lastSyncedAt).getTime();
    if (!Number.isFinite(elapsed)) {
        return "Not synced yet";
    }
    if (elapsed < 60_000) {
        return "Synced just now";
    }

    const [unit, size] = relativeUnits.find(([, size]) => elapsed >= size) ?? relativeUnits[2];
    if (unit === "day" && elapsed >= 7 * size) {
        const date = new Date(lastSyncedAt).toLocaleDateString("en-US", { month: "short", day: "numeric" });
        return `Synced ${date}`;
    }

    const format = new Intl.RelativeTimeFormat("en-US", { numeric: "auto" });
    return `Synced ${format.format(-Math.floor(elapsed / size), unit)}`;
}
