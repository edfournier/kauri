import { createRootRoute, createRoute, createRouter, Navigate } from "@tanstack/react-router";
import type { RouterHistory } from "@tanstack/react-router";
import App from "./App";
import { BudgetPage } from "./features/budget/BudgetPage";
import { SettingsPage } from "./features/settings/SettingsPage";
import { TransactionsPage } from "./features/transactions/TransactionsPage";

const rootRoute = createRootRoute({
    component: App,
    notFoundComponent: () => <Navigate to="/budget" replace />,
});

const indexRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: "/",
    component: () => <Navigate to="/budget" replace />,
});

const budgetRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: "/budget",
    component: BudgetPage,
});

const transactionsRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: "/transactions",
    component: TransactionsPage,
});

const settingsRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: "/settings",
    component: SettingsPage,
});

const routeTree = rootRoute.addChildren([indexRoute, budgetRoute, transactionsRoute, settingsRoute]);

export function createAppRouter(history: RouterHistory) {
    return createRouter({ routeTree, history });
}

declare module "@tanstack/react-router" {
    interface Register {
        router: ReturnType<typeof createAppRouter>;
    }
}
