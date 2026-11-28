import { createContext, useContext } from "react";
import type { ReactNode } from "react";
import type {
    FinanceTransaction,
    NewTransaction,
    TransactionCategory,
    TransactionFilters,
} from "../domain/transactions";

export interface Services {
    transactions: TransactionService;
}

export type PlaidSyncResult = {
    added: number;
    message: string;
};

export interface TransactionService {
    listTransactions(filters: TransactionFilters): Promise<FinanceTransaction[]>;
    listCategories(): Promise<TransactionCategory[]>;
    createTransaction(transaction: NewTransaction): Promise<FinanceTransaction>;
    updateTransactionCategory(transactionId: string, categoryId?: string): Promise<FinanceTransaction>;
    syncCreditCards(): Promise<PlaidSyncResult>;
}

const ServiceContext = createContext<Services | null>(null);

type ServiceProviderProps = {
    services: Services;
    children: ReactNode;
};

export function ServiceProvider({ services, children }: ServiceProviderProps) {
    return <ServiceContext.Provider value={services}>{children}</ServiceContext.Provider>;
}

export function useServices(): Services {
    const services = useContext(ServiceContext);
    if (!services) {
        throw new Error("ServiceProvider is missing.");
    }
    return services;
}
