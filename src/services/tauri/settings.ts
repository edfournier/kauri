import type { SettingsService } from "../../contexts/ServiceContext";
import type { SettingChange } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriSettingsService implements SettingsService {
    getSettings() {
        return call(commands.getSettings());
    }

    updateSettings(changes: SettingChange[]) {
        return call(commands.updateSettings(changes));
    }
}
