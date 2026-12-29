import type { BankService } from "../../contexts/ServiceContext";
import type {
    Account,
    BankAccount,
    BankAccountChanges,
    BankConnection,
    BankDisconnection,
    BankLinkProgress,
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

type DemoLink = { environment: PlaidEnvironment; checks: number };

const CHECKS_BEFORE_CONNECTING = 2;

export class StubBankService implements BankService {
    private connections: BankConnection[] = [demoBank];
    private links = new Map<string, DemoLink>();

    constructor(private readonly settings: StubSettingsService) {}

    async listConnections(): Promise<BankConnection[]> {
        await pause();
        return this.connections.map((connection) => ({
            ...connection,
            accounts: connection.accounts.map((account) => ({ ...account })),
        }));
    }

    async startLink(): Promise<string> {
        await pause();
        const id = crypto.randomUUID();
        this.links.set(id, { environment: this.requireEnvironment(), checks: 0 });
        return id;
    }

    async openLink(): Promise<void> {
        await pause();
    }

    async checkLink(linkId: string): Promise<BankLinkProgress> {
        await pause();
        const link = this.links.get(linkId);
        if (!link) {
            return { status: "expired" };
        }

        link.checks += 1;
        if (link.checks <= CHECKS_BEFORE_CONNECTING) {
            return { status: "waiting" };
        }

        this.links.delete(linkId);
        return { status: "connected", connection: this.connectDemoBank(link.environment) };
    }

    async cancelLink(linkId: string): Promise<BankLinkProgress> {
        await pause();
        this.links.delete(linkId);
        return { status: "canceled" };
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
        return { banks: this.connections.length, added: 0, updated: 0, matched: 0, removed: 0, failures: [] };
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
