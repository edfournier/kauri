import type { PlaidService } from "../../contexts/ServiceContext";
import type { PlaidCredentialsInput } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriPlaidService implements PlaidService {
    getSettings() {
        return call(commands.getPlaidSettings());
    }

    saveCredentials(credentials: PlaidCredentialsInput) {
        return call(commands.savePlaidCredentials(credentials));
    }

    async clearCredentials() {
        await call(commands.clearPlaidCredentials());
    }

    createLinkToken() {
        return call(commands.createPlaidLinkToken());
    }
}
