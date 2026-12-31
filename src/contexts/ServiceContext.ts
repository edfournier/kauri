import { createContext } from "react";
import type {
    Account,
    AccountDetails,
    BankAccountChanges,
    BankConnection,
    BankDisconnection,
    BankSignInStatus,
    BankProviderKind,
    BankSyncResult,
    BudgetCategory,
    BudgetCategoryUpdate,
    FinanceTransaction,
    MonthlyPlan,
    NewBudgetCategory,
    Setting,
    SettingChange,
    TransactionClassification,
    TransactionDetails,
} from "../gen/bindings";
import type { TransactionFilters } from "../domain/transactions";

export interface Services {
    accounts: AccountService;
    transactions: TransactionService;
    budgets: BudgetService;
    settings: SettingsService;
    banks: BankService;
}

export interface AccountService {
    listAccounts(): Promise<Account[]>;
    createAccount(account: AccountDetails): Promise<Account>;
    updateAccount(accountId: string, changes: AccountDetails): Promise<Account>;
    deleteAccount(accountId: string): Promise<void>;
}

export interface TransactionService {
    listTransactions(filters: TransactionFilters): Promise<FinanceTransaction[]>;
    createTransaction(transaction: TransactionDetails): Promise<FinanceTransaction>;
    updateTransaction(transactionId: string, details: TransactionDetails): Promise<FinanceTransaction>;
    deleteTransaction(transactionId: string): Promise<void>;
    classifyTransaction(transactionId: string, classification: TransactionClassification): Promise<FinanceTransaction>;
    listTransferCandidates(transactionId: string): Promise<FinanceTransaction[]>;
    linkTransfer(transactionId: string, counterpartId: string): Promise<FinanceTransaction>;
    unlinkTransfer(transactionId: string): Promise<FinanceTransaction>;
}

export interface BudgetService {
    listCategories(): Promise<BudgetCategory[]>;
    createCategory(category: NewBudgetCategory): Promise<BudgetCategory>;
    updateCategory(categoryId: string, changes: BudgetCategoryUpdate): Promise<BudgetCategory>;
    deleteCategory(categoryId: string): Promise<void>;
    getMonthlyPlan(month: string): Promise<MonthlyPlan>;
    setCategoryPlan(month: string, categoryId: string, amountCents: number): Promise<void>;
    getLatestPlannedMonth(before: string): Promise<string | null>;
    copyMonthlyPlan(fromMonth: string, toMonth: string): Promise<MonthlyPlan>;
}

export interface SettingsService {
    getSettings(): Promise<Setting[]>;
    updateSettings(changes: SettingChange[]): Promise<Setting[]>;
}

export interface BankService {
    listConnections(): Promise<BankConnection[]>;
    startSignIn(provider: BankProviderKind): Promise<string>;
    startRepair(connectionId: string): Promise<string>;
    openSignIn(signInId: string): Promise<void>;
    checkSignIn(signInId: string): Promise<BankSignInStatus>;
    cancelSignIn(signInId: string): Promise<BankSignInStatus>;
    loadBankAccounts(connectionId: string): Promise<BankConnection>;
    updateBankAccounts(connectionId: string, changes: BankAccountChanges): Promise<Account[]>;
    syncBanks(): Promise<BankSyncResult>;
    disconnectBank(id: string): Promise<BankDisconnection>;
}

export const ServiceContext = createContext<Services | null>(null);
