import type { PlaidService } from "../../contexts/ServiceContext";
import type { PlaidCredentialMode, PlaidCredentialsInput, PlaidEnvironment, PlaidSettings } from "../../gen/bindings";

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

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

    environment(): PlaidEnvironment | undefined {
        return this.mode === "managed" ? "sandbox" : this.credentials?.environment;
    }

    private ensureByok() {
        if (this.mode === "managed") {
            throw new Error("Plaid is managed by this server, so its keys can't be changed here.");
        }
    }
}
