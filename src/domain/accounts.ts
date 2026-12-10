import type { Account, AccountType, BankAccount, BankAccountKind, BankProvider } from "../gen/bindings";

export const accountTypeLabels: Record<AccountType, string> = {
    checking: "Checking",
    savings: "Savings",
    credit_card: "Credit card",
    cash: "Cash",
    other: "Other",
};

export function accountName(accounts: Account[], accountId: string): string {
    return accounts.find((account) => account.id === accountId)?.name ?? "Unknown account";
}

export const providerLabels: Record<BankProvider["kind"], string> = {
    plaid: "Plaid",
};

const accountTypeByKind: Record<BankAccountKind, AccountType | null> = {
    checking: "checking",
    savings: "savings",
    credit_card: "credit_card",
    other: "other",
    loan: null,
    investment: null,
};

export function canBecomeAccount(bankAccount: BankAccount): boolean {
    return accountTypeByKind[bankAccount.kind] !== null;
}

export function suggestedAccountType(bankAccount: BankAccount): AccountType {
    return accountTypeByKind[bankAccount.kind] ?? "other";
}

export function accountNumber(mask?: string | null): string {
    return mask ? `••${mask}` : "—";
}
