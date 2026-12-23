import React from "react";
import ReactDOM from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import { QueryClientProvider } from "@tanstack/react-query";
import { createBrowserHistory, createHashHistory, RouterProvider } from "@tanstack/react-router";
import { createQueryClient } from "./query-client";
import { createAppRouter } from "./router";
import { StubAccountService } from "./services/stub/accounts";
import { StubBankService } from "./services/stub/banks";
import { StubBudgetService } from "./services/stub/budget";
import { StubSettingsService } from "./services/stub/settings";
import { StubTransactionService } from "./services/stub/transactions";
import { TauriAccountService } from "./services/tauri/accounts";
import { TauriBankService } from "./services/tauri/banks";
import { TauriBudgetService } from "./services/tauri/budget";
import { TauriSettingsService } from "./services/tauri/settings";
import { TauriTransactionService } from "./services/tauri/transactions";
import { ServiceProvider } from "./contexts/ServiceProvider";
import type { Services } from "./contexts/ServiceContext";
import "./globals.css";

const queryClient = createQueryClient();

function stubServices(): Services {
    const settings = new StubSettingsService();
    const transactions = new StubTransactionService();
    const banks = new StubBankService(settings);

    return {
        accounts: new StubAccountService((accountId) => {
            transactions.removeAccountTransactions(accountId);
            banks.unlinkAccount(accountId);
        }),
        transactions,
        budgets: new StubBudgetService(),
        settings,
        banks,
    };
}

const services: Services = isTauri()
    ? {
          accounts: new TauriAccountService(),
          transactions: new TauriTransactionService(),
          budgets: new TauriBudgetService(),
          settings: new TauriSettingsService(),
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
