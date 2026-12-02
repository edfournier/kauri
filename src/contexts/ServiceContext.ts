import { createContext } from "react";
import type { BudgetCategory, BudgetCategoryUpdate, MonthlyPlan, NewBudgetCategory } from "../domain/budgets";
import type { FinanceTransaction, NewTransaction, TransactionFilters } from "../domain/transactions";

export interface Services {
    transactions: TransactionService;
    budgets: BudgetService;
}

export type SyncResult = {
    added: number;
    message: string;
};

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

export const ServiceContext = createContext<Services | null>(null);
