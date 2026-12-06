import { afterEach, describe, expect, it, vi } from "vitest";
import type { Api } from "$lib/api/types";

const BASE_TIME = new Date(2026, 11, 6, 12, 0, 0);
const BASE_DATE_ISO = "2026-12-06";

async function loadFreshApi(now: Date = BASE_TIME): Promise<Api> {
  vi.useFakeTimers();
  vi.setSystemTime(now);
  vi.resetModules();
  const { api } = await import("$lib/api");
  return api;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("api (mock contract)", () => {
  it("starts from clean seeded state in every test", async () => {
    const api1 = await loadFreshApi();
    await api1.stockDelete("stk-map");
    expect((await api1.stockList()).some((s) => s.id === "stk-map")).toBe(false);

    const api2 = await loadFreshApi();
    expect((await api2.stockList()).some((s) => s.id === "stk-map")).toBe(true);
  });

  describe("tier pricing and transaction totals", () => {
    it("applies the tier with largest minQty <= qty", async () => {
      const api = await loadFreshApi();

      // Seeded srv-fc-a4-bw: base 300, tier 50 -> 250, tier 200 -> 200
      const trxBelowTier = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 20000,
        items: [{ serviceId: "srv-fc-a4-bw", qty: 49 }],
      });
      expect(trxBelowTier.items?.[0].unitPrice).toBe(300);
      expect(trxBelowTier.items?.[0].subtotal).toBe(14700);
      expect(trxBelowTier.total).toBe(14700);
      expect(trxBelowTier.change).toBe(5300);

      const trxFirstTier = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 12500,
        items: [{ serviceId: "srv-fc-a4-bw", qty: 50 }],
      });
      expect(trxFirstTier.items?.[0].unitPrice).toBe(250);
      expect(trxFirstTier.total).toBe(12500);
      expect(trxFirstTier.change).toBe(0);

      const trxSecondTier = await api.transactionCreate({
        paymentMethod: "qris",
        paid: 40000,
        items: [{ serviceId: "srv-fc-a4-bw", qty: 200 }],
      });
      expect(trxSecondTier.items?.[0].unitPrice).toBe(200);
      expect(trxSecondTier.total).toBe(40000);
    });

    it("calculates multi-item transaction total, change, and snapshots with unsorted tiers", async () => {
      const api = await loadFreshApi();

      const customService = await api.serviceSave({
        name: "Print Custom Tier",
        category: "print",
        unit: "lembar",
        price: 500,
        active: true,
        tiers: [
          { minQty: 100, price: 350 },
          { minQty: 10, price: 450 },
          { minQty: 50, price: 400 },
        ],
        stockUsage: [],
      });

      const trx = await api.transactionCreate({
        customerName: "  Andi  ",
        note: "  Cepat  ",
        paymentMethod: "transfer",
        paid: 100000,
        items: [
          { serviceId: customService.id, qty: 60 }, // 60 * 400 = 24000
          { serviceId: "srv-jilid-spiral", qty: 2 }, // 2 * 12000 = 24000
        ],
      });

      expect(trx.total).toBe(48000);
      expect(trx.paid).toBe(100000);
      expect(trx.change).toBe(52000);
      expect(trx.customerName).toBe("Andi");
      expect(trx.note).toBe("Cepat");
      expect(trx.status).toBe("selesai");
      expect(trx.items).toHaveLength(2);
      expect(trx.items?.[0].nameSnapshot).toBe("Print Custom Tier");
      expect(trx.items?.[0].unitPrice).toBe(400);
      expect(trx.items?.[1].unitSnapshot).toBe("jilid");
    });

    it("rejects transactions when paid < total without mutating stock or history", async () => {
      const api = await loadFreshApi();
      const stockBefore = await api.stockList();
      const trxBefore = await api.transactionsList();
      const movementsBefore = await api.stockMovementsList();

      await expect(
        api.transactionCreate({
          paymentMethod: "tunai",
          paid: 11999,
          items: [{ serviceId: "srv-jilid-spiral", qty: 1 }], // 12000
        }),
      ).rejects.toThrow("Nominal pembayaran kurang dari total transaksi.");

      expect(await api.stockList()).toEqual(stockBefore);
      expect(await api.transactionsList()).toEqual(trxBefore);
      expect(await api.stockMovementsList()).toEqual(movementsBefore);
    });
  });

  describe("stock deduction and insufficient stock rollback", () => {
    it("deducts stock across multiple items and records out movements", async () => {
      const api = await loadFreshApi();
      const before = await api.stockList();
      const a4Before = before.find((s) => s.id === "stk-a4")!.qty;
      const tonerBefore = before.find((s) => s.id === "stk-toner-bw")!.qty;

      const trx = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 10000,
        items: [
          // stk-a4: 10*1 = 10, stk-toner-bw: 10*0.001 = 0.01
          { serviceId: "srv-fc-a4-bw", qty: 10 },
          // stk-a4: 5*1 = 5, stk-toner-bw: 5*0.002 = 0.01
          { serviceId: "srv-pr-a4-bw", qty: 5 },
        ],
      });

      const after = await api.stockList();
      const a4After = after.find((s) => s.id === "stk-a4")!.qty;
      const tonerAfter = after.find((s) => s.id === "stk-toner-bw")!.qty;

      expect(a4After).toBe(a4Before - 15);
      expect(tonerAfter).toBeCloseTo(tonerBefore - 0.02, 4);

      const movements = await api.stockMovementsList();
      const trxMovements = movements.filter((m) => m.transactionId === trx.id);
      expect(trxMovements).toHaveLength(2);
      expect(trxMovements.find((m) => m.stockItemId === "stk-a4")).toMatchObject({
        type: "out",
        qty: 15,
      });
      expect(trxMovements.find((m) => m.stockItemId === "stk-toner-bw")).toMatchObject({
        type: "out",
        qty: 0.02,
      });
    });

    it("rejects transaction on insufficient stock and leaves all state untouched", async () => {
      const api = await loadFreshApi();
      const stockBefore = await api.stockList();
      const trxBefore = await api.transactionsList();
      const movementsBefore = await api.stockMovementsList();

      // Item 1 has plenty of stk-f4 (1250), Item 2 needs 43 stk-glossy (only 42 available)
      await expect(
        api.transactionCreate({
          paymentMethod: "tunai",
          paid: 500000,
          items: [
            { serviceId: "srv-fc-f4-bw", qty: 10 },
            { serviceId: "srv-pr-foto", qty: 43 },
          ],
        }),
      ).rejects.toThrow(/tidak mencukupi/i);

      expect(await api.stockList()).toEqual(stockBefore);
      expect(await api.transactionsList()).toEqual(trxBefore);
      expect(await api.stockMovementsList()).toEqual(movementsBefore);
    });

    it("rejects transaction when combined cart items exceed shared stock", async () => {
      const api = await loadFreshApi();
      const extraSpiralService = await api.serviceSave({
        name: "Jilid Spiral Hardcover",
        category: "jilid",
        unit: "jilid",
        price: 20000,
        active: true,
        tiers: [],
        stockUsage: [{ stockItemId: "stk-spiral", qtyPerUnit: 1 }],
      });

      const stockBefore = await api.stockList();
      const trxBefore = await api.transactionsList();

      // stk-spiral has 35: 20 + 16 = 36 > 35
      await expect(
        api.transactionCreate({
          paymentMethod: "tunai",
          paid: 1000000,
          items: [
            { serviceId: "srv-jilid-spiral", qty: 20 },
            { serviceId: extraSpiralService.id, qty: 16 },
          ],
        }),
      ).rejects.toThrow(/tidak mencukupi/i);

      expect(await api.stockList()).toEqual(stockBefore);
      expect(await api.transactionsList()).toEqual(trxBefore);
    });
  });

  describe("void transaction", () => {
    it("restores stock on void and rejects a second void", async () => {
      const api = await loadFreshApi();
      const stockInitial = await api.stockList();
      const glossyInitial = stockInitial.find((s) => s.id === "stk-glossy")!.qty; // 42
      const tintaInitial = stockInitial.find((s) => s.id === "stk-tinta-cmyk")!.qty; // 1.5

      const trx = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 50000,
        items: [{ serviceId: "srv-pr-foto", qty: 5 }], // -5 glossy, -0.05 tinta
      });

      const stockAfterCreate = await api.stockList();
      expect(stockAfterCreate.find((s) => s.id === "stk-glossy")!.qty).toBe(glossyInitial - 5);
      expect(stockAfterCreate.find((s) => s.id === "stk-tinta-cmyk")!.qty).toBeCloseTo(
        tintaInitial - 0.05,
        4,
      );

      const voided = await api.transactionVoid(trx.id, "Salah ukuran");
      expect(voided.status).toBe("batal");
      expect(voided.note).toContain("Batal: Salah ukuran");

      const stockAfterVoid = await api.stockList();
      expect(stockAfterVoid.find((s) => s.id === "stk-glossy")!.qty).toBe(glossyInitial);
      expect(stockAfterVoid.find((s) => s.id === "stk-tinta-cmyk")!.qty).toBe(tintaInitial);

      const restoreMovements = (await api.stockMovementsList()).filter(
        (m) => m.transactionId === trx.id && m.type === "in",
      );
      expect(restoreMovements).toHaveLength(2);
      expect(restoreMovements[0].note).toContain(`Pembatalan ${trx.number}`);

      await expect(api.transactionVoid(trx.id, "Void ulang")).rejects.toThrow(
        "Transaksi sudah dibatalkan sebelumnya.",
      );

      // Stock must not be restored twice
      const stockAfterSecondAttempt = await api.stockList();
      expect(stockAfterSecondAttempt.find((s) => s.id === "stk-glossy")!.qty).toBe(glossyInitial);
    });
  });

  describe("stockMove and stockSave", () => {
    it("treats adjust as new physical stock and records signed delta movement", async () => {
      const api = await loadFreshApi();

      // stk-glossy starts at qty: 42, minQty: 50 (isLow: true)
      const adjustedUp = await api.stockMove({
        stockItemId: "stk-glossy",
        type: "adjust",
        qty: 60,
        note: "Opname masuk",
      });
      expect(adjustedUp.qty).toBe(60);
      expect(adjustedUp.isLow).toBe(false);

      const adjustedDown = await api.stockMove({
        stockItemId: "stk-glossy",
        type: "adjust",
        qty: 25,
        note: "Opname susut",
      });
      expect(adjustedDown.qty).toBe(25);
      expect(adjustedDown.isLow).toBe(true);

      const adjustedZero = await api.stockMove({
        stockItemId: "stk-glossy",
        type: "adjust",
        qty: 0,
      });
      expect(adjustedZero.qty).toBe(0);

      await expect(
        api.stockMove({ stockItemId: "stk-glossy", type: "adjust", qty: -1 }),
      ).rejects.toThrow("Stok fisik baru tidak boleh negatif.");

      const movements = await api.stockMovementsList("stk-glossy");
      expect(movements.map((m) => ({ type: m.type, qty: m.qty }))).toEqual([
        { type: "adjust", qty: -25 },
        { type: "adjust", qty: -35 },
        { type: "adjust", qty: 18 },
      ]);
    });

    it("records 'Stok awal' movement for new stock items and ignores qty when updating existing items", async () => {
      const api = await loadFreshApi();

      const created = await api.stockSave({
        name: "Kertas Concorde A4",
        unit: "lembar",
        qty: 120,
        minQty: 30,
      });
      expect(created.qty).toBe(120);
      expect(created.isLow).toBe(false);

      const movementsAfterCreate = await api.stockMovementsList(created.id);
      expect(movementsAfterCreate).toHaveLength(1);
      expect(movementsAfterCreate[0]).toMatchObject({
        stockItemId: created.id,
        type: "in",
        qty: 120,
        note: "Stok awal",
        transactionId: null,
      });

      // Update existing item: qty must be ignored, no movement added
      const updated = await api.stockSave({
        id: created.id,
        name: "Kertas Concorde A4 90gr",
        unit: "lbr",
        qty: 9999,
        minQty: 150,
      });
      expect(updated.name).toBe("Kertas Concorde A4 90gr");
      expect(updated.unit).toBe("lbr");
      expect(updated.qty).toBe(120);
      expect(updated.minQty).toBe(150);
      expect(updated.isLow).toBe(true);
      expect(await api.stockMovementsList(created.id)).toHaveLength(1);

      // New item with qty 0 should not create a "Stok awal" movement
      const emptyItem = await api.stockSave({
        name: "Kertas Baru Kosong",
        unit: "lembar",
        qty: 0,
        minQty: 10,
      });
      expect(await api.stockMovementsList(emptyItem.id)).toHaveLength(0);
    });
  });

  describe("soft delete", () => {
    it("hides soft-deleted services and stock items from lists and blocks subsequent operations", async () => {
      const api = await loadFreshApi();

      await api.serviceDelete("srv-jasa-edit");
      const activeServices = await api.servicesList(false);
      const allServices = await api.servicesList(true);
      expect(activeServices.some((s) => s.id === "srv-jasa-edit")).toBe(false);
      expect(allServices.some((s) => s.id === "srv-jasa-edit")).toBe(false);

      await expect(
        api.transactionCreate({
          paymentMethod: "tunai",
          paid: 10000,
          items: [{ serviceId: "srv-jasa-edit", qty: 1 }],
        }),
      ).rejects.toThrow("Layanan tidak ditemukan atau tidak aktif.");
      await expect(api.serviceDelete("srv-jasa-edit")).rejects.toThrow("Layanan tidak ditemukan.");

      await api.stockDelete("stk-map");
      expect((await api.stockList()).some((s) => s.id === "stk-map")).toBe(false);
      await expect(
        api.stockMove({ stockItemId: "stk-map", type: "in", qty: 5 }),
      ).rejects.toThrow("Item stok tidak ditemukan.");
      await expect(
        api.stockSave({ id: "stk-map", name: "Map", unit: "pcs", qty: 10, minQty: 5 }),
      ).rejects.toThrow("Item stok tidak ditemukan.");
      await expect(api.stockDelete("stk-map")).rejects.toThrow("Item stok tidak ditemukan.");
    });
  });

  describe("daily report and sequential transaction numbers", () => {
    it("excludes voided transactions from reportDaily", async () => {
      const api = await loadFreshApi();

      // Seeded for today (2026-12-06): trx-seed-1 (37500 tunai) + trx-seed-2 (40000 qris)
      const beforeReport = await api.reportDaily(BASE_DATE_ISO);
      expect(beforeReport.transactionCount).toBe(2);
      expect(beforeReport.revenue).toBe(77500);

      const newTrx = await api.transactionCreate({
        paymentMethod: "transfer",
        paid: 10000,
        items: [{ serviceId: "srv-jasa-edit", qty: 1 }],
      });
      const midReport = await api.reportDaily(BASE_DATE_ISO);
      expect(midReport.transactionCount).toBe(3);
      expect(midReport.revenue).toBe(87500);

      // Void both seeded trx-seed-2 (40000 qris) and newTrx (10000 transfer)
      await api.transactionVoid("trx-seed-2", "Cancel QRIS");
      await api.transactionVoid(newTrx.id, "Cancel Transfer");

      const afterVoidReport = await api.reportDaily(BASE_DATE_ISO);
      expect(afterVoidReport.transactionCount).toBe(1);
      expect(afterVoidReport.revenue).toBe(37500);
      expect(afterVoidReport.byPaymentMethod).toEqual([
        { method: "tunai", count: 1, total: 37500 },
        { method: "transfer", count: 0, total: 0 },
        { method: "qris", count: 0, total: 0 },
      ]);
      expect(afterVoidReport.byService.some((s) => s.serviceId === "srv-fc-a4-bw")).toBe(false);
    });

    it("generates sequential TRX-YYYYMMDD-NNNN numbers per local date", async () => {
      const api = await loadFreshApi(new Date(2026, 11, 6, 12, 0, 0));

      // Seed already has TRX-20261206-0001 and TRX-20261206-0002
      const t3 = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 10000,
        items: [{ serviceId: "srv-jasa-edit", qty: 1 }],
      });
      const t4 = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 10000,
        items: [{ serviceId: "srv-jasa-edit", qty: 1 }],
      });
      expect(t3.number).toBe("TRX-20261206-0003");
      expect(t4.number).toBe("TRX-20261206-0004");

      // Advance to next local day -> sequence resets to 0001
      vi.setSystemTime(new Date(2026, 11, 7, 9, 0, 0));
      const nextDay1 = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 10000,
        items: [{ serviceId: "srv-jasa-edit", qty: 1 }],
      });
      const nextDay2 = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 10000,
        items: [{ serviceId: "srv-jasa-edit", qty: 1 }],
      });
      expect(nextDay1.number).toBe("TRX-20261207-0001");
      expect(nextDay2.number).toBe("TRX-20261207-0002");

      // Voiding a transaction still keeps sequence monotonic
      await api.transactionVoid(nextDay2.id);
      const nextDay3 = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 10000,
        items: [{ serviceId: "srv-jasa-edit", qty: 1 }],
      });
      expect(nextDay3.number).toBe("TRX-20261207-0003");
    });
  });

  describe("settings (Phase 2)", () => {
    it("returns default store name 'Toko Fotocopy' from settingsGet", async () => {
      const api = await loadFreshApi();
      const settings = await api.settingsGet();
      expect(settings).toEqual({
        storeName: "Toko Fotocopy",
        storeAddress: "",
        storePhone: "",
      });
    });

    it("rejects empty storeName in settingsSave and persists valid updates", async () => {
      const api = await loadFreshApi();

      await expect(
        api.settingsSave({
          storeName: "   ",
          storeAddress: "Jl. Merdeka 1",
          storePhone: "08123456789",
        }),
      ).rejects.toThrow("Nama toko wajib diisi.");

      expect((await api.settingsGet()).storeName).toBe("Toko Fotocopy");

      const saved = await api.settingsSave({
        storeName: "  Fotocopy Jaya Abadi  ",
        storeAddress: "  Jl. Sudirman No. 10  ",
        storePhone: "  0812-0000-1111  ",
      });
      expect(saved).toEqual({
        storeName: "Fotocopy Jaya Abadi",
        storeAddress: "Jl. Sudirman No. 10",
        storePhone: "0812-0000-1111",
      });
      expect(await api.settingsGet()).toEqual(saved);
    });
  });

  describe("reportRange (Phase 2)", () => {
    it("fills every day in range including empty days and excludes voided transactions", async () => {
      const api = await loadFreshApi();

      // Create an extra transaction on 2026-12-07 and void seeded trx-seed-2 on 2026-12-06
      vi.setSystemTime(new Date(2026, 11, 7, 10, 0, 0));
      const dec7Trx = await api.transactionCreate({
        paymentMethod: "tunai",
        paid: 20000,
        items: [{ serviceId: "srv-jasa-edit", qty: 2 }], // 20000
      });
      await api.transactionVoid("trx-seed-2", "Salah input");

      // Also create & void a transaction on 2026-12-08 so 2026-12-08 must appear as 0
      vi.setSystemTime(new Date(2026, 11, 8, 10, 0, 0));
      const dec8Voided = await api.transactionCreate({
        paymentMethod: "qris",
        paid: 10000,
        items: [{ serviceId: "srv-jasa-edit", qty: 1 }],
      });
      await api.transactionVoid(dec8Voided.id, "Batal");

      const report = await api.reportRange("2026-12-04", "2026-12-08");
      expect(report.dateFrom).toBe("2026-12-04");
      expect(report.dateTo).toBe("2026-12-08");

      // 2026-12-04: 0
      // 2026-12-05: trx-seed-3 (18000 transfer)
      // 2026-12-06: trx-seed-1 (37500 tunai), trx-seed-2 voided
      // 2026-12-07: dec7Trx (20000 tunai)
      // 2026-12-08: dec8Voided voided -> 0
      expect(report.byDay).toEqual([
        { date: "2026-12-04", count: 0, total: 0 },
        { date: "2026-12-05", count: 1, total: 18000 },
        { date: "2026-12-06", count: 1, total: 37500 },
        { date: "2026-12-07", count: 1, total: 20000 },
        { date: "2026-12-08", count: 0, total: 0 },
      ]);
      expect(dec7Trx.total).toBe(20000);

      // Consistency across totals, byDay, byPaymentMethod, and byService
      const dayTotal = report.byDay.reduce((sum, d) => sum + d.total, 0);
      const dayCount = report.byDay.reduce((sum, d) => sum + d.count, 0);
      const pmTotal = report.byPaymentMethod.reduce((sum, p) => sum + p.total, 0);
      const pmCount = report.byPaymentMethod.reduce((sum, p) => sum + p.count, 0);
      const srvTotal = report.byService.reduce((sum, s) => sum + s.total, 0);

      expect(report.transactionCount).toBe(3);
      expect(report.revenue).toBe(75500);
      expect(dayTotal).toBe(report.revenue);
      expect(dayCount).toBe(report.transactionCount);
      expect(pmTotal).toBe(report.revenue);
      expect(pmCount).toBe(report.transactionCount);
      expect(srvTotal).toBe(report.revenue);
    });

    it("rejects inverted ranges, invalid dates, and ranges exceeding 366 days", async () => {
      const api = await loadFreshApi();

      await expect(api.reportRange("2026-12-10", "2026-12-06")).rejects.toThrow(
        "Tanggal mulai harus sebelum atau sama dengan tanggal akhir.",
      );
      await expect(api.reportRange("2026-02-30", "2026-03-01")).rejects.toThrow(
        "Format tanggal tidak valid",
      );
      await expect(api.reportRange("2026-01-01", "2027-01-02")).rejects.toThrow(
        "Rentang tanggal maksimal 366 hari.",
      );

      // Boundary: exactly 366 days inclusive succeeds
      const maxRange = await api.reportRange("2026-01-01", "2027-01-01");
      expect(maxRange.byDay).toHaveLength(366);
    });
  });

  describe("backup (Phase 2)", () => {
    it("caps backupAutoList at 14 entries and generates unique names on rapid backupNow calls", async () => {
      const api = await loadFreshApi();
      const initial = await api.backupAutoList();
      expect(initial).toHaveLength(3);

      // Create 15 backups in rapid succession at the exact same timestamp
      const createdNames: string[] = [];
      for (let i = 0; i < 15; i++) {
        const entry = await api.backupNow();
        createdNames.push(entry.name);
      }

      // First 15 rapid names must all be distinct
      expect(new Set(createdNames).size).toBe(15);

      const list = await api.backupAutoList();
      expect(list).toHaveLength(14);
      expect(new Set(list.map((b) => b.name)).size).toBe(14);
    });

    it("rejects backupRestore for missing or invalid backup names and restores valid snapshots", async () => {
      const api = await loadFreshApi();

      await expect(api.backupRestore("tidak-ada.db")).rejects.toThrow(
        'File cadangan "tidak-ada.db" tidak ditemukan.',
      );
      await expect(api.backupRestore("../rahasia.db")).rejects.toThrow(
        "Nama file cadangan tidak valid.",
      );
      await expect(api.backupRestore("")).rejects.toThrow("Nama file cadangan tidak valid.");

      await api.settingsSave({
        storeName: "Toko Lama",
        storeAddress: "Jl. Lama",
        storePhone: "08111",
      });
      const snapshot = await api.backupNow();

      await api.settingsSave({
        storeName: "Toko Baru",
        storeAddress: "Jl. Baru",
        storePhone: "08222",
      });
      expect((await api.settingsGet()).storeName).toBe("Toko Baru");

      vi.setSystemTime(new Date(2026, 11, 6, 12, 5, 0));
      const info = await api.backupRestore(snapshot.name);
      expect(info.path).toContain(snapshot.name);
      expect(await api.settingsGet()).toEqual({
        storeName: "Toko Lama",
        storeAddress: "Jl. Lama",
        storePhone: "08111",
      });

      const list = await api.backupAutoList();
      expect(list.some((b) => b.name.startsWith("safety-before-restore-"))).toBe(true);
    });
  });

  describe("Google Drive backup (Phase 3 mock)", () => {
    it("starts configured and signed out, signs in after ~800ms, and blocks concurrent sign-in", async () => {
      const api = await loadFreshApi();

      const initial = await api.googleStatus();
      expect(initial).toEqual({
        configured: true,
        signedIn: false,
        email: null,
        autoBackup: false,
        lastCloudBackupAt: null,
        lastCloudError: null,
      });

      await expect(api.cloudBackupList()).rejects.toThrow(
        "Silakan masuk dengan Google terlebih dahulu.",
      );

      const signInPromise = api.googleSignIn();
      await expect(api.googleSignIn()).rejects.toThrow("Proses masuk sedang berlangsung.");

      await vi.advanceTimersByTimeAsync(800);
      const signedIn = await signInPromise;
      expect(signedIn.configured).toBe(true);
      expect(signedIn.signedIn).toBe(true);
      expect(signedIn.email).toBeTruthy();
      expect(signedIn.lastCloudBackupAt).toBeTruthy();

      const list = await api.cloudBackupList();
      expect(list.length).toBeGreaterThan(0);
      expect(list[0].name).toMatch(/^fotocopy-\d{8}-\d{6}\.db\.gz$/);

      const autoOn = await api.googleSetAutoBackup(true);
      expect(autoOn.autoBackup).toBe(true);

      const signedOut = await api.googleSignOut();
      expect(signedOut.signedIn).toBe(false);
      expect(signedOut.email).toBeNull();
    });

    it("caps cloudBackupList at 14 entries and supports restore and delete", async () => {
      const api = await loadFreshApi();

      const signInPromise = api.googleSignIn();
      await vi.advanceTimersByTimeAsync(800);
      await signInPromise;

      await api.settingsSave({
        storeName: "Toko Snapshot Cloud",
        storeAddress: "Jl. Cloud 1",
        storePhone: "08999",
      });
      const snapshot = await api.cloudBackupNow();
      expect(snapshot.name).toMatch(/^fotocopy-\d{8}-\d{6}(?:-\d+)?\.db\.gz$/);

      await api.settingsSave({
        storeName: "Toko Setelah Cloud",
        storeAddress: "Jl. Baru",
        storePhone: "08111",
      });

      const info = await api.cloudBackupRestore(snapshot.id);
      expect(info.path).toContain(snapshot.name);
      expect((await api.settingsGet()).storeName).toBe("Toko Snapshot Cloud");

      const localBackups = await api.backupAutoList();
      expect(localBackups.some((b) => b.name.startsWith("safety-before-cloud-restore-"))).toBe(
        true,
      );

      // Create 15 more cloud backups rapidly and verify cap at 14
      const createdIds: string[] = [];
      for (let i = 0; i < 15; i++) {
        vi.setSystemTime(new Date(2026, 11, 6, 12, 1, i));
        const created = await api.cloudBackupNow();
        createdIds.push(created.id);
      }
      expect(new Set(createdIds).size).toBe(15);

      const list = await api.cloudBackupList();
      expect(list).toHaveLength(14);
      expect(list[0].id).toBe(createdIds[14]);

      await api.cloudBackupDelete(list[0].id);
      const afterDelete = await api.cloudBackupList();
      expect(afterDelete).toHaveLength(13);
      await expect(api.cloudBackupDelete("tidak-ada")).rejects.toThrow(
        "Cadangan di Google Drive tidak ditemukan.",
      );
      await expect(api.cloudBackupRestore("../jahat")).rejects.toThrow(
        "ID cadangan cloud tidak valid.",
      );
    });

    it("supports ?google=unconfigured and ?google=fail query parameters in mock mode", async () => {
      vi.stubGlobal("window", { location: { search: "?google=unconfigured" } });
      const apiUnconf = await loadFreshApi();
      const statusUnconf = await apiUnconf.googleStatus();
      expect(statusUnconf.configured).toBe(false);
      expect(statusUnconf.signedIn).toBe(false);
      await expect(apiUnconf.googleSignIn()).rejects.toThrow(/belum dikonfigurasi/i);

      vi.stubGlobal("window", { location: { search: "?google=fail" } });
      const apiFail = await loadFreshApi();
      const statusFail = await apiFail.googleStatus();
      expect(statusFail.configured).toBe(true);
      expect(statusFail.signedIn).toBe(false);
      const failPromise = apiFail.googleSignIn();
      const expectation = expect(failPromise).rejects.toThrow("Masuk dibatalkan");
      await vi.advanceTimersByTimeAsync(800);
      await expectation;
      expect((await apiFail.googleStatus()).signedIn).toBe(false);
    });
  });
});
