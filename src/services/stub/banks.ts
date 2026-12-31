import type { BankService } from "../../contexts/ServiceContext";
import type {
    Account,
    BankAccount,
    BankAccountChanges,
    BankConnection,
    BankDisconnection,
    BankSignInStatus,
    BankSyncResult,
    PlaidEnvironment,
} from "../../gen/bindings";
import { canBecomeAccount } from "../../domain/accounts";
import { accounts, sortByName } from "./accounts";
import type { StubSettingsService } from "./settings";

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

function demoBankAccount(
    connectionId: string,
    accountId: string | undefined,
    details: Pick<BankAccount, "name" | "mask" | "kind">,
): BankAccount {
    return {
        id: crypto.randomUUID(),
        connectionId,
        accountId,
        externalId: `${details.name}-${connectionId}`,
        isoCurrencyCode: "USD",
        ...details,
    };
}

const demoBank: BankConnection = {
    id: "demo-bank",
    provider: { kind: "plaid", environment: "sandbox" },
    externalId: "item-demo",
    institutionName: "Example Bank",
    status: "connected",
    createdAt: "2026-01-05T12:00:00Z",
    accounts: [
        demoBankAccount("demo-bank", "checking", {
            name: "Everyday checking",
            mask: "4321",
            kind: "checking",
        }),
        demoBankAccount("demo-bank", "visa", {
            name: "Visa card",
            mask: "8765",
            kind: "credit_card",
        }),
    ],
};

const demoBankNeedingSignIn: BankConnection = {
    id: "demo-credit-union",
    provider: { kind: "plaid", environment: "sandbox" },
    externalId: "item-demo-credit-union",
    institutionName: "Example Credit Union",
    status: "reconnect_required",
    createdAt: "2026-01-05T12:00:00Z",
    accounts: [
        demoBankAccount("demo-credit-union", "savings", {
            name: "Rainy day savings",
            mask: "2468",
            kind: "savings",
        }),
    ],
};

type DemoSignIn = { checks: number } & (
    { purpose: "new bank"; environment: PlaidEnvironment } | { purpose: "repair"; connectionId: string }
);

const CHECKS_BEFORE_FINISHING = 2;

export class StubBankService implements BankService {
    private connections: BankConnection[] = [demoBank, demoBankNeedingSignIn];
    private signIns = new Map<string, DemoSignIn>();

    constructor(private readonly settings: StubSettingsService) {}

    async listConnections(): Promise<BankConnection[]> {
        await pause();
        return this.connections.map((connection) => ({
            ...connection,
            accounts: connection.accounts.map((account) => ({ ...account })),
        }));
    }

    async startSignIn(): Promise<string> {
        await pause();
        const id = crypto.randomUUID();
        this.signIns.set(id, { purpose: "new bank", environment: this.requireEnvironment(), checks: 0 });
        return id;
    }

    async startRepair(connectionId: string): Promise<string> {
        await pause();
        if (!this.connections.some((connection) => connection.id === connectionId)) {
            throw new Error("That bank is no longer connected.");
        }

        const id = crypto.randomUUID();
        this.signIns.set(id, { purpose: "repair", connectionId, checks: 0 });
        return id;
    }

    async openSignIn(): Promise<void> {
        await pause();
    }

    async checkSignIn(signInId: string): Promise<BankSignInStatus> {
        await pause();
        const signIn = this.signIns.get(signInId);
        if (!signIn) {
            return { kind: "expired" };
        }

        signIn.checks += 1;
        if (signIn.checks <= CHECKS_BEFORE_FINISHING) {
            return { kind: "waiting" };
        }

        this.signIns.delete(signInId);
        if (signIn.purpose === "repair") {
            return this.repairDemoBank(signIn.connectionId);
        }
        return { kind: "connected", connection: this.connectDemoBank(signIn.environment) };
    }

    async cancelSignIn(signInId: string): Promise<BankSignInStatus> {
        await pause();
        this.signIns.delete(signInId);
        return { kind: "canceled" };
    }

    private repairDemoBank(connectionId: string): BankSignInStatus {
        const connection = this.connections.find((item) => item.id === connectionId);
        if (!connection) {
            return { kind: "failed", message: "That bank is no longer connected." };
        }

        const repaired: BankConnection = { ...connection, status: "connected" };
        this.connections = this.connections.map((item) => (item.id === connectionId ? repaired : item));
        return { kind: "repaired", connection: repaired };
    }

