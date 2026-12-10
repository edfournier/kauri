import type { AccountService } from "../../contexts/ServiceContext";
import type { AccountDetails } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriAccountService implements AccountService {
    listAccounts() {
        return call(commands.listAccounts());
    }

    createAccount(account: AccountDetails) {
        return call(commands.createAccount(account));
    }

    updateAccount(accountId: string, changes: AccountDetails) {
        return call(commands.updateAccount(accountId, changes));
    }

    async deleteAccount(accountId: string) {
        await call(commands.deleteAccount(accountId));
    }
}
