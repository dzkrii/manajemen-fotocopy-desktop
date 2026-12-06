import { api } from "$lib/api";
import type { Settings } from "$lib/types";

const DEFAULT_SETTINGS: Settings = {
  storeName: "Toko Fotocopy",
  storeAddress: "",
  storePhone: "",
};

class SettingsStore {
  settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  loaded = $state(false);

  async load(): Promise<Settings> {
    try {
      const next = await api.settingsGet();
      this.settings = next;
      this.loaded = true;
      return next;
    } catch {
      return this.settings;
    }
  }

  async refresh(): Promise<Settings> {
    const next = await api.settingsGet();
    this.settings = next;
    this.loaded = true;
    return next;
  }

  set(next: Settings) {
    this.settings = next;
    this.loaded = true;
  }
}

export const settingsStore = new SettingsStore();
