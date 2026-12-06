import { mockApi } from "$lib/api/mock";
import { tauriApi } from "$lib/api/tauri";
import type { Api } from "$lib/api/types";

function detectTauri(): boolean {
  if (typeof window === "undefined") return false;
  return "__TAURI_INTERNALS__" in window || "__TAURI__" in window;
}

export const api: Api = detectTauri() ? tauriApi : mockApi;
