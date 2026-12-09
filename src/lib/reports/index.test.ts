import { describe, expect, it } from "vitest";
import type { RangeReportDay, Service, Transaction } from "$lib/types";
import {
  averageBasket,
  byCategory,
  cancelStats,
  delta,
  fillDays,
  hourWeekdayMatrix,
  movingAverage,
  previousRange,
  topNWithOthers,
} from "$lib/reports";

const TS = "2026-12-01T00:00:00.000Z";

function makeService(
  overrides: Partial<Service> & Pick<Service, "id" | "name" | "category">,
): Service {
  return {
    unit: "lembar",
    price: 500,
    active: true,
    tiers: [],
    stockUsage: [],
    createdAt: TS,
    updatedAt: TS,
    deletedAt: null,
    ...overrides,
  };
}

function makeTx(overrides: Partial<Transaction> = {}): Transaction {
  return {
    id: "tx-1",
    number: "TRX-20261201-0001",
    total: 10_000,
    paid: 10_000,
    change: 0,
    paymentMethod: "tunai",
    customerName: null,
    note: null,
    status: "selesai",
    createdAt: TS,
    updatedAt: TS,
    deletedAt: null,
    ...overrides,
  };
}

describe("previousRange", () => {
  it("handles a single day and multi-day range within the same month", () => {
    expect(previousRange("2026-05-10", "2026-05-10")).toEqual({
      from: "2026-05-09",
      to: "2026-05-09",
    });
    expect(previousRange("2026-05-10", "2026-05-16")).toEqual({
      from: "2026-05-03",
      to: "2026-05-09",
    });
  });

  it("crosses month, leap-year February, and year boundaries accurately", () => {
    // Cross-month (non-leap Feb has 28 days)
    expect(previousRange("2026-03-01", "2026-03-07")).toEqual({
      from: "2026-02-22",
      to: "2026-02-28",
    });
    expect(previousRange("2026-03-01", "2026-03-31")).toEqual({
      from: "2026-01-29",
      to: "2026-02-28",
    });

    // Leap year Feb 29
    expect(previousRange("2024-03-01", "2024-03-01")).toEqual({
      from: "2024-02-29",
      to: "2024-02-29",
    });
    expect(previousRange("2024-03-01", "2024-03-31")).toEqual({
      from: "2024-01-30",
      to: "2024-02-29",
    });

    // Cross-year
    expect(previousRange("2026-01-01", "2026-01-01")).toEqual({
      from: "2025-12-31",
      to: "2025-12-31",
    });
    expect(previousRange("2026-01-01", "2026-01-07")).toEqual({
      from: "2025-12-25",
      to: "2025-12-31",
    });
  });

  it("returns empty bounds for empty/reversed or invalid ranges", () => {
    expect(previousRange("2026-05-10", "2026-05-05")).toEqual({
      from: "",
      to: "",
    });
    expect(previousRange("", "")).toEqual({ from: "", to: "" });
    expect(previousRange("2026-02-30", "2026-03-01")).toEqual({
      from: "",
      to: "",
    });
  });
});

describe("delta", () => {
  it("computes positive, negative, and zero deltas", () => {
    expect(delta(150, 100)).toEqual({ abs: 50, pct: 50 });
    expect(delta(75, 100)).toEqual({ abs: -25, pct: -25 });
    expect(delta(100, 100)).toEqual({ abs: 0, pct: 0 });
    expect(delta(0, 100)).toEqual({ abs: -100, pct: -100 });
  });

  it("returns pct as null when previous is 0", () => {
    expect(delta(250_000, 0)).toEqual({ abs: 250_000, pct: null });
    expect(delta(0, 0)).toEqual({ abs: 0, pct: null });
    expect(delta(-100, 0)).toEqual({ abs: -100, pct: null });
  });

  it("guards against non-finite inputs", () => {
    expect(delta(Number.NaN, 100)).toEqual({ abs: 0, pct: null });
    expect(delta(100, Number.POSITIVE_INFINITY)).toEqual({ abs: 0, pct: null });
  });
});

describe("byCategory", () => {
  const services: Service[] = [
    makeService({ id: "s1", name: "Fotocopy A4", category: "fotocopy" }),
    makeService({ id: "s2", name: "Fotocopy F4", category: "fotocopy" }),
    makeService({ id: "s3", name: "Print Warna", category: "print" }),
    makeService({ id: "s4", name: "Jasa Lain", category: "lainnya" }),
  ];

  it("returns empty array for empty items", () => {
    expect(byCategory([], services)).toEqual([]);
  });

  it("aggregates qty and total by category and sorts descending by total", () => {
    const result = byCategory(
      [
        { serviceId: "s1", qty: 100, total: 25_000 },
        { serviceId: "s3", qty: 20, total: 40_000 },
        { serviceId: "s2", qty: 50, total: 17_500 },
      ],
      services,
    );

    expect(result).toEqual([
      { category: "fotocopy", qty: 150, total: 42_500 },
      { category: "print", qty: 20, total: 40_000 },
    ]);
  });

  it("folds unknown serviceId into 'lainnya' and merges with existing 'lainnya' category", () => {
    const result = byCategory(
      [
        { serviceId: "s4", qty: 2, total: 6_000 },
        { serviceId: "deleted-srv", qty: 3, total: 9_000 },
      ],
      services,
    );

    expect(result).toEqual([
      { category: "lainnya", qty: 5, total: 15_000 },
    ]);
  });
});

