import type { BankService } from "../../contexts/ServiceContext";
import type { BankAccountChanges, BankProviderKind } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriBankService implements BankService {
    listConnections() {
        return call(commands.listBankConnections());
    }

    startSignIn(provider: BankProviderKind) {
        return call(commands.startBankSignIn(provider));
    }

    startRepair(connectionId: string) {
        return call(commands.startBankRepair(connectionId));
    }

    async openSignIn(signInId: string) {
        await call(commands.openBankSignIn(signInId));
    }

    checkSignIn(signInId: string) {
        return call(commands.checkBankSignIn(signInId));
    }

    cancelSignIn(signInId: string) {
        return call(commands.cancelBankSignIn(signInId));
    }

    loadBankAccounts(connectionId: string) {
        return call(commands.loadBankAccounts(connectionId));
    }

    updateBankAccounts(connectionId: string, changes: BankAccountChanges) {
        return call(commands.updateBankAccounts(connectionId, changes));
    }

    syncBanks() {
        return call(commands.syncBanks());
    }

    disconnectBank(id: string) {
        return call(commands.disconnectBank(id));
    }
}
