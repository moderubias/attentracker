export type Session = {
  stateMs: number[];
  elapsedMs: number; oneMs: number; multipleMs: number; absentMs: number;
  unknownMs: number; inputMs: number; skippedFrames: number; droppedPreviews: number;
  samples: number; medianMs: number | null; p95Ms: number | null;
};

export function duration(ms: number) {
  const seconds = Math.floor(ms / 1000);
  return [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map(x => String(x).padStart(2, "0")).join(":");
}

const key = "attentracker.history.v1";
const retention = 30 * 86400_000;
const columns = ["ended", "elapsedMs", "oneMs", "multipleMs", "absentMs", "unknownMs", "inputMs"] as const;
export type Entry = Record<typeof columns[number], number> & {stateMs?:number[]};

export function loadHistory(): { enabled: boolean; rows: Entry[] } {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return { enabled: false, rows: [] };
    const rows = JSON.parse(raw);
    if (Array.isArray(rows)) return { enabled: true, rows: rows.filter(row =>
      row && columns.every(c => Number.isSafeInteger(row[c]) && row[c] >= 0)
      && (row.stateMs == null || (Array.isArray(row.stateMs) && row.stateMs.length === 8 && row.stateMs.every((v:number) => Number.isSafeInteger(v) && v >= 0)))
      && row.ended > Date.now() - retention && row.ended <= Date.now()).slice(0, 100) };
  } catch { /* Corrupt or unavailable storage must not enable recording. */ }
  return { enabled: false, rows: [] };
}

export function storeHistory(enabled: boolean, rows: Entry[]) {
  if (enabled) localStorage.setItem(key, JSON.stringify(rows.slice(0, 100), [...columns,"stateMs"]));
  else localStorage.removeItem(key);
}