    private connectDemoBank(environment: PlaidEnvironment): BankConnection {
        const id = crypto.randomUUID();
        const connection: BankConnection = {
            id,
            provider: { kind: "plaid", environment },
            externalId: `item-stub-${id}`,
            institutionName: "First Platypus Bank",
            status: "connected",
            createdAt: new Date().toISOString(),
            accounts: [
                demoBankAccount(id, undefined, {
                    name: "Plaid Checking",
                    mask: "0000",
                    kind: "checking",
                }),
                demoBankAccount(id, undefined, {
                    name: "Plaid Credit Card",
                    mask: "3333",
                    kind: "credit_card",
                }),
                demoBankAccount(id, undefined, {
                    name: "Plaid Mortgage",
                    mask: "8888",
                    kind: "loan",
                }),
            ],
        };

        this.connections.push(connection);
        return connection;
    }

    async loadBankAccounts(connectionId: string): Promise<BankConnection> {
        await pause();
        const connection = this.connections.find((item) => item.id === connectionId);
        if (!connection) {
            throw new Error("That bank is no longer connected.");
        }
        return connection;
    }

    async updateBankAccounts(connectionId: string, changes: BankAccountChanges): Promise<Account[]> {
        await pause();
        const connection = this.connections.find((item) => item.id === connectionId);
        if (!connection) {
            throw new Error("That bank is no longer connected.");
        }
        const bankAccountFor = (id: string) => {
            const bankAccount = connection.accounts.find((account) => account.id === id);
            if (!bankAccount) {
                throw new Error("That account is no longer at this bank.");
            }
            return bankAccount;
        };

        const unlinking: BankAccount[] = [];
        for (const id of changes.unlink) {
            const bankAccount = bankAccountFor(id);
            if (!bankAccount.accountId) {
                throw new Error(`${bankAccount.name} isn't added.`);
            }
            if (unlinking.includes(bankAccount)) {
                throw new Error(`${bankAccount.name} is already being removed.`);
            }
            if (changes.add.some((choice) => choice.bankAccountId === id)) {
                throw new Error(`${bankAccount.name} can't be removed and added in the same change.`);
            }
            unlinking.push(bankAccount);
        }

        const added: { bankAccount: BankAccount; account: Account }[] = [];
        for (const choice of changes.add) {
            const bankAccount = bankAccountFor(choice.bankAccountId);
            if (!canBecomeAccount(bankAccount)) {
                throw new Error("Kauri doesn't track loan or investment accounts.");
            }
            if (bankAccount.accountId || added.some((item) => item.bankAccount === bankAccount)) {
                throw new Error(`${bankAccount.name} is already added.`);
            }

            const link = { connectionId, institutionName: connection.institutionName, mask: bankAccount.mask };
            const name = bankAccount.name.trim() || "Bank account";
            const { target } = choice;

            if (target.kind === "new") {
                added.push({
                    bankAccount,
                    account: { id: crypto.randomUUID(), name, accountType: target.accountType, link },
                });
                continue;
            }

            const existing = accounts.find((account) => account.id === target.accountId);
            if (!existing) {
                throw new Error("That account no longer exists.");
            }
            if (existing.link || added.some((item) => item.account.id === existing.id)) {
                throw new Error(`${existing.name} is already linked to a bank account.`);
            }
            added.push({ bankAccount, account: { ...existing, name, link } });
        }

        for (const bankAccount of unlinking) {
            const account = accounts.find((item) => item.id === bankAccount.accountId);
            if (account) {
                account.link = undefined;
            }
            bankAccount.accountId = undefined;
        }

        for (const { bankAccount, account } of added) {
            bankAccount.accountId = account.id;
            const index = accounts.findIndex((item) => item.id === account.id);
            if (index === -1) {
                accounts.push(account);
            } else {
                accounts[index] = account;
            }
        }
        sortByName();
        return added.map(({ account }) => ({ ...account }));
    }

    async syncBanks(): Promise<BankSyncResult> {
        await pause();
        const failures = this.connections
            .filter((connection) => connection.status === "reconnect_required")
            .map((connection) => ({
                connectionId: connection.id,
                institutionName: connection.institutionName,
                message: "The bank needs you to sign in again.",
            }));
        return { banks: this.connections.length, added: 0, updated: 0, matched: 0, removed: 0, failures };
    }

    async disconnectBank(id: string): Promise<BankDisconnection> {
        await pause();
        if (!this.connections.some((connection) => connection.id === id)) {
            throw new Error("That bank is no longer connected.");
        }

        this.connections = this.connections.filter((connection) => connection.id !== id);
        for (const account of accounts) {
            if (account.link?.connectionId === id) {
                account.link = undefined;
            }
        }
        return { removedFromProvider: true };
    }

    unlinkAccount(accountId: string) {
        for (const connection of this.connections) {
            for (const bankAccount of connection.accounts) {
                if (bankAccount.accountId === accountId) {
                    bankAccount.accountId = undefined;
                }
            }
        }
    }

    private requireEnvironment() {
        const environment = this.settings.environment();
        if (!environment) {
            throw new Error("Add your Plaid credentials in Settings first.");
        }
        return environment;
    }
}
