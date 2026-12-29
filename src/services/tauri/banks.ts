import type { BankService } from "../../contexts/ServiceContext";
import type { BankAccountChanges, BankProviderKind } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriBankService implements BankService {
    listConnections() {
        return call(commands.listBankConnections());
    }

    startLink(provider: BankProviderKind) {
        return call(commands.startBankLink(provider));
    }

    async openLink(linkId: string) {
        await call(commands.openBankLink(linkId));
    }

    checkLink(linkId: string) {
        return call(commands.checkBankLink(linkId));
    }

    cancelLink(linkId: string) {
        return call(commands.cancelBankLink(linkId));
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
