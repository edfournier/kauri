import type { BankService } from "../../contexts/ServiceContext";
import type { BankConnection, BankDisconnection, PlaidLinkSuccess, PlaidLinkToken } from "../../gen/bindings";
import type { StubPlaidService } from "./plaid";

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

export class StubBankService implements BankService {
    private connections: BankConnection[] = [];

    constructor(private readonly plaid: StubPlaidService) {}

    async listConnections(): Promise<BankConnection[]> {
        await pause();
        return [...this.connections];
    }

    async createLinkToken(): Promise<PlaidLinkToken> {
        await pause();
        this.requireEnvironment();

        throw new Error("Connecting a bank needs the Kauri desktop app.");
    }

    async connectBank(link: PlaidLinkSuccess): Promise<BankConnection> {
        await pause();
        const environment = this.requireEnvironment();
        if (!link.publicToken.trim()) {
            throw new Error("Plaid didn't finish connecting the bank. Try connecting again.");
        }

        const id = crypto.randomUUID();
        const connection: BankConnection = {
            id,
            plaidItemId: `item-stub-${id}`,
            environment,
            institutionId: link.institutionId?.trim() || undefined,
            institutionName: link.institutionName?.trim() || undefined,
            status: "connected",
            createdAt: new Date().toISOString(),
            accounts: [
                {
                    id: crypto.randomUUID(),
                    connectionId: id,
                    plaidAccountId: `checking-${id}`,
                    name: "Plaid Checking",
                    mask: "0000",
                    accountType: "depository",
                    subtype: "checking",
                    currentBalanceCents: 110_000,
                    availableBalanceCents: 100_000,
                    isoCurrencyCode: "USD",
                },
                {
                    id: crypto.randomUUID(),
                    connectionId: id,
                    plaidAccountId: `card-${id}`,
                    name: "Plaid Credit Card",
                    mask: "3333",
                    accountType: "credit",
                    subtype: "credit card",
                    currentBalanceCents: 41_000,
                    limitCents: 200_000,
                    isoCurrencyCode: "USD",
                },
            ],
        };

        this.connections.push(connection);
        return connection;
    }

    async disconnectBank(id: string): Promise<BankDisconnection> {
        await pause();
        if (!this.connections.some((connection) => connection.id === id)) {
            throw new Error("That bank is no longer connected.");
        }

        this.connections = this.connections.filter((connection) => connection.id !== id);
        return { removedFromPlaid: true };
    }

    private requireEnvironment() {
        const environment = this.plaid.environment();
        if (!environment) {
            throw new Error("Add your Plaid keys in Settings first.");
        }
        return environment;
    }
}
