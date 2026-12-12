// Durable browser-side cache for monitoring payloads.
//
// Follows the associative tech stack's browser storage guidance: state is
// kept in IndexedDB (the stack's browser store, the doublets-web
// compatibility target) so the view survives API outages and instant server
// restarts instead of falling straight back to the static demo.
//
// Every operation degrades to a no-op on failure (private-mode browsing,
// blocked storage, ancient browsers): the cache must never break the view.

const DB_NAME = 'trader-bot-cache';
const DB_VERSION = 1;
const STORE_NAME = 'payloads';

// Opens the cache database; resolves to null when IndexedDB is unusable.
function openDatabase() {
  return new Promise((resolve) => {
    let request;
    try {
      request = indexedDB.open(DB_NAME, DB_VERSION);
    } catch {
      resolve(null);
      return;
    }
    request.onupgradeneeded = () => {
      const database = request.result;
      if (!database.objectStoreNames.contains(STORE_NAME)) {
        database.createObjectStore(STORE_NAME, { keyPath: 'key' });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => resolve(null);
    request.onblocked = () => resolve(null);
  });
}

// Stores `value` under `key` with a timestamp. Resolves to true on success.
export async function cachePut(key, value) {
  try {
    const database = await openDatabase();
    if (!database) {
      return false;
    }
    const record = { key, value, storedAt: Date.now() };
    await new Promise((resolve, reject) => {
      const transaction = database.transaction(STORE_NAME, 'readwrite');
      transaction.objectStore(STORE_NAME).put(record);
      transaction.oncomplete = () => resolve();
      transaction.onerror = () => reject(transaction.error);
      transaction.onabort = () => reject(transaction.error);
    });
    database.close();
    return true;
  } catch {
    return false;
  }
}

// Reads the record for `key`; resolves to { value, storedAt } or null.
export async function cacheGet(key) {
  try {
    const database = await openDatabase();
    if (!database) {
      return null;
    }
    const record = await new Promise((resolve, reject) => {
      const transaction = database.transaction(STORE_NAME, 'readonly');
      const request = transaction.objectStore(STORE_NAME).get(key);
      request.onsuccess = () => resolve(request.result ?? null);
      request.onerror = () => reject(request.error);
    });
    database.close();
    return record;
  } catch {
    return null;
  }
}

// Age of a cached record in seconds (Infinity when unknown).
export function cacheAgeSeconds(record) {
  if (!record || typeof record.storedAt !== 'number') {
    return Number.POSITIVE_INFINITY;
  }
  return (Date.now() - record.storedAt) / 1000;
}