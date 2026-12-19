import { useState } from "react";
import { Alert } from "../../components/ui/Alert";
import { Card } from "../../components/ui/Card";
import { Page } from "../../components/ui/Page";
import { Skeleton } from "../../components/ui/Skeleton";
import { Toast } from "../../components/ui/Toast";
import { usePlaidSettings } from "../../hooks/use-plaid";
import { PlaidSettingsSection } from "./PlaidSettingsSection";

export function SettingsPage() {
    const [toast, setToast] = useState("");

    const plaidSettings = usePlaidSettings();

    return (
        <Page title="Settings">
            <div className="grid gap-x-10 gap-y-5 border-t border-line pt-8 lg:grid-cols-[16rem_minmax(0,1fr)]">
                <div>
                    <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-fg">Bank connections</h2>
                    <p className="mt-2 text-sm leading-6 text-fg-muted">
                        Kauri uses Plaid to import transactions from your banks.
                    </p>
                </div>

                <div className="max-w-2xl">
                    {plaidSettings.error ? (
                        <Alert>{plaidSettings.error.message}</Alert>
                    ) : plaidSettings.data ? (
                        <PlaidSettingsSection settings={plaidSettings.data} onNotice={setToast} />
                    ) : (
                        <Card aria-label="Loading settings" className="space-y-4 p-6">
                            <Skeleton className="h-4 w-40" />
                            <Skeleton className="h-10 w-full rounded-xl" />
                            <Skeleton className="h-10 w-full rounded-xl" />
                        </Card>
                    )}
                </div>
            </div>

            {toast && <Toast message={toast} onClose={() => setToast("")} />}
        </Page>
    );
}
