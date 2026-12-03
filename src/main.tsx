import React from "react";
import ReactDOM from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import App from "./App";
import { StubBudgetService } from "./services/stub/budget";
import { StubTransactionService } from "./services/stub/transactions";
import { TauriBudgetService } from "./services/tauri/budget";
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

const services: Services = isTauri()
    ? { transactions: new TauriTransactionService(), budgets: new TauriBudgetService() }
    : { transactions: new StubTransactionService(), budgets: new StubBudgetService() };

ReactDOM.createRoot(document.getElementById("root")!).render(
    <React.StrictMode>
        <QueryClientProvider client={queryClient}>
            <ServiceProvider services={services}>
                <App />
            </ServiceProvider>
        </QueryClientProvider>
    </React.StrictMode>,
);
