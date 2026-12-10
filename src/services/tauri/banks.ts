import type { BankService } from "../../contexts/ServiceContext";
import type { BankAccountChoice, PlaidLinkSuccess } from "../../gen/bindings";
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

    addBankAccounts(connectionId: string, choices: BankAccountChoice[]) {
        return call(commands.addBankAccounts(connectionId, choices));
    }

    disconnectBank(id: string) {
        return call(commands.disconnectBank(id));
    }
}
