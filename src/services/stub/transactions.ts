import type { TransactionService } from "../../contexts/ServiceContext";
import type { FinanceTransaction, TransactionClassification, TransactionDetails } from "../../gen/bindings";
import type { TransactionFilters } from "../../domain/transactions";
import { directionOf, isBankOwned, matchesCategoryFilter, withClassification } from "../../domain/transactions";
import { accounts } from "./accounts";
import { categories } from "./budget";

function exampleDate(day: number): string {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

const transferCandidateLimit = 20;

type Example = Omit<FinanceTransaction, "transfer" | "ownership"> & { transfer?: boolean };

function makeExamples(): FinanceTransaction[] {
    const examples: Example[] = [
        {
            id: "demo-1",
            date: exampleDate(27),
            description: "Market Basket",
            merchant: "Market Basket",
            amountCents: -8642,
            status: "posted",
            categoryId: "groceries",
            accountId: "visa",
            source: "demo",
        },
        {
            id: "demo-2",
            date: exampleDate(25),
            description: "Electric utility",
            merchant: "National Grid",
            amountCents: -12840,
            status: "posted",
            categoryId: "utilities",
            accountId: "checking",
            source: "demo",
        },
        {
            id: "demo-3",
            date: exampleDate(23),
            description: "Dinner with friends",
            merchant: "The Corner Table",
            amountCents: -6840,
            status: "posted",
            categoryId: "discretionary",
            accountId: "visa",
            source: "demo",
        },
        {
            id: "demo-10",
            date: exampleDate(21),
            description: "Grocery return",
            merchant: "Whole Foods",
            amountCents: 1299,
            status: "posted",
            categoryId: "groceries",
            accountId: "visa",
            source: "demo",
        },
        {
            id: "demo-4",
            date: exampleDate(20),
            description: "Monthly rent",
            amountCents: -175000,
            status: "posted",
            categoryId: "rent",
            accountId: "checking",
            source: "demo",
        },
        {
            id: "demo-5",
            date: exampleDate(18),
            description: "Grocery run",
            merchant: "Whole Foods",
            amountCents: -12476,
            status: "posted",
            categoryId: "groceries",
            accountId: "visa",
            source: "demo",
        },
        {
            id: "demo-6",
            date: exampleDate(15),
            description: "Paycheck",
            amountCents: 385000,
            status: "posted",
            categoryId: "salary",
            accountId: "checking",
            source: "demo",
        },
        {
            id: "demo-7",
            date: exampleDate(12),
            description: "Gas",
            merchant: "Shell",
            amountCents: -4320,
            status: "posted",
            categoryId: "gas",
            accountId: "visa",
            source: "demo",
        },
        {
            id: "demo-8",
            date: exampleDate(8),
            description: "Pharmacy",
            merchant: "CVS",
            amountCents: -2819,
            status: "posted",
            categoryId: "discretionary",
            accountId: "visa",
            source: "demo",
        },
        {
            id: "demo-9",
            date: exampleDate(3),
            description: "Coffee shop",
            merchant: "Juniper Coffee",
            amountCents: -575,
            status: "pending",
            categoryId: "discretionary",
            accountId: "visa",
            source: "demo",
        },
        {
            id: "demo-11",
            date: exampleDate(10),
            description: "Visa card payment",
            amountCents: -50000,
            status: "posted",
            accountId: "checking",
            source: "demo",
            transfer: true,
            transferCounterpart: { transactionId: "demo-12", accountId: "visa" },
        },
        {
            id: "demo-12",
            date: exampleDate(11),
            description: "Payment received",
            amountCents: 50000,
            status: "posted",
            accountId: "visa",
            source: "demo",
            transfer: true,
            transferCounterpart: { transactionId: "demo-11", accountId: "checking" },
        },
        {
            id: "demo-13",
            date: exampleDate(6),
            description: "ATM withdrawal",
            amountCents: -10000,
            status: "posted",
            accountId: "checking",
            source: "demo",
            transfer: true,
        },
        {
            id: "demo-14",
            date: exampleDate(6),
            description: "Cash from ATM",
            amountCents: 10000,
            status: "posted",
            accountId: "wallet",
            source: "demo",
        },
    ];
    return examples.map((example) => ({ ...example, transfer: example.transfer ?? false, ownership: "manual" }));
}

function daysApart(first: string, second: string) {
    return Math.abs(Date.parse(first) - Date.parse(second)) / 86_400_000;
}

function assertCategoryExists(categoryId: string) {
    if (!categories.some((category) => category.id === categoryId)) {
        throw new Error("Category not found.");
    }
}

function checkDetails(details: TransactionDetails) {
    if (!details.description.trim()) {
        throw new Error("Enter a description.");
    }
    if (!Number.isSafeInteger(details.amountCents) || details.amountCents === 0) {
        throw new Error("Enter a valid amount.");
    }
    if (!accounts.some((account) => account.id === details.accountId)) {
        throw new Error("Choose an account.");
    }
    if (details.classification.kind === "category") {
        assertCategoryExists(details.classification.categoryId);
    }
}

const bankOwned =
    "Your bank provides this transaction, so it can't be edited or deleted. You can still choose its category.";

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

export class StubTransactionService implements TransactionService {
    private transactions = makeExamples();

    async listTransactions(filters: TransactionFilters) {
        await pause();
        return this.transactions
            .filter((transaction) => transaction.date.startsWith(filters.month))
            .filter(
                (transaction) =>
                    filters.direction === "all" || directionOf(transaction.amountCents) === filters.direction,
            )
            .filter((transaction) => filters.source === "all" || transaction.source === filters.source)
            .filter((transaction) => matchesCategoryFilter(transaction, filters.category))
            .filter((transaction) => {
                const categoryName = categories.find((category) => category.id === transaction.categoryId)?.name ?? "";
                const accountName = accounts.find((account) => account.id === transaction.accountId)?.name ?? "";
                const searchable =
                    `${transaction.description} ${transaction.merchant ?? ""} ${accountName} ${categoryName}`.toLowerCase();
                return searchable.includes(filters.query.trim().toLowerCase());
            })
            .sort((a, b) => b.date.localeCompare(a.date));
    }

    removeAccountTransactions(accountId: string) {
        this.transactions = this.transactions
            .filter((transaction) => transaction.accountId !== accountId)
            .map((transaction) =>
                transaction.transferCounterpart?.accountId === accountId
                    ? { ...transaction, transferCounterpart: undefined }
                    : transaction,
            );
    }

    async createTransaction(input: TransactionDetails) {
        await pause();
        checkDetails(input);

        const { classification, ...details } = input;
        const transaction = withClassification(
            { ...details, id: crypto.randomUUID(), source: "manual", transfer: false, ownership: "manual" },
            classification,
        );
        this.transactions = [transaction, ...this.transactions];
        return transaction;
    }

    async updateTransaction(transactionId: string, input: TransactionDetails) {
        await pause();
        const current = this.find(transactionId);
        if (isBankOwned(current)) {
            throw new Error(bankOwned);
        }
        checkDetails(input);

        const { classification, ...details } = input;
        const updated = withClassification({ ...current, ...details }, classification);
        const keepLink =
            updated.transfer && updated.amountCents === current.amountCents && updated.accountId === current.accountId;
        if (current.transferCounterpart && !keepLink) {
            this.clearCounterpart(current.transferCounterpart.transactionId);
            updated.transferCounterpart = undefined;
        }
        this.replace(updated);
        return updated;
    }

    async deleteTransaction(transactionId: string) {
        await pause();
        const transaction = this.find(transactionId);
        if (isBankOwned(transaction)) {
            throw new Error(bankOwned);
        }

        if (transaction.transferCounterpart) {
            this.clearCounterpart(transaction.transferCounterpart.transactionId);
        }
        this.transactions = this.transactions.filter((candidate) => candidate.id !== transactionId);
    }

    async classifyTransaction(transactionId: string, classification: TransactionClassification) {
        await pause();
        const transaction = this.find(transactionId);
        if (classification.kind === "category") {
            assertCategoryExists(classification.categoryId);
        }

        const updated = withClassification(transaction, classification);
        if (transaction.transferCounterpart && !updated.transferCounterpart) {
            this.clearCounterpart(transaction.transferCounterpart.transactionId);
        }
        this.replace(updated);
        return updated;
    }

    async listTransferCandidates(transactionId: string) {
        await pause();
        const transaction = this.find(transactionId);
        return this.transactions
            .filter(
                (candidate) =>
                    candidate.accountId !== transaction.accountId &&
                    candidate.amountCents === -transaction.amountCents &&
                    !candidate.transferCounterpart,
            )
            .sort(
                (a, b) =>
                    daysApart(a.date, transaction.date) - daysApart(b.date, transaction.date) ||
                    a.id.localeCompare(b.id),
            )
            .slice(0, transferCandidateLimit);
    }

    async linkTransfer(transactionId: string, counterpartId: string) {
        await pause();
        const transaction = this.find(transactionId);
        const counterpart = this.find(counterpartId);
        if (transaction.accountId === counterpart.accountId) {
            throw new Error("Choose a transaction in another account.");
        }
        if (transaction.amountCents !== -counterpart.amountCents) {
            throw new Error("The other side of a transfer must have the opposite amount.");
        }
        if (transaction.transferCounterpart || counterpart.transferCounterpart) {
            throw new Error("One of these transactions is already linked to another transfer.");
        }

        const link = (from: FinanceTransaction, to: FinanceTransaction): FinanceTransaction => ({
            ...from,
            categoryId: undefined,
            transfer: true,
            transferCounterpart: { transactionId: to.id, accountId: to.accountId },
        });
        const linked = link(transaction, counterpart);
        this.replace(linked);
        this.replace(link(counterpart, transaction));
        return linked;
    }

    async unlinkTransfer(transactionId: string) {
        await pause();
        const transaction = this.find(transactionId);
        if (!transaction.transferCounterpart) {
            throw new Error("This transfer isn't linked to another transaction.");
        }

        this.clearCounterpart(transaction.transferCounterpart.transactionId);
        const unlinked = { ...transaction, transferCounterpart: undefined };
        this.replace(unlinked);
        return unlinked;
    }

    private find(transactionId: string) {
        const transaction = this.transactions.find((candidate) => candidate.id === transactionId);
        if (!transaction) {
            throw new Error("Transaction not found.");
        }
        return transaction;
    }

    private replace(updated: FinanceTransaction) {
        this.transactions = this.transactions.map((transaction) =>
            transaction.id === updated.id ? updated : transaction,
        );
    }

    private clearCounterpart(transactionId: string) {
        this.replace({ ...this.find(transactionId), transferCounterpart: undefined });
    }
}
