import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { SettingChange } from "../gen/bindings";
import { useServices } from "./use-services";

export const settingKeys = {
    all: ["settings"] as const,
};

export function useSettings() {
    const { settings } = useServices();
    return useQuery({
        queryKey: settingKeys.all,
        queryFn: () => settings.getSettings(),
    });
}

export function useSettingMutations() {
    const { settings } = useServices();

    const queryClient = useQueryClient();

    const update = useMutation({
        mutationFn: (changes: SettingChange[]) => settings.updateSettings(changes),
        onSuccess: (updated) => queryClient.setQueryData(settingKeys.all, updated),
    });

    return { update };
}
