import { Link, Outlet } from "@tanstack/react-router";
import type { LinkProps } from "@tanstack/react-router";
import type { LucideIcon } from "lucide-react";
import { CalendarDays, Landmark, ReceiptText, Settings } from "lucide-react";
import { Brand } from "./components/ui/Brand";

type NavItem = {
    to: LinkProps["to"];
    label: string;
    icon: LucideIcon;
};

const mainLinks: NavItem[] = [
    { to: "/budget", label: "Budget", icon: CalendarDays },
    { to: "/transactions", label: "Transactions", icon: ReceiptText },
    { to: "/accounts", label: "Accounts", icon: Landmark },
];

const settingsLink: NavItem = { to: "/settings", label: "Settings", icon: Settings };

const linkClassName =
    "flex items-center justify-center gap-3 rounded-xl px-2 py-2.5 text-sm font-medium transition md:justify-start md:px-3";

function NavLink({ to, label, icon: Icon }: NavItem) {
    return (
        <Link
            to={to}
            aria-label={label}
            title={label}
            className={linkClassName}
            activeProps={{ className: "bg-emerald-950 text-white" }}
            inactiveProps={{ className: "text-stone-600 hover:bg-stone-100" }}
        >
            <Icon aria-hidden="true" className="size-5 shrink-0" />
            <span className="hidden md:inline">{label}</span>
        </Link>
    );
}

function App() {
    return (
        <div className="flex min-h-screen">
            <aside className="sticky top-0 flex h-screen w-16 shrink-0 flex-col border-r border-stone-200 bg-[#fffefa] px-2 py-4 md:w-56 md:px-4 md:py-6">
                <div className="hidden md:block">
                    <Brand />
                </div>
                <div className="mx-auto flex size-10 items-center justify-center rounded-xl bg-emerald-950 font-serif text-xl text-emerald-50 md:hidden">
                    k
                </div>
                <nav aria-label="Main navigation" className="mt-8 flex flex-1 flex-col gap-2">
                    {mainLinks.map((item) => (
                        <NavLink key={item.label} {...item} />
                    ))}
                    <div className="mt-auto flex flex-col">
                        <NavLink {...settingsLink} />
                    </div>
                </nav>
            </aside>
            <div className="min-w-0 flex-1">
                <Outlet />
            </div>
        </div>
    );
}

export default App;
