import type { ReactNode } from "react";

type PageProps = {
    title: string;
    description?: ReactNode;
    actions?: ReactNode;
    children: ReactNode;
};

export function Page({ title, description, actions, children }: PageProps) {
    return (
        <main className="min-h-screen w-full px-4 py-6 sm:px-6 lg:px-8 lg:py-8">
            <div className="mx-auto max-w-7xl animate-rise-in">
                <header className="mb-8 flex flex-wrap items-end justify-between gap-x-6 gap-y-4">
                    <div className="min-w-0">
                        <h1 className="text-[32px] leading-none font-semibold tracking-[-0.035em] text-fg">{title}</h1>
                        {description && <p className="mt-3 text-sm text-fg-muted">{description}</p>}
                    </div>
                    {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
                </header>

                {children}
            </div>
        </main>
    );
}
