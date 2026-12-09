import type { RangeReportDay, Service, Transaction } from "$lib/types";
import {
  diffDaysInclusive,
  eachDateInRange,
  parseLocalYmd,
} from "$lib/utils/format";

const MS_PER_DAY = 86_400_000;
const WIB_OFFSET_MS = 7 * 60 * 60 * 1000;

function formatUtcYmd(utcMs: number): string {
  const date = new Date(utcMs);
  const year = date.getUTCFullYear();
  const month = String(date.getUTCMonth() + 1).padStart(2, "0");
  const day = String(date.getUTCDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function normalizeZero(value: number): number {
  return Object.is(value, -0) ? 0 : value;
}

/**
 * Compute the immediately preceding date range of identical inclusive length.
 * Returns empty strings when `from`/`to` are invalid or `from > to`.
 */
export function previousRange(
  from: string,
  to: string,
): { from: string; to: string } {
  const start = parseLocalYmd(from);
  const end = parseLocalYmd(to);
  if (!start || !end) {
    return { from: "", to: "" };
  }

  const spanDays = diffDaysInclusive(from, to);
  if (!Number.isFinite(spanDays) || spanDays < 1) {
    return { from: "", to: "" };
  }

  const startUtc = Date.UTC(
    start.getFullYear(),
    start.getMonth(),
    start.getDate(),
  );
  const prevEndUtc = startUtc - MS_PER_DAY;
  const prevStartUtc = startUtc - spanDays * MS_PER_DAY;

  return {
    from: formatUtcYmd(prevStartUtc),
    to: formatUtcYmd(prevEndUtc),
  };
}

/**
 * Compute absolute and percentage change from `previous` to `current`.
 * `pct` is expressed in percentage points (e.g. `25` for +25%) and is `null` when `previous === 0`.
 */
export function delta(
  current: number,
  previous: number,
): { abs: number; pct: number | null } {
  if (!Number.isFinite(current) || !Number.isFinite(previous)) {
    return { abs: 0, pct: null };
  }

  const abs = normalizeZero(current - previous);
  if (previous === 0) {
    return { abs, pct: null };
  }

  const pct = normalizeZero((abs / Math.abs(previous)) * 100);
  return { abs, pct };
}

/**
 * Aggregate line-item totals and quantities by service category.
 * Unknown `serviceId` values fall back to `"lainnya"`, sorted by `total` descending.
 */
export function byCategory(
  items: { serviceId: string; qty: number; total: number }[],
  services: Service[],
): { category: string; qty: number; total: number }[] {
  if (items.length === 0) {
    return [];
  }

  const serviceCategoryMap = new Map<string, string>();
  for (const service of services) {
    serviceCategoryMap.set(service.id, service.category);
  }

  const grouped = new Map<
    string,
    { category: string; qty: number; total: number }
  >();

  for (const item of items) {
    const category = serviceCategoryMap.get(item.serviceId) ?? "lainnya";
    const entry = grouped.get(category) ?? { category, qty: 0, total: 0 };
    entry.qty += Number.isFinite(item.qty) ? item.qty : 0;
    entry.total += Number.isFinite(item.total) ? item.total : 0;
    grouped.set(category, entry);
  }

  return Array.from(grouped.values()).sort(
    (a, b) =>
      b.total - a.total ||
      b.qty - a.qty ||
      a.category.localeCompare(b.category),
  );
}

/**
 * Build a 7x24 matrix (`[weekday 0=Senin..6=Minggu][hour 0..23]`) of completed,
 * non-deleted transaction counts converted to WIB (UTC+7) from `createdAt`.
 */
export function hourWeekdayMatrix(txs: Transaction[]): number[][] {
  const matrix = Array.from({ length: 7 }, () => Array<number>(24).fill(0));

  for (const tx of txs) {
    if (tx.deletedAt || tx.status === "batal") continue;

    const utcMs = Date.parse(tx.createdAt);
    if (!Number.isFinite(utcMs)) continue;

    // Shift UTC instant by +7h so UTC getters yield fixed WIB calendar day & hour regardless of host TZ.
    const wibDate = new Date(utcMs + WIB_OFFSET_MS);
    const weekday = (wibDate.getUTCDay() + 6) % 7;
    const hour = wibDate.getUTCHours();
    matrix[weekday][hour] += 1;
  }

  return matrix;
}

/**
 * Summarize total, cancelled, and cancellation rate (`0..1`) for non-deleted transactions.
 */
export function cancelStats(txs: Transaction[]): {
  total: number;
  cancelled: number;
  rate: number;
} {
  let total = 0;
  let cancelled = 0;

  for (const tx of txs) {
    if (tx.deletedAt) continue;
    total += 1;
    if (tx.status === "batal") {
      cancelled += 1;
    }
  }

  return {
    total,
    cancelled,
    rate: total > 0 ? cancelled / total : 0,
  };
}

/**
 * Compute average transaction value, returning `0` when `count <= 0` or inputs are non-finite.
 */
export function averageBasket(total: number, count: number): number {
  if (!Number.isFinite(total) || !Number.isFinite(count) || count <= 0) {
    return 0;
  }
  return normalizeZero(total / count);
}

/**
 * Compute trailing simple moving average over `window` elements.
 * Leading elements without a full window (and invalid windows) yield `null`.
 */
export function movingAverage(
  values: number[],
  window: number,
): (number | null)[] {
  if (values.length === 0) {
    return [];
  }

  const win = Number.isFinite(window) ? Math.floor(window) : 0;
  if (win < 1) {
    return values.map(() => null);
  }

  const result: (number | null)[] = new Array(values.length).fill(null);
  let runningSum = 0;
  let invalidInWindow = 0;

  for (let i = 0; i < values.length; i++) {
    const incoming = values[i];
    if (Number.isFinite(incoming)) {
      runningSum += incoming;
    } else {
      invalidInWindow += 1;
    }

    if (i >= win) {
      const outgoing = values[i - win];
      if (Number.isFinite(outgoing)) {
        runningSum -= outgoing;
      } else {
        invalidInWindow -= 1;
      }
    }

    if (i >= win - 1 && invalidInWindow === 0) {
      result[i] = normalizeZero(runningSum / win);
    }
  }

  return result;
}

/**
 * Sort rows descending by `value`, keep the top `n`, and fold any remaining rows into `"Lainnya"`.
 */
export function topNWithOthers<T extends { label: string; value: number }>(
  rows: T[],
  n: number,
): { label: string; value: number }[] {
  if (rows.length === 0) {
    return [];
  }

  const safeN = Number.isFinite(n) ? Math.max(0, Math.floor(n)) : 0;
  const sorted = [...rows].sort((a, b) => b.value - a.value);

  if (safeN >= sorted.length) {
    return sorted.map((row) => ({ label: row.label, value: row.value }));
  }

  const top = sorted
    .slice(0, safeN)
    .map((row) => ({ label: row.label, value: row.value }));
  const rest = sorted.slice(safeN);

  let othersValue = 0;
  for (const row of rest) {
    if (Number.isFinite(row.value)) {
      othersValue += row.value;
    }
  }

  if (rest.length > 0 && othersValue !== 0) {
    const existingOther = top.find((row) => row.label === "Lainnya");
    if (existingOther) {
      existingOther.value += othersValue;
    } else {
      top.push({ label: "Lainnya", value: othersValue });
    }
  }

  return top;
}

/**
 * Fill every calendar day in `[from, to]` inclusive, defaulting missing days to zero `count` and `total`.
 */
export function fillDays(
  days: RangeReportDay[],
  from: string,
  to: string,
): RangeReportDay[] {
  const dates = eachDateInRange(from, to);
  if (dates.length === 0) {
    return [];
  }

  const dayMap = new Map<string, RangeReportDay>();
  for (const day of days) {
    const existing = dayMap.get(day.date);
    const count = Number.isFinite(day.count) ? day.count : 0;
    const total = Number.isFinite(day.total) ? day.total : 0;
    if (existing) {
      existing.count += count;
      existing.total += total;
    } else {
      dayMap.set(day.date, { date: day.date, count, total });
    }
  }

  return dates.map((date) => {
    const found = dayMap.get(date);
    return found
      ? { date: found.date, count: found.count, total: found.total }
      : { date, count: 0, total: 0 };
  });
}
