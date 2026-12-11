import type { PlaidSettingsService } from "../../contexts/ServiceContext";
import type { PlaidCredentialsInput, PlaidEnvironment, PlaidSettings } from "../../gen/bindings";

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

export class StubPlaidSettingsService implements PlaidSettingsService {
    private credentials: PlaidCredentialsInput | null = null;

    async getSettings(): Promise<PlaidSettings> {
        await pause();

        const { credentials } = this;
        return {
            configured: credentials !== null,
            environment: credentials?.environment,
            clientIdHint: credentials ? `…${credentials.clientId.slice(-4)}` : undefined,
        };
    }

    async saveCredentials(input: PlaidCredentialsInput) {
        await pause();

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
        this.credentials = null;
    }

    environment(): PlaidEnvironment | undefined {
        return this.credentials?.environment;
    }
}
