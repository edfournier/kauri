import type { AccountService } from "../../contexts/ServiceContext";
import type { Account, AccountDetails } from "../../gen/bindings";

export const accounts: Account[] = [
    {
        id: "checking",
        name: "Everyday checking",
        accountType: "checking",
        link: { connectionId: "demo-bank", institutionName: "Example Bank", mask: "4321" },
    },
    {
        id: "visa",
        name: "Visa card",
        accountType: "credit_card",
        link: { connectionId: "demo-bank", institutionName: "Example Bank", mask: "8765" },
    },
    {
        id: "savings",
        name: "Rainy day savings",
        accountType: "savings",
        link: { connectionId: "demo-credit-union", institutionName: "Example Credit Union", mask: "2468" },
    },
    { id: "wallet", name: "Wallet", accountType: "cash" },
];

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

export function sortByName() {
    accounts.sort((a, b) => a.name.localeCompare(b.name));
}

function validatedName(name: string, accountId?: string) {
    const trimmed = name.trim();
    if (!trimmed) {
        throw new Error("Enter an account name.");
    }
    if (accounts.some((account) => account.id !== accountId && account.name.toLowerCase() === trimmed.toLowerCase())) {
        throw new Error("An account with that name already exists.");
    }
    return trimmed;
}

export class StubAccountService implements AccountService {
    constructor(private readonly onDelete: (accountId: string) => void) {
        sortByName();
    }

    async listAccounts() {
        await pause();
        return accounts.map((account) => ({ ...account }));
    }

    async createAccount(details: AccountDetails) {
        await pause();
        const account: Account = {
            id: crypto.randomUUID(),
            name: validatedName(details.name),
            accountType: details.accountType,
        };
        accounts.push(account);
        sortByName();
        return { ...account };
    }

    async updateAccount(accountId: string, changes: AccountDetails) {
        await pause();
        const account = accounts.find((item) => item.id === accountId);
        if (!account) {
            throw new Error("Account not found.");
        }

        const name = changes.name.trim();
        if (account.link && name !== account.name) {
            throw new Error("A connected account keeps its bank's name.");
        }
        if (name !== account.name) {
            account.name = validatedName(name, accountId);
        }
        account.accountType = changes.accountType;
        sortByName();
        return { ...account };
    }

    async deleteAccount(accountId: string) {
        await pause();
        const index = accounts.findIndex((account) => account.id === accountId);
        if (index < 0) {
            throw new Error("Account not found.");
        }

        accounts.splice(index, 1);
        this.onDelete(accountId);
    }
}
