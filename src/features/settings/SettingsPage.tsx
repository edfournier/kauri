import { Card } from "../../components/ui/Card";
import { LoadError } from "../../components/ui/LoadError";
import { Page } from "../../components/ui/Page";
import { Skeleton } from "../../components/ui/Skeleton";
import { failedLoad } from "../../hooks/failed-load";
import { usePlaidSettings } from "../../hooks/use-plaid";
import { PlaidSettingsSection } from "./PlaidSettingsSection";

export function SettingsPage() {
    const plaidSettings = usePlaidSettings();
    const loadFailure = failedLoad(plaidSettings);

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
                    {loadFailure ? (
                        <LoadError title="Couldn't load your Plaid settings" failure={loadFailure} />
                    ) : plaidSettings.data ? (
                        <PlaidSettingsSection settings={plaidSettings.data} />
                    ) : (
                        <Card aria-label="Loading settings" className="space-y-4 p-6">
                            <Skeleton className="h-4 w-40" />
                            <Skeleton className="h-10 w-full rounded-xl" />
                            <Skeleton className="h-10 w-full rounded-xl" />
                        </Card>
                    )}
                </div>
            </div>
        </Page>
    );
}
