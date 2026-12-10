import type { BankService } from "../../contexts/ServiceContext";
import type {
    Account,
    BankAccount,
    BankAccountChoice,
    BankConnection,
    BankDisconnection,
    PlaidLinkSuccess,
    PlaidLinkToken,
} from "../../gen/bindings";
import { canBecomeAccount } from "../../domain/accounts";
import { accounts, sortByName } from "./accounts";
import type { StubPlaidService } from "./plaid";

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

export class StubBankService implements BankService {
    private connections: BankConnection[] = [demoBank];

    constructor(private readonly plaid: StubPlaidService) {}

    async listConnections(): Promise<BankConnection[]> {
        await pause();
        return this.connections.map((connection) => ({
            ...connection,
            accounts: connection.accounts.map((account) => ({ ...account })),
        }));
    }

    async createLinkToken(): Promise<PlaidLinkToken> {
        await pause();
        this.requireEnvironment();

        throw new Error("Connecting a bank needs the Kauri desktop app.");
    }

    async connectPlaidBank(link: PlaidLinkSuccess): Promise<BankConnection> {
        await pause();
        const environment = this.requireEnvironment();
        if (!link.publicToken.trim()) {
            throw new Error("Plaid didn't finish connecting the bank. Try connecting again.");
        }

        const id = crypto.randomUUID();
        const connection: BankConnection = {
            id,
            provider: { kind: "plaid", environment },
            externalId: `item-stub-${id}`,
            institutionId: link.institutionId?.trim() || undefined,
            institutionName: link.institutionName?.trim() || undefined,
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

    async addBankAccounts(connectionId: string, choices: BankAccountChoice[]): Promise<Account[]> {
        await pause();
        const connection = this.connections.find((item) => item.id === connectionId);
        if (!connection) {
            throw new Error("That bank is no longer connected.");
        }

        const added: { bankAccount: BankAccount; account: Account }[] = [];
        for (const choice of choices) {
            const bankAccount = connection.accounts.find((account) => account.id === choice.bankAccountId);
            if (!bankAccount) {
                throw new Error("That account is no longer at this bank.");
            }
            if (!canBecomeAccount(bankAccount)) {
                throw new Error("Kauri doesn't track loan or investment accounts.");
            }
            if (bankAccount.accountId || added.some((item) => item.bankAccount === bankAccount)) {
                throw new Error(`${bankAccount.name} is already added.`);
            }

            const account: Account = {
                id: crypto.randomUUID(),
                name: bankAccount.name.trim() || "Bank account",
                accountType: choice.target.accountType,
                link: {
                    connectionId,
                    institutionName: connection.institutionName,
                    mask: bankAccount.mask,
                },
            };
            added.push({ bankAccount, account });
        }

        for (const { bankAccount, account } of added) {
            bankAccount.accountId = account.id;
            accounts.push(account);
        }
        sortByName();
        return added.map(({ account }) => ({ ...account }));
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
        const environment = this.plaid.environment();
        if (!environment) {
            throw new Error("Add your Plaid keys in Settings first.");
        }
        return environment;
    }
}
