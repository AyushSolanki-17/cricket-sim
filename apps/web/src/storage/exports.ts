export type WritableMatchFile = {
  createWritable(): Promise<{
    write(contents: string): Promise<void>;
    close(): Promise<void>;
  }>;
};

export type MatchExportDirectory = {
  readonly name: string;
  getFileHandle(name: string, options: { create: true }): Promise<WritableMatchFile>;
  requestPermission(options: { mode: "readwrite" }): Promise<PermissionState>;
};

type DirectoryPickerWindow = Window & {
  showDirectoryPicker?: (options: { mode: "readwrite" }) => Promise<MatchExportDirectory>;
};

const DB_NAME = "cricket-sim-export-settings";
const STORE_NAME = "directories";
const HANDLE_KEY = "match-exports";

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE_NAME);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("Could not open export settings."));
  });
}

export async function loadMatchExportDirectory(): Promise<MatchExportDirectory | null> {
  const database = await openDatabase();
  return new Promise((resolve, reject) => {
    const request = database.transaction(STORE_NAME, "readonly").objectStore(STORE_NAME).get(HANDLE_KEY);
    request.onsuccess = () => {
      database.close();
      resolve((request.result as MatchExportDirectory | undefined) ?? null);
    };
    request.onerror = () => {
      database.close();
      reject(request.error ?? new Error("Could not read export settings."));
    };
  });
}

async function rememberMatchExportDirectory(directory: MatchExportDirectory): Promise<void> {
  const database = await openDatabase();
  await new Promise<void>((resolve, reject) => {
    const transaction = database.transaction(STORE_NAME, "readwrite");
    transaction.objectStore(STORE_NAME).put(directory, HANDLE_KEY);
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error ?? new Error("Could not remember the exports folder."));
    transaction.onabort = () => reject(transaction.error ?? new Error("Could not remember the exports folder."));
  }).finally(() => database.close());
}

export async function clearMatchExportDirectory(): Promise<void> {
  const database = await openDatabase();
  await new Promise<void>((resolve, reject) => {
    const transaction = database.transaction(STORE_NAME, "readwrite");
    transaction.objectStore(STORE_NAME).delete(HANDLE_KEY);
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error ?? new Error("Could not clear export settings."));
    transaction.onabort = () => reject(transaction.error ?? new Error("Could not clear export settings."));
  }).finally(() => database.close());
}

function downloadExport(filename: string, contents: string): void {
  const url = URL.createObjectURL(new Blob([contents], { type: "application/json" }));
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function selectMatchExportDirectory(
  rememberedDirectory: MatchExportDirectory | null,
): Promise<MatchExportDirectory | null> {
  const picker = (window as DirectoryPickerWindow).showDirectoryPicker;
  if (!picker) return null;

  // Start the picker or permission request before the first await so the browser
  // accepts it as part of the user's click.
  const selection = rememberedDirectory
    ? null
    : picker.call(window, { mode: "readwrite" });
  const permission = rememberedDirectory
    ? rememberedDirectory.requestPermission({ mode: "readwrite" })
    : null;
  const directory = rememberedDirectory ?? await selection;
  if (!directory) throw new Error("Choose the project’s exports folder to save this match.");
  if (directory.name !== "exports") {
    throw new Error("Select the project’s exports folder. The selected folder was not named exports.");
  }
  const access = permission ? await permission : await directory.requestPermission({ mode: "readwrite" });
  if (access !== "granted") throw new Error("Write access to the exports folder was not granted.");
  if (!rememberedDirectory) {
    try { await rememberMatchExportDirectory(directory); } catch { /* The current export can still be written. */ }
  }
  return directory;
}

export async function writeMatchExport(
  filename: string,
  contents: string,
  directory: MatchExportDirectory | null,
): Promise<"exports" | "download"> {
  if (!directory) {
    downloadExport(filename, contents);
    return "download";
  }
  const file = await directory.getFileHandle(filename, { create: true });
  const writable = await file.createWritable();
  await writable.write(contents);
  await writable.close();
  return "exports";
}
