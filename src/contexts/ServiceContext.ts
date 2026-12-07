import { createContext } from "react";
import type {
    BudgetCategory,
    BudgetCategoryUpdate,
    FinanceTransaction,
    MonthlyPlan,
    NewBudgetCategory,
    NewTransaction,
    PlaidCredentialsInput,
    PlaidLinkToken,
    PlaidSettings,
    SyncResult,
} from "../gen/bindings";
import type { TransactionFilters } from "../domain/transactions";

export interface Services {
    transactions: TransactionService;
    budgets: BudgetService;
    plaid: PlaidService;
}

export interface TransactionService {
    listTransactions(filters: TransactionFilters): Promise<FinanceTransaction[]>;
    listTransactionsForYear(year: number): Promise<FinanceTransaction[]>;
    createTransaction(transaction: NewTransaction): Promise<FinanceTransaction>;
    updateTransactionCategory(transactionId: string, categoryId?: string): Promise<FinanceTransaction>;
    sync(): Promise<SyncResult>;
}

export interface BudgetService {
    listCategories(): Promise<BudgetCategory[]>;
    createCategory(category: NewBudgetCategory): Promise<BudgetCategory>;
    updateCategory(categoryId: string, changes: BudgetCategoryUpdate): Promise<BudgetCategory>;
    deleteCategory(categoryId: string): Promise<void>;
    getMonthlyPlan(month: string): Promise<MonthlyPlan>;
    setPlannedIncome(month: string, amountCents: number): Promise<void>;
    setCategoryPlan(month: string, categoryId: string, amountCents: number): Promise<void>;
}

export interface PlaidService {
    getSettings(): Promise<PlaidSettings>;
    saveCredentials(credentials: PlaidCredentialsInput): Promise<PlaidSettings>;
    clearCredentials(): Promise<void>;
    createLinkToken(): Promise<PlaidLinkToken>;
}

export const ServiceContext = createContext<Services | null>(null);
