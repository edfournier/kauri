import type { TransactionService } from "../../contexts/ServiceContext";
import type { FinanceTransaction, NewTransaction, SyncResult } from "../../gen/bindings";
import type { TransactionFilters } from "../../domain/transactions";
import { directionOf } from "../../domain/transactions";
import { accounts } from "./accounts";
import { categories } from "./budget";

function exampleDate(day: number): string {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

function makeExamples(): FinanceTransaction[] {
    return [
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
    ];
}

function assertCategoryExists(categoryId: string) {
    if (!categories.some((category) => category.id === categoryId)) {
        throw new Error("Category not found.");
    }
}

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
            .filter((transaction) => filters.categoryId === "all" || transaction.categoryId === filters.categoryId)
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
        this.transactions = this.transactions.filter((transaction) => transaction.accountId !== accountId);
    }

    async listTransactionsForYear(year: number) {
        await pause();
        return this.transactions
            .filter((transaction) => transaction.date.startsWith(`${year}-`))
            .sort((a, b) => b.date.localeCompare(a.date));
    }

    async createTransaction(input: NewTransaction) {
        await pause();
        if (!Number.isSafeInteger(input.amountCents) || input.amountCents === 0) {
            throw new Error("Enter a valid amount.");
        }
        if (!accounts.some((account) => account.id === input.accountId)) {
            throw new Error("Choose an account.");
        }
        if (input.categoryId) {
            assertCategoryExists(input.categoryId);
        }

        const transaction: FinanceTransaction = {
            ...input,
            id: crypto.randomUUID(),
            source: "manual",
        };
        this.transactions = [transaction, ...this.transactions];
        return transaction;
    }

    async updateTransactionCategory(transactionId: string, categoryId?: string) {
        await pause();
        const index = this.transactions.findIndex((transaction) => transaction.id === transactionId);
        if (index < 0) {
            throw new Error("Transaction not found");
        }
        if (categoryId) {
            assertCategoryExists(categoryId);
        }
        const updated = { ...this.transactions[index], categoryId };
        this.transactions = this.transactions.map((transaction, i) => (i === index ? updated : transaction));
        return updated;
    }

    async sync(): Promise<SyncResult> {
        await pause();
        return {
            added: 0,
            message: "No new transactions found",
        };
    }
}