describe("hourWeekdayMatrix", () => {
  it("returns a 7x24 zero matrix for empty transactions", () => {
    const matrix = hourWeekdayMatrix([]);
    expect(matrix).toHaveLength(7);
    for (const row of matrix) {
      expect(row).toHaveLength(24);
      expect(row.every((v) => v === 0)).toBe(true);
    }
  });

  it("converts UTC RFC3339 timestamps into WIB (UTC+7) weekday (0=Senin..6=Minggu) and hour", () => {
    const txs: Transaction[] = [
      // 2026-12-06T16:59:59Z -> Sunday 2026-12-06 23:59:59 WIB => weekday 6 (Minggu), hour 23
      makeTx({ id: "sun-late", createdAt: "2026-12-06T16:59:59Z" }),
      // 2026-12-06T17:00:00Z -> Monday 2026-12-07 00:00:00 WIB => weekday 0 (Senin), hour 0
      makeTx({ id: "mon-midnight", createdAt: "2026-12-06T17:00:00Z" }),
      // 2026-12-07T18:30:00.123Z -> Tuesday 2026-12-08 01:30:00 WIB => weekday 1 (Selasa), hour 1
      makeTx({ id: "tue-early", createdAt: "2026-12-07T18:30:00.123Z" }),
      // Explicit +07:00 RFC3339 -> Friday 2026-12-11 14:20:00 WIB => weekday 4 (Jumat), hour 14
      makeTx({ id: "fri-afternoon", createdAt: "2026-12-11T14:20:00+07:00" }),
      // Second transaction in same Friday 14:xx WIB slot
      makeTx({ id: "fri-afternoon-2", createdAt: "2026-12-11T07:45:00Z" }),
    ];

    const matrix = hourWeekdayMatrix(txs);
    expect(matrix[6][23]).toBe(1);
    expect(matrix[0][0]).toBe(1);
    expect(matrix[1][1]).toBe(1);
    expect(matrix[4][14]).toBe(2);

    const totalCount = matrix.flat().reduce((sum, n) => sum + n, 0);
    expect(totalCount).toBe(5);
  });

  it("ignores cancelled, soft-deleted, and invalid-timestamp transactions", () => {
    const txs: Transaction[] = [
      makeTx({ id: "ok", createdAt: "2026-12-07T02:00:00Z", status: "selesai" }), // Senin 09:00 WIB
      makeTx({ id: "void", createdAt: "2026-12-07T02:00:00Z", status: "batal" }),
      makeTx({
        id: "deleted",
        createdAt: "2026-12-07T02:00:00Z",
        deletedAt: "2026-12-07T03:00:00Z",
      }),
      makeTx({ id: "bad-ts", createdAt: "not-a-timestamp" }),
    ];

    const matrix = hourWeekdayMatrix(txs);
    expect(matrix[0][9]).toBe(1);
    expect(matrix.flat().reduce((sum, n) => sum + n, 0)).toBe(1);
  });
});

describe("cancelStats", () => {
  it("returns zeros for empty transactions", () => {
    expect(cancelStats([])).toEqual({ total: 0, cancelled: 0, rate: 0 });
  });

  it("computes total, cancelled, and rate while ignoring soft-deleted rows", () => {
    const txs: Transaction[] = [
      makeTx({ id: "1", status: "selesai" }),
      makeTx({ id: "2", status: "selesai" }),
      makeTx({ id: "3", status: "selesai" }),
      makeTx({ id: "4", status: "batal" }),
      makeTx({ id: "5", status: "batal", deletedAt: TS }),
    ];

    expect(cancelStats(txs)).toEqual({
      total: 4,
      cancelled: 1,
      rate: 0.25,
    });
  });
});

describe("averageBasket", () => {
  it("computes division and returns 0 when count <= 0 or inputs are invalid", () => {
    expect(averageBasket(150_000, 3)).toBe(50_000);
    expect(averageBasket(10, 4)).toBe(2.5);
    expect(averageBasket(0, 5)).toBe(0);
    expect(averageBasket(100_000, 0)).toBe(0);
    expect(averageBasket(100_000, -2)).toBe(0);
    expect(averageBasket(Number.NaN, 2)).toBe(0);
    expect(averageBasket(100, Number.POSITIVE_INFINITY)).toBe(0);
  });
});

