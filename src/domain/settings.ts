import type { PlaidEnvironment, Setting, SettingId } from "../gen/bindings";

export const plaidEnvironments: { value: PlaidEnvironment; label: string }[] = [
    { value: "sandbox", label: "Sandbox" },
    { value: "production", label: "Production" },
];

export const plaidSettingIds: SettingId[] = [
    "plaidEnvironment",
    "plaidClientId",
    "plaidSandboxSecret",
    "plaidProductionSecret",
];

export function findSetting(settings: Setting[], id: SettingId) {
    return settings.find((setting) => setting.id === id);
}

export function settingValue(settings: Setting[], id: SettingId) {
    const state = findSetting(settings, id)?.state;
    return state?.kind === "set" ? (state.value ?? undefined) : undefined;
}

export function isSettingSet(settings: Setting[], id: SettingId) {
    return findSetting(settings, id)?.state.kind === "set";
}

export function plaidSecretId(environment: PlaidEnvironment): SettingId {
    return environment === "sandbox" ? "plaidSandboxSecret" : "plaidProductionSecret";
}

export function plaidEnvironmentLabel(environment: PlaidEnvironment) {
    return environment === "sandbox" ? "Sandbox" : "Production";
}

export function plaidEnvironment(settings: Setting[]): PlaidEnvironment | undefined {
    const value = settingValue(settings, "plaidEnvironment");
    return plaidEnvironments.find((environment) => environment.value === value)?.value;
}

export function plaidConfigured(settings: Setting[]) {
    const environment = plaidEnvironment(settings);
    return (
        environment !== undefined &&
        isSettingSet(settings, "plaidClientId") &&
        isSettingSet(settings, plaidSecretId(environment))
    );
}
