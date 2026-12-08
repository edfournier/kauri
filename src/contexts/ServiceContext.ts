import { createContext } from "react";
import type {
    BankConnection,
    BankDisconnection,
    BudgetCategory,
    BudgetCategoryUpdate,
    FinanceTransaction,
    MonthlyPlan,
    NewBudgetCategory,
    NewTransaction,
    PlaidCredentialsInput,
    PlaidLinkSuccess,
    PlaidLinkToken,
    PlaidSettings,
    SyncResult,
} from "../gen/bindings";
import type { TransactionFilters } from "../domain/transactions";

export interface Services {
    transactions: TransactionService;
    budgets: BudgetService;
    plaid: PlaidService;
    banks: BankService;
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
}

export interface BankService {
    listConnections(): Promise<BankConnection[]>;
    createLinkToken(): Promise<PlaidLinkToken>;
    connectBank(link: PlaidLinkSuccess): Promise<BankConnection>;
    disconnectBank(id: string): Promise<BankDisconnection>;
}

export const ServiceContext = createContext<Services | null>(null);
