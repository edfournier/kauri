import React from "react";
import ReactDOM from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createBrowserHistory, createHashHistory, RouterProvider } from "@tanstack/react-router";
import { createAppRouter } from "./router";
import { StubAccountService } from "./services/stub/accounts";
import { StubBankService } from "./services/stub/banks";
import { StubBudgetService } from "./services/stub/budget";
import { StubPlaidSettingsService } from "./services/stub/plaid";
import { StubTransactionService } from "./services/stub/transactions";
import { TauriAccountService } from "./services/tauri/accounts";
import { TauriBankService } from "./services/tauri/banks";
import { TauriBudgetService } from "./services/tauri/budget";
import { TauriPlaidSettingsService } from "./services/tauri/plaid";
import { TauriTransactionService } from "./services/tauri/transactions";
import { ServiceProvider } from "./contexts/ServiceProvider";
import type { Services } from "./contexts/ServiceContext";
import "./globals.css";

const queryClient = new QueryClient({
    defaultOptions: {
        queries: {
            staleTime: 30_000,
            retry: 1,
            refetchOnWindowFocus: false,
        },
        mutations: {
            retry: 0,
        },
    },
});

function stubServices(): Services {
    const plaidSettings = new StubPlaidSettingsService();
    const transactions = new StubTransactionService();
    const banks = new StubBankService(plaidSettings);

    return {
        accounts: new StubAccountService((accountId) => {
            transactions.removeAccountTransactions(accountId);
            banks.unlinkAccount(accountId);
        }),
        transactions,
        budgets: new StubBudgetService(),
        plaidSettings,
        banks,
    };
}

const services: Services = isTauri()
    ? {
          accounts: new TauriAccountService(),
          transactions: new TauriTransactionService(),
          budgets: new TauriBudgetService(),
          plaidSettings: new TauriPlaidSettingsService(),
          banks: new TauriBankService(),
      }
    : stubServices();

const router = createAppRouter(isTauri() ? createHashHistory() : createBrowserHistory());

ReactDOM.createRoot(document.getElementById("root")!).render(
    <React.StrictMode>
        <QueryClientProvider client={queryClient}>
            <ServiceProvider services={services}>
                <RouterProvider router={router} />
            </ServiceProvider>
        </QueryClientProvider>
    </React.StrictMode>,
);
