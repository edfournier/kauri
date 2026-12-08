import type { BankService } from "../../contexts/ServiceContext";
import type { PlaidLinkSuccess } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriBankService implements BankService {
    createLinkToken() {
        return call(commands.createPlaidLinkToken());
    }

    connectBank(link: PlaidLinkSuccess) {
        return call(commands.connectBank(link));
    }
}
