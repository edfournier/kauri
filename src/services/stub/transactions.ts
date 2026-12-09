import type { TransactionService } from "../../contexts/ServiceContext";
import type { FinanceTransaction, NewTransaction, SyncResult, TransactionKind } from "../../gen/bindings";
import type { TransactionFilters } from "../../domain/transactions";
import { categoryKindFor } from "../../domain/transactions";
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
            amountCents: 8642,
            kind: "expense",
            status: "posted",
            categoryId: "groceries",
            accountLabel: "Example account",
            source: "demo",
        },
        {
            id: "demo-2",
            date: exampleDate(25),
            description: "Electric utility",
            merchant: "National Grid",
            amountCents: 12840,
            kind: "expense",
            status: "posted",
            categoryId: "utilities",
            accountLabel: "Manual",
            source: "demo",
        },
        {
            id: "demo-3",
            date: exampleDate(23),
            description: "Dinner with friends",
            merchant: "The Corner Table",
            amountCents: 6840,
            kind: "expense",
            status: "posted",
            categoryId: "discretionary",
            accountLabel: "Example account",
            source: "demo",
        },
        {
            id: "demo-4",
            date: exampleDate(20),
            description: "Monthly rent",
            amountCents: 175000,
            kind: "expense",
            status: "posted",
            categoryId: "rent",
            accountLabel: "Manual",
            source: "demo",
        },
        {
            id: "demo-5",
            date: exampleDate(18),
            description: "Grocery run",
            merchant: "Whole Foods",
            amountCents: 12476,
            kind: "expense",
            status: "posted",
            categoryId: "groceries",
            accountLabel: "Example account",
            source: "demo",
        },
        {
            id: "demo-6",
            date: exampleDate(15),
            description: "Paycheck",
            amountCents: 385000,
            kind: "income",
            status: "posted",
            categoryId: "salary",
            accountLabel: "Manual income",
            source: "demo",
        },
        {
            id: "demo-7",
            date: exampleDate(12),
            description: "Gas",
            merchant: "Shell",
            amountCents: 4320,
            kind: "expense",
            status: "posted",
            categoryId: "gas",
            accountLabel: "Example account",
            source: "demo",
        },
        {
            id: "demo-8",
            date: exampleDate(8),
            description: "Pharmacy",
            merchant: "CVS",
            amountCents: 2819,
            kind: "expense",
            status: "posted",
            categoryId: "discretionary",
            accountLabel: "Example account",
            source: "demo",
        },
        {
            id: "demo-9",
            date: exampleDate(3),
            description: "Coffee shop",
            merchant: "Juniper Coffee",
            amountCents: 575,
            kind: "expense",
            status: "pending",
            categoryId: "discretionary",
            accountLabel: "Example account",
            source: "demo",
        },
    ];
}

function assertCategoryFits(kind: TransactionKind, categoryId: string) {
    const category = categories.find((item) => item.id === categoryId);
    if (!category) {
        throw new Error("Category not found.");
    }
    if (category.kind !== categoryKindFor(kind)) {
        throw new Error(
            category.kind === "income"
                ? "Expenses and refunds need an expense category."
                : "Income needs an income category.",
        );
    }
}

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

export class StubTransactionService implements TransactionService {
    private transactions = makeExamples();

    async listTransactions(filters: TransactionFilters) {
        await pause();
        return this.transactions
            .filter((transaction) => transaction.date.startsWith(filters.month))
            .filter((transaction) => filters.kind === "all" || transaction.kind === filters.kind)
            .filter((transaction) => filters.source === "all" || transaction.source === filters.source)
            .filter((transaction) => filters.categoryId === "all" || transaction.categoryId === filters.categoryId)
            .filter((transaction) => {
                const categoryName = categories.find((category) => category.id === transaction.categoryId)?.name ?? "";
                const searchable =
                    `${transaction.description} ${transaction.merchant ?? ""} ${transaction.accountLabel} ${categoryName}`.toLowerCase();
                return searchable.includes(filters.query.trim().toLowerCase());
            })
            .sort((a, b) => b.date.localeCompare(a.date));
    }

    async listTransactionsForYear(year: number) {
        await pause();
        return this.transactions
            .filter((transaction) => transaction.date.startsWith(`${year}-`))
            .sort((a, b) => b.date.localeCompare(a.date));
    }

    async createTransaction(input: NewTransaction) {
        await pause();
        if (input.categoryId) {
            assertCategoryFits(input.kind, input.categoryId);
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
            assertCategoryFits(this.transactions[index].kind, categoryId);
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