describe("movingAverage", () => {
  it("handles empty values and invalid windows", () => {
    expect(movingAverage([], 3)).toEqual([]);
    expect(movingAverage([10, 20, 30], 0)).toEqual([null, null, null]);
    expect(movingAverage([10, 20, 30], -2)).toEqual([null, null, null]);
    expect(movingAverage([10, 20, 30], Number.NaN)).toEqual([null, null, null]);
  });

  it("computes trailing averages with leading nulls when window > 1", () => {
    expect(movingAverage([10, 20, 30, 40, 50], 1)).toEqual([10, 20, 30, 40, 50]);
    expect(movingAverage([10, 20, 30, 40, 50], 3)).toEqual([
      null,
      null,
      20,
      30,
      40,
    ]);
    expect(movingAverage([10, 20], 5)).toEqual([null, null]);
  });

  it("yields null only for windows containing non-finite numbers and recovers after", () => {
    expect(movingAverage([10, 20, Number.NaN, 40, 50, 60], 2)).toEqual([
      null,
      15,
      null,
      null,
      45,
      55,
    ]);
  });
});

describe("topNWithOthers", () => {
  it("returns empty array for empty input", () => {
    expect(topNWithOthers([], 5)).toEqual([]);
  });

  it("returns all rows sorted when n is greater than or equal to row count", () => {
    const rows = [
      { label: "Print", value: 30_000, extra: "x" },
      { label: "Fotocopy", value: 50_000, extra: "y" },
      { label: "Scan", value: 10_000, extra: "z" },
    ];

    expect(topNWithOthers(rows, 5)).toEqual([
      { label: "Fotocopy", value: 50_000 },
      { label: "Print", value: 30_000 },
      { label: "Scan", value: 10_000 },
    ]);
    expect(topNWithOthers(rows, 3)).toEqual([
      { label: "Fotocopy", value: 50_000 },
      { label: "Print", value: 30_000 },
      { label: "Scan", value: 10_000 },
    ]);
  });

  it("keeps top n and folds remaining rows into 'Lainnya'", () => {
    const rows = [
      { label: "ATK", value: 5_000 },
      { label: "Fotocopy", value: 50_000 },
      { label: "Jilid", value: 15_000 },
      { label: "Print", value: 30_000 },
      { label: "Laminating", value: 10_000 },
    ];

    expect(topNWithOthers(rows, 2)).toEqual([
      { label: "Fotocopy", value: 50_000 },
      { label: "Print", value: 30_000 },
      { label: "Lainnya", value: 30_000 },
    ]);
  });

  it("merges folded remainder into existing 'Lainnya' row in top n instead of duplicating", () => {
    const rows = [
      { label: "Fotocopy", value: 50_000 },
      { label: "Lainnya", value: 25_000 },
      { label: "Jilid", value: 15_000 },
      { label: "Scan", value: 5_000 },
    ];

    expect(topNWithOthers(rows, 2)).toEqual([
      { label: "Fotocopy", value: 50_000 },
      { label: "Lainnya", value: 45_000 },
    ]);
  });

  it("handles n <= 0 by folding all rows into 'Lainnya'", () => {
    const rows = [
      { label: "Fotocopy", value: 20_000 },
      { label: "Print", value: 10_000 },
    ];

    expect(topNWithOthers(rows, 0)).toEqual([
      { label: "Lainnya", value: 30_000 },
    ]);
  });
});

describe("fillDays", () => {
  it("returns empty array for empty/reversed or invalid range", () => {
    expect(fillDays([], "2026-03-10", "2026-03-05")).toEqual([]);
    expect(fillDays([], "", "")).toEqual([]);
    expect(fillDays([], "2026-02-30", "2026-03-02")).toEqual([]);
  });

  it("fills days with no data as zero count and total across month and year boundaries", () => {
    const filled = fillDays([], "2025-12-30", "2026-01-02");
    expect(filled).toEqual([
      { date: "2025-12-30", count: 0, total: 0 },
      { date: "2025-12-31", count: 0, total: 0 },
      { date: "2026-01-01", count: 0, total: 0 },
      { date: "2026-01-02", count: 0, total: 0 },
    ]);
  });

  it("preserves existing day totals, includes leap Feb 29, and drops out-of-range days", () => {
    const sparse: RangeReportDay[] = [
      { date: "2024-02-27", count: 1, total: 5_000 },
      { date: "2024-02-28", count: 3, total: 45_000 },
      { date: "2024-03-01", count: 2, total: 20_000 },
      { date: "2024-03-01", count: 1, total: 10_000 },
    ];

    expect(fillDays(sparse, "2024-02-28", "2024-03-01")).toEqual([
      { date: "2024-02-28", count: 3, total: 45_000 },
      { date: "2024-02-29", count: 0, total: 0 },
      { date: "2024-03-01", count: 3, total: 30_000 },
    ]);
  });
});
