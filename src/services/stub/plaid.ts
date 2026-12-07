import type { PlaidService } from "../../contexts/ServiceContext";
import type { PlaidCredentialMode, PlaidCredentialsInput, PlaidLinkToken, PlaidSettings } from "../../gen/bindings";

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));
const linkTokenLifetimeMs = 4 * 60 * 60 * 1000;

export class StubPlaidService implements PlaidService {
    private credentials: PlaidCredentialsInput | null = null;

    constructor(private readonly mode: PlaidCredentialMode = "byok") {}

    async getSettings(): Promise<PlaidSettings> {
        await pause();
        if (this.mode === "managed") {
            return { mode: this.mode, configured: true };
        }

        const { credentials } = this;
        return {
            mode: this.mode,
            configured: credentials !== null,
            environment: credentials?.environment,
            clientIdHint: credentials ? `…${credentials.clientId.slice(-4)}` : undefined,
        };
    }

    async saveCredentials(input: PlaidCredentialsInput) {
        await pause();
        this.ensureByok();

        const clientId = input.clientId.trim();
        const secret = input.secret.trim();
        if (!clientId) {
            throw new Error("Enter your Plaid client ID.");
        }
        if (!secret) {
            throw new Error("Enter your Plaid secret.");
        }

        this.credentials = { clientId, secret, environment: input.environment };
        return this.getSettings();
    }

    async clearCredentials() {
        await pause();
        this.ensureByok();
        this.credentials = null;
    }

    async createLinkToken(): Promise<PlaidLinkToken> {
        await pause();

        const environment = this.mode === "managed" ? "sandbox" : this.credentials?.environment;
        if (!environment) {
            throw new Error("Add your Plaid keys in Settings first.");
        }

        return {
            linkToken: `link-${environment}-stub-${crypto.randomUUID()}`,
            expiration: new Date(Date.now() + linkTokenLifetimeMs).toISOString(),
        };
    }

    private ensureByok() {
        if (this.mode === "managed") {
            throw new Error("Plaid is managed by this server, so its keys can't be changed here.");
        }
    }
}
