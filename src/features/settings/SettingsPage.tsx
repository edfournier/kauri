import { useState } from "react";
import { Toast } from "../../components/ui/Toast";
import { usePlaidSettings } from "../../hooks/use-plaid";
import { PlaidSettingsSection } from "./PlaidSettingsSection";

export function SettingsPage() {
    const [toast, setToast] = useState("");

    const plaidSettings = usePlaidSettings();

    return (
        <main className="min-h-screen w-full px-3 py-5 text-stone-900 sm:px-5 lg:px-6 lg:py-8">
            <header className="mb-6">
                <h1 className="mt-1 text-3xl font-semibold tracking-tight">Settings</h1>
            </header>

            <div className="max-w-3xl">
                {plaidSettings.error ? (
                    <div
                        role="alert"
                        className="rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-900"
                    >
                        {plaidSettings.error.message}
                    </div>
                ) : plaidSettings.data ? (
                    <PlaidSettingsSection settings={plaidSettings.data} onNotice={setToast} />
                ) : (
                    <div className="rounded-2xl border border-stone-200 bg-white px-6 py-16 text-center text-sm text-stone-500">
                        Loading settings…
                    </div>
                )}
            </div>

            {toast && <Toast message={toast} onClose={() => setToast("")} />}
        </main>
    );
}
