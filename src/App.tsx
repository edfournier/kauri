import { useState } from "react";
import { CalendarDays, ReceiptText } from "lucide-react";
import { Brand } from "./components/ui/Brand";
import { BudgetPage } from "./features/budgets/BudgetPage";
import { TransactionsPage } from "./features/transactions/TransactionsPage";

function App() {
    const [activePage, setActivePage] = useState<"transactions" | "budget">("budget");

    return (
        <div className="flex min-h-screen">
            <aside className="sticky top-0 flex h-screen w-16 shrink-0 flex-col border-r border-stone-200 bg-[#fffefa] px-2 py-4 md:w-56 md:px-4 md:py-6">
                <div className="hidden md:block">
                    <Brand />
                </div>
                <div className="mx-auto flex size-10 items-center justify-center rounded-xl bg-emerald-950 font-serif text-xl text-emerald-50 md:hidden">
                    k
                </div>
                <nav aria-label="Main navigation" className="mt-8 flex flex-col gap-2">
                    {(["budget", "transactions"] as const).map((page) => (
                        <button
                            key={page}
                            type="button"
                            aria-current={activePage === page ? "page" : undefined}
                            aria-label={page === "budget" ? "Budget" : "Transactions"}
                            onClick={() => setActivePage(page)}
                            title={page === "budget" ? "Budget" : "Transactions"}
                            className={`flex items-center justify-center gap-3 rounded-xl px-2 py-2.5 text-sm font-medium transition md:justify-start md:px-3 ${activePage === page ? "bg-emerald-950 text-white" : "text-stone-600 hover:bg-stone-100"}`}
                        >
                            {page === "budget" ? (
                                <CalendarDays aria-hidden="true" className="size-5 shrink-0" />
                            ) : (
                                <ReceiptText aria-hidden="true" className="size-5 shrink-0" />
                            )}
                            <span className="hidden md:inline">{page === "budget" ? "Budget" : "Transactions"}</span>
                        </button>
                    ))}
                </nav>
            </aside>
            <div className="min-w-0 flex-1">
                {activePage === "transactions" ? <TransactionsPage /> : <BudgetPage />}
            </div>
        </div>
    );
}

export default App;
