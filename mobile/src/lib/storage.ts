export interface KeyValueStore {
  getItem(key: string): Promise<string | null>;
  setItem(key: string, value: string): Promise<void>;
  deleteItem(key: string): Promise<void>;
}

const WEB_PREFIX = "eigna_bots_vault_v1:";

/**
 * In-memory KeyValueStore for deterministic unit tests.
 */
export class MemoryStore implements KeyValueStore {
  private readonly data = new Map<string, string>();

  async getItem(key: string): Promise<string | null> {
    return this.data.get(key) ?? null;
  }

  async setItem(key: string, value: string): Promise<void> {
    this.data.set(key, value);
  }

  async deleteItem(key: string): Promise<void> {
    this.data.delete(key);
  }

  snapshot(): Record<string, string> {
    return Object.fromEntries(this.data.entries());
  }
}

function isBrowserRuntime(): boolean {
  return typeof window !== "undefined" && typeof document !== "undefined";
}

/**
 * Cross-platform secure storage adapter:
 * - iOS / Android: `expo-secure-store` (Keychain / Android Keystore)
 * - Web preview: localStorage under a dedicated namespace (ponytail: upgrade to IndexedDB WebCrypto non-extractable key if web ships beyond preview)
 */
export function createSecureStorage(): KeyValueStore {
  if (isBrowserRuntime()) {
    return {
      async getItem(key: string): Promise<string | null> {
        try {
          if (typeof globalThis.localStorage === "undefined") return null;
          return globalThis.localStorage.getItem(`${WEB_PREFIX}${key}`);
        } catch {
          return null;
        }
      },
      async setItem(key: string, value: string): Promise<void> {
        try {
          if (typeof globalThis.localStorage === "undefined") return;
          globalThis.localStorage.setItem(`${WEB_PREFIX}${key}`, value);
        } catch {
          // Ignore quota/private-mode storage failures gracefully.
        }
      },
      async deleteItem(key: string): Promise<void> {
        try {
          if (typeof globalThis.localStorage === "undefined") return;
          globalThis.localStorage.removeItem(`${WEB_PREFIX}${key}`);
        } catch {
          // Ignore storage failures gracefully.
        }
      },
    };
  }

  return {
    async getItem(key: string): Promise<string | null> {
      const SecureStore = await import("expo-secure-store");
      return SecureStore.getItemAsync(key);
    },
    async setItem(key: string, value: string): Promise<void> {
      const SecureStore = await import("expo-secure-store");
      await SecureStore.setItemAsync(key, value);
    },
    async deleteItem(key: string): Promise<void> {
      const SecureStore = await import("expo-secure-store");
      await SecureStore.deleteItemAsync(key);
    },
  };
}
