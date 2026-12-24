import { toast } from "./toast.js";

export const { invoke } = window.__TAURI__.core;
export const { listen } = window.__TAURI__.event;

export async function call(command, args) {
  try {
    return await invoke(command, args);
  } catch (error) {
    toast(String(error), { error: true });
    throw error;
  }
}

export function bindErrorLog() {
  for (const type of ["error", "unhandledrejection"]) {
    window.addEventListener(type, (event) => {
      const error = event.reason ?? event.error;
      if (error) invoke("log_error", { message: `${error.message ?? error}\n${error.stack ?? ""}`.trim() }).catch(() => {});
    });
  }
}
