import type { SettingsService } from "../../contexts/ServiceContext";
import type { PlaidEnvironment, Setting, SettingChange, SettingId } from "../../gen/bindings";
import {
    plaidConfigured,
    plaidEnvironment,
    plaidEnvironmentLabel,
    plaidEnvironments,
    plaidSecretId,
} from "../../domain/settings";

const pause = () => new Promise((resolve) => setTimeout(resolve, 120));

const settingIds: SettingId[] = ["plaidEnvironment", "plaidClientId", "plaidSandboxSecret", "plaidProductionSecret"];

const secretIds = new Set<SettingId>(["plaidSandboxSecret", "plaidProductionSecret"]);

export class StubSettingsService implements SettingsService {
    private values = new Map<SettingId, string>();

    async getSettings(): Promise<Setting[]> {
        await pause();
        return this.snapshot();
    }

    async updateSettings(changes: SettingChange[]): Promise<Setting[]> {
        await pause();

        const ids = new Set(changes.map((change) => change.id));
        if (ids.size !== changes.length) {
            throw new Error("Each setting can only be changed once per save.");
        }

        const proposed = new Map(this.values);
        for (const change of changes) {
            const value = change.value?.trim();
            if (value === "") {
                throw new Error("Enter a value.");
            }
            if (value === undefined) {
                proposed.delete(change.id);
            } else {
                proposed.set(change.id, value);
            }
        }

        const environment = proposed.get("plaidEnvironment") as PlaidEnvironment | undefined;
        if (environment && !plaidEnvironments.some((option) => option.value === environment)) {
            throw new Error("Choose Sandbox or Production.");
        }
        const switched = ids.has("plaidEnvironment") && environment !== this.values.get("plaidEnvironment");
        if (
            environment &&
            switched &&
            !(ids.has(plaidSecretId(environment)) && proposed.has(plaidSecretId(environment)))
        ) {
            const label = plaidEnvironmentLabel(environment);
            throw new Error(`Enter your Plaid ${label} secret to use ${label}.`);
        }

        this.values = proposed;
        return this.snapshot();
    }

    environment(): PlaidEnvironment | undefined {
        const settings = this.snapshot();
        return plaidConfigured(settings) ? plaidEnvironment(settings) : undefined;
    }

    private snapshot(): Setting[] {
        return settingIds.map((id) => {
            const value = this.values.get(id);
            const secret = secretIds.has(id);
            return {
                id,
                secret,
                state: value === undefined ? { kind: "unset" } : { kind: "set", value: secret ? undefined : value },
            };
        });
    }
}
