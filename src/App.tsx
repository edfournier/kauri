import { Link, Outlet } from "@tanstack/react-router";
import type { LinkProps } from "@tanstack/react-router";
import type { LucideIcon } from "lucide-react";
import { ArrowLeftRight, Landmark, PieChart, Settings } from "lucide-react";
import { Brand } from "./components/ui/Brand";
import { Toaster } from "./components/ui/Toast";

type NavItem = {
    to: LinkProps["to"];
    label: string;
    icon: LucideIcon;
};

const mainLinks: NavItem[] = [
    { to: "/budget", label: "Budget", icon: PieChart },
    { to: "/transactions", label: "Transactions", icon: ArrowLeftRight },
    { to: "/accounts", label: "Accounts", icon: Landmark },
];

const settingsLink: NavItem = { to: "/settings", label: "Settings", icon: Settings };

const linkClassName =
    "group flex h-10 items-center justify-center gap-3 rounded-lg px-2 text-sm font-medium transition md:justify-start md:px-3";

function NavLink({ to, label, icon: Icon }: NavItem) {
    return (
        <Link
            to={to}
            aria-label={label}
            title={label}
            className={linkClassName}
            activeProps={{ className: "bg-accent text-on-accent shadow-sm" }}
            inactiveProps={{ className: "text-fg-muted hover:bg-tint/5 hover:text-fg" }}
        >
            {({ isActive }) => (
                <>
                    <Icon
                        aria-hidden="true"
                        className={`size-4.25 shrink-0 transition ${isActive ? "text-on-accent" : "text-fg-subtle group-hover:text-fg-muted"}`}
                    />
                    <span className="hidden md:inline">{label}</span>
                </>
            )}
        </Link>
    );
}

function App() {
    return (
        <div className="flex min-h-screen">
            <aside className="sticky top-0 flex h-screen w-16 shrink-0 flex-col border-r border-line bg-surface px-2 py-5 md:w-60 md:px-4 md:py-6">
                <div className="flex justify-center md:justify-start md:px-2">
                    <span className="hidden md:block">
                        <Brand />
                    </span>
                    <span className="md:hidden">
                        <Brand compact />
                    </span>
                </div>

                <nav aria-label="Main navigation" className="mt-10 flex flex-1 flex-col">
                    <div className="eyebrow mb-2 hidden px-3 md:block">Menu</div>
                    <div className="flex flex-col gap-0.5">
                        {mainLinks.map((item) => (
                            <NavLink key={item.label} {...item} />
                        ))}
                    </div>
                    <div className="mt-auto flex flex-col border-t border-line pt-4">
                        <NavLink {...settingsLink} />
                    </div>
                </nav>
            </aside>

            <div className="min-w-0 flex-1">
                <Outlet />
            </div>

            <Toaster />
        </div>
    );
}

export default App;
