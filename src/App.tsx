import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

function App() {
    const [greeting, setGreeting] = useState("Ready when you are.");
    const [loading, setLoading] = useState(false);

    async function sayHello() {
        setLoading(true);
        try {
            setGreeting(await invoke<string>("greet", { name: "there" }));
        } catch {
            setGreeting("Open Kauri in its desktop window to greet from Rust.");
        } finally {
            setLoading(false);
        }
    }

    return (
        <main className="flex min-h-screen items-center justify-center px-6 py-16">
            <section className="w-full max-w-xl rounded-3xl border border-stone-200/80 bg-white/80 p-8 shadow-[0_24px_80px_-48px_rgba(41,37,36,0.3)] sm:p-12">
                <div className="mb-12 flex items-center gap-3">
                    <div className="flex size-10 items-center justify-center rounded-xl bg-emerald-950 text-lg font-semibold text-emerald-50">
                        k
                    </div>
                    <span className="text-sm font-semibold tracking-[0.18em] text-stone-700 uppercase">
                        Kauri
                    </span>
                </div>
                <p className="mb-3 text-sm font-medium tracking-wide text-emerald-800">
                    A clearer view of your money
                </p>
                <h1 className="text-4xl leading-tight font-semibold tracking-tight text-stone-900 sm:text-5xl">
                    A fresh start,{" "}
                    <span className="font-serif font-normal text-emerald-800 italic">
                        rooted
                    </span>{" "}
                    in you.
                </h1>
                <p className="mt-5 max-w-md leading-7 text-stone-600">
                    Your personal finance space is taking shape. This is the
                    first small step.
                </p>
                <div className="mt-10 flex flex-wrap items-center gap-4">
                    <button
                        onClick={sayHello}
                        disabled={loading}
                        className="rounded-full bg-emerald-950 px-6 py-3 text-sm font-medium text-white transition hover:bg-emerald-800 disabled:opacity-60"
                    >
                        {loading ? "One moment…" : "Say hello"}
                    </button>
                    <p aria-live="polite" className="text-sm text-stone-500">
                        {greeting}
                    </p>
                </div>
                <div className="mt-12 border-t border-stone-200 pt-5 text-xs tracking-wide text-stone-400">
                    LOCAL FIRST · BUILT TO GROW
                </div>
            </section>
        </main>
    );
}

export default App;
