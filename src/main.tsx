import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import App from "./App";
import { StubTransactionService } from "./services/stub/transaction-service";
import { StubBudgetService } from "./services/stub/budget-service";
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

const services = {
    transactions: new StubTransactionService(),
    budgets: new StubBudgetService(),
} satisfies Services;

ReactDOM.createRoot(document.getElementById("root")!).render(
    <React.StrictMode>
        <QueryClientProvider client={queryClient}>
            <ServiceProvider services={services}>
                <App />
            </ServiceProvider>
        </QueryClientProvider>
    </React.StrictMode>,
);
