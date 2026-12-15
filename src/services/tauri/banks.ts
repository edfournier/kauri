import type { BankService } from "../../contexts/ServiceContext";
import type { BankAccountChanges, PlaidLinkSuccess } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriBankService implements BankService {
    listConnections() {
        return call(commands.listBankConnections());
    }

    createLinkToken() {
        return call(commands.createPlaidLinkToken());
    }

    connectPlaidBank(link: PlaidLinkSuccess) {
        return call(commands.connectPlaidBank(link));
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
