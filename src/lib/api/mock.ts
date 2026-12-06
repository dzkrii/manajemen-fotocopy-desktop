import type { Api } from "$lib/api/types";
import type {
  BackupFile,
  BackupInfo,
  CloudBackup,
  DailyReport,
  GoogleStatus,
  PaymentMethod,
  PriceTier,
  RangeReport,
  RangeReportDay,
  Service,
  ServiceInput,
  Settings,
  SettingsInput,
  StockItem,
  StockItemInput,
  StockMoveInput,
  StockMovement,
  StockUsage,
  Transaction,
  TransactionCreateInput,
  TransactionItem,
  TransactionsFilter,
} from "$lib/types";
import {
  diffDaysInclusive,
  eachDateInRange,
  formatQty,
  parseLocalYmd,
  resolveEffectiveUnitPrice,
  toLocalDateISO,
  todayLocalISO,
} from "$lib/utils/format";

function uuid(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, (c) => {
    const r = (Math.random() * 16) | 0;
    const v = c === "x" ? r : (r & 0x3) | 0x8;
    return v.toString(16);
  });
}

function nowIso(): string {
  return new Date().toISOString();
}

function roundQty(value: number): number {
  return Math.round(value * 10000) / 10000;
}

function clone<T>(data: T): T {
  return structuredClone(data);
}

interface MockDb {
  services: Service[];
  stockItems: StockItem[];
  stockMovements: StockMovement[];
  transactions: Transaction[];
  settings: Settings;
  autoBackups: BackupFile[];
  backupSnapshots: Record<string, Settings>;
  google: GoogleStatus;
  cloudBackups: CloudBackup[];
  cloudSnapshots: Record<string, Settings>;
}

function createSeedDb(): MockDb {
  const createdAt = new Date(Date.now() - 86400_000 * 3).toISOString();
  const todayBase = new Date();
  const todayIso = (hoursAgo: number) =>
    new Date(todayBase.getTime() - hoursAgo * 3600_000).toISOString();
  const yesterdayIso = new Date(todayBase.getTime() - 86400_000).toISOString();

  const stockItems: StockItem[] = [
    {
      id: "stk-a4",
      name: "Kertas HVS A4 70gr",
      unit: "lembar",
      qty: 2400,
      minQty: 500,
      isLow: false,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "stk-f4",
      name: "Kertas HVS F4 70gr",
      unit: "lembar",
      qty: 1250,
      minQty: 500,
      isLow: false,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "stk-glossy",
      name: "Kertas Foto Glossy A4",
      unit: "lembar",
      qty: 42,
      minQty: 50,
      isLow: true,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "stk-toner-bw",
      name: "Toner Hitam Laser",
      unit: "botol",
      qty: 4,
      minQty: 2,
      isLow: false,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "stk-tinta-cmyk",
      name: "Tinta Warna CMYK",
      unit: "set",
      qty: 1.5,
      minQty: 2,
      isLow: true,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "stk-lam-a4",
      name: "Plastik Laminating A4",
      unit: "lembar",
      qty: 180,
      minQty: 50,
      isLow: false,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "stk-lakban",
      name: "Lakban Jilid Hitam",
      unit: "roll",
      qty: 8,
      minQty: 3,
      isLow: false,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "stk-spiral",
      name: "Spiral Kawat A4",
      unit: "pcs",
      qty: 35,
      minQty: 20,
      isLow: false,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "stk-map",
      name: "Map Plastik Kancing",
      unit: "pcs",
      qty: 60,
      minQty: 15,
      isLow: false,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
  ];

  const makeTier = (serviceId: string, minQty: number, price: number): PriceTier => ({
    id: uuid(),
    serviceId,
    minQty,
    price,
    createdAt,
    updatedAt: createdAt,
    deletedAt: null,
  });

  const makeUsage = (serviceId: string, stockItemId: string, qtyPerUnit: number): StockUsage => ({
    id: uuid(),
    serviceId,
    stockItemId,
    qtyPerUnit,
    createdAt,
    updatedAt: createdAt,
    deletedAt: null,
  });

  const services: Service[] = [
    {
      id: "srv-fc-a4-bw",
      name: "Fotocopy A4 Hitam Putih",
      category: "fotocopy",
      unit: "lembar",
      price: 300,
      active: true,
      tiers: [makeTier("srv-fc-a4-bw", 50, 250), makeTier("srv-fc-a4-bw", 200, 200)],
      stockUsage: [
        makeUsage("srv-fc-a4-bw", "stk-a4", 1),
        makeUsage("srv-fc-a4-bw", "stk-toner-bw", 0.001),
      ],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-fc-f4-bw",
      name: "Fotocopy F4 Hitam Putih",
      category: "fotocopy",
      unit: "lembar",
      price: 350,
      active: true,
      tiers: [makeTier("srv-fc-f4-bw", 50, 300), makeTier("srv-fc-f4-bw", 200, 250)],
      stockUsage: [
        makeUsage("srv-fc-f4-bw", "stk-f4", 1),
        makeUsage("srv-fc-f4-bw", "stk-toner-bw", 0.001),
      ],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-fc-a4-clr",
      name: "Fotocopy A4 Warna",
      category: "fotocopy",
      unit: "lembar",
      price: 1500,
      active: true,
      tiers: [makeTier("srv-fc-a4-clr", 20, 1250)],
      stockUsage: [
        makeUsage("srv-fc-a4-clr", "stk-a4", 1),
        makeUsage("srv-fc-a4-clr", "stk-tinta-cmyk", 0.003),
      ],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-pr-a4-bw",
      name: "Print A4 Hitam Putih",
      category: "print",
      unit: "lembar",
      price: 500,
      active: true,
      tiers: [makeTier("srv-pr-a4-bw", 30, 400), makeTier("srv-pr-a4-bw", 100, 300)],
      stockUsage: [
        makeUsage("srv-pr-a4-bw", "stk-a4", 1),
        makeUsage("srv-pr-a4-bw", "stk-toner-bw", 0.002),
      ],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-pr-a4-clr",
      name: "Print A4 Warna Full",
      category: "print",
      unit: "lembar",
      price: 2000,
      active: true,
      tiers: [makeTier("srv-pr-a4-clr", 20, 1750), makeTier("srv-pr-a4-clr", 50, 1500)],
      stockUsage: [
        makeUsage("srv-pr-a4-clr", "stk-a4", 1),
        makeUsage("srv-pr-a4-clr", "stk-tinta-cmyk", 0.005),
      ],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-pr-foto",
      name: "Print Foto Glossy A4",
      category: "print",
      unit: "lembar",
      price: 8000,
      active: true,
      tiers: [makeTier("srv-pr-foto", 5, 7000)],
      stockUsage: [
        makeUsage("srv-pr-foto", "stk-glossy", 1),
        makeUsage("srv-pr-foto", "stk-tinta-cmyk", 0.01),
      ],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-scan-pdf",
      name: "Scan Dokumen ke PDF",
      category: "scan",
      unit: "file",
      price: 2000,
      active: true,
      tiers: [makeTier("srv-scan-pdf", 10, 1500)],
      stockUsage: [],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-jilid-lakban",
      name: "Jilid Lakban Biasa",
      category: "jilid",
      unit: "jilid",
      price: 4000,
      active: true,
      tiers: [],
      stockUsage: [makeUsage("srv-jilid-lakban", "stk-lakban", 0.05)],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-jilid-spiral",
      name: "Jilid Spiral Kawat",
      category: "jilid",
      unit: "jilid",
      price: 12000,
      active: true,
      tiers: [makeTier("srv-jilid-spiral", 5, 10000)],
      stockUsage: [makeUsage("srv-jilid-spiral", "stk-spiral", 1)],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-laminating",
      name: "Laminating A4 / KTP",
      category: "laminating",
      unit: "lembar",
      price: 4000,
      active: true,
      tiers: [makeTier("srv-laminating", 10, 3500)],
      stockUsage: [makeUsage("srv-laminating", "stk-lam-a4", 1)],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-atk-map",
      name: "Map Plastik Kancing",
      category: "atk",
      unit: "pcs",
      price: 5000,
      active: true,
      tiers: [makeTier("srv-atk-map", 10, 4500)],
      stockUsage: [makeUsage("srv-atk-map", "stk-map", 1)],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-jasa-edit",
      name: "Jasa Edit & Layout Dokumen",
      category: "lainnya",
      unit: "file",
      price: 10000,
      active: true,
      tiers: [],
      stockUsage: [],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: "srv-nonaktif",
      name: "Print Kertas Kalkir A3 (Arsip)",
      category: "print",
      unit: "lembar",
      price: 6000,
      active: false,
      tiers: [],
      stockUsage: [],
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
  ];

  const todayStamp = todayLocalISO().replaceAll("-", "");
  const yestStamp = toLocalDateISO(yesterdayIso).replaceAll("-", "");
  const t1Time = todayIso(2);
  const t2Time = todayIso(1);

  const transactions: Transaction[] = [
    {
      id: "trx-seed-1",
      number: `TRX-${todayStamp}-0001`,
      total: 37500,
      paid: 50000,
      change: 12500,
      paymentMethod: "tunai",
      customerName: "Budi Santoso",
      note: "Skripsi Bab 1-3 + jilid",
      status: "selesai",
      createdAt: t1Time,
      updatedAt: t1Time,
      deletedAt: null,
      items: [
        {
          id: "trxi-seed-1a",
          transactionId: "trx-seed-1",
          serviceId: "srv-pr-a4-bw",
          nameSnapshot: "Print A4 Hitam Putih",
          unitSnapshot: "lembar",
          qty: 60,
          unitPrice: 400,
          subtotal: 24000,
          createdAt: t1Time,
          updatedAt: t1Time,
          deletedAt: null,
        },
        {
          id: "trxi-seed-1b",
          transactionId: "trx-seed-1",
          serviceId: "srv-jilid-spiral",
          nameSnapshot: "Jilid Spiral Kawat",
          unitSnapshot: "jilid",
          qty: 1,
          unitPrice: 12000,
          subtotal: 12000,
          createdAt: t1Time,
          updatedAt: t1Time,
          deletedAt: null,
        },
        {
          id: "trxi-seed-1c",
          transactionId: "trx-seed-1",
          serviceId: "srv-fc-a4-clr",
          nameSnapshot: "Fotocopy A4 Warna",
          unitSnapshot: "lembar",
          qty: 1,
          unitPrice: 1500,
          subtotal: 1500,
          createdAt: t1Time,
          updatedAt: t1Time,
          deletedAt: null,
        },
      ],
    },
    {
      id: "trx-seed-2",
      number: `TRX-${todayStamp}-0002`,
      total: 40000,
      paid: 40000,
      change: 0,
      paymentMethod: "qris",
      customerName: "Rina Wijaya",
      note: null,
      status: "selesai",
      createdAt: t2Time,
      updatedAt: t2Time,
      deletedAt: null,
      items: [
        {
          id: "trxi-seed-2a",
          transactionId: "trx-seed-2",
          serviceId: "srv-fc-a4-bw",
          nameSnapshot: "Fotocopy A4 Hitam Putih",
          unitSnapshot: "lembar",
          qty: 200,
          unitPrice: 200,
          subtotal: 40000,
          createdAt: t2Time,
          updatedAt: t2Time,
          deletedAt: null,
        },
      ],
    },
    {
      id: "trx-seed-3",
      number: `TRX-${yestStamp}-0001`,
      total: 18000,
      paid: 20000,
      change: 2000,
      paymentMethod: "transfer",
      customerName: "Koperasi Maju",
      note: null,
      status: "selesai",
      createdAt: yesterdayIso,
      updatedAt: yesterdayIso,
      deletedAt: null,
      items: [
        {
          id: "trxi-seed-3a",
          transactionId: "trx-seed-3",
          serviceId: "srv-scan-pdf",
          nameSnapshot: "Scan Dokumen ke PDF",
          unitSnapshot: "file",
          qty: 12,
          unitPrice: 1500,
          subtotal: 18000,
          createdAt: yesterdayIso,
          updatedAt: yesterdayIso,
          deletedAt: null,
        },
      ],
    },
  ];

  const stockMovements: StockMovement[] = [
    {
      id: uuid(),
      stockItemId: "stk-a4",
      type: "in",
      qty: 2500,
      note: "Restok awal minggu (5 rim)",
      transactionId: null,
      createdAt,
      updatedAt: createdAt,
      deletedAt: null,
    },
    {
      id: uuid(),
      stockItemId: "stk-a4",
      type: "out",
      qty: 60,
      note: `Transaksi TRX-${todayStamp}-0001`,
      transactionId: "trx-seed-1",
      createdAt: t1Time,
      updatedAt: t1Time,
      deletedAt: null,
    },
    {
      id: uuid(),
      stockItemId: "stk-a4",
      type: "out",
      qty: 200,
      note: `Transaksi TRX-${todayStamp}-0002`,
      transactionId: "trx-seed-2",
      createdAt: t2Time,
      updatedAt: t2Time,
      deletedAt: null,
    },
  ];

  const pad2 = (n: number) => String(n).padStart(2, "0");
  const formatBackupStamp = (d: Date) =>
    `${d.getFullYear()}${pad2(d.getMonth() + 1)}${pad2(d.getDate())}-${pad2(d.getHours())}${pad2(d.getMinutes())}`;

  const autoBackups: BackupFile[] = [1, 2, 3].map((daysAgo) => {
    const d = new Date(todayBase.getTime() - daysAgo * 86400_000);
    d.setHours(8, 15, 0, 0);
    return {
      name: `auto-backup-${formatBackupStamp(d)}.db`,
      sizeBytes: 148_480 + (3 - daysAgo) * 4_096,
      createdAt: d.toISOString(),
    };
  });

  const cloudBackups: CloudBackup[] = [1, 2, 3].map((daysAgo, idx) => {
    const d = new Date(todayBase.getTime() - daysAgo * 86400_000);
    d.setHours(17, 30, 0, 0);
    const stamp = `${d.getFullYear()}${pad2(d.getMonth() + 1)}${pad2(d.getDate())}-${pad2(d.getHours())}${pad2(d.getMinutes())}${pad2(d.getSeconds())}`;
    return {
      id: `cloud-seed-${idx + 1}`,
      name: `fotocopy-${stamp}.db.gz`,
      sizeBytes: 64_512 + (3 - daysAgo) * 2_048,
      createdAt: d.toISOString(),
    };
  });

  return {
    services,
    stockItems,
    stockMovements,
    transactions,
    settings: {
      storeName: "Toko Fotocopy",
      storeAddress: "",
      storePhone: "",
    },
    autoBackups,
    backupSnapshots: {},
    google: {
      configured: true,
      signedIn: false,
      email: null,
      autoBackup: false,
      lastCloudBackupAt: null,
      lastCloudError: null,
    },
    cloudBackups,
    cloudSnapshots: {},
  };
}

const db: MockDb = createSeedDb();
let googleSignInPending = false;
let googleQueryApplied = false;

function getGoogleMockParam(): string | null {
  if (typeof window === "undefined" || !window.location?.search) {
    return null;
  }
  return new URLSearchParams(window.location.search).get("google");
}

function applyInitialGoogleQueryState() {
  if (googleQueryApplied) return;
  googleQueryApplied = true;
  const mode = getGoogleMockParam();
  if (mode === "unconfigured") {
    db.google.configured = false;
    db.google.signedIn = false;
    db.google.email = null;
  } else if (mode === "signedin") {
    db.google.configured = true;
    db.google.signedIn = true;
    db.google.email = "toko.berkah@example.com";
    db.google.autoBackup = true;
    db.google.lastCloudBackupAt = db.cloudBackups[0]?.createdAt ?? null;
  } else if (mode === "cloud-error") {
    db.google.configured = true;
    db.google.signedIn = true;
    db.google.email = "toko.berkah@example.com";
    db.google.autoBackup = true;
    db.google.lastCloudBackupAt = db.cloudBackups[0]?.createdAt ?? null;
    db.google.lastCloudError = "Cadangan otomatis gagal karena koneksi internet terputus.";
  } else if (mode === "empty") {
    db.google.configured = true;
    db.google.signedIn = true;
    db.google.email = "toko.berkah@example.com";
    db.google.autoBackup = false;
    db.google.lastCloudBackupAt = null;
    db.cloudBackups = [];
  }
}

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function uniqueCloudBackupName(date: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  const stamp = `${date.getFullYear()}${p(date.getMonth() + 1)}${p(date.getDate())}-${p(date.getHours())}${p(date.getMinutes())}${p(date.getSeconds())}`;
  const base = `fotocopy-${stamp}`;
  if (!db.cloudBackups.some((b) => b.name === `${base}.db.gz`)) {
    return `${base}.db.gz`;
  }
  let suffix = 2;
  while (db.cloudBackups.some((b) => b.name === `${base}-${suffix}.db.gz`)) {
    suffix += 1;
  }
  return `${base}-${suffix}.db.gz`;
}

function uniqueBackupName(prefix: string, date: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  const stamp = `${date.getFullYear()}${p(date.getMonth() + 1)}${p(date.getDate())}-${p(date.getHours())}${p(date.getMinutes())}${p(date.getSeconds())}`;
  const base = `${prefix}-${stamp}`;
  if (!db.autoBackups.some((b) => b.name === `${base}.db`)) {
    return `${base}.db`;
  }
  let suffix = 2;
  while (db.autoBackups.some((b) => b.name === `${base}-${suffix}.db`)) {
    suffix += 1;
  }
  return `${base}-${suffix}.db`;
}

function nextTransactionNumber(dateYmd: string): string {
  const stamp = dateYmd.replaceAll("-", "");
  const prefix = `TRX-${stamp}-`;
  let maxSeq = 0;
  for (const trx of db.transactions) {
    if (trx.number.startsWith(prefix)) {
      const parsed = Number.parseInt(trx.number.slice(prefix.length), 10);
      if (Number.isFinite(parsed) && parsed > maxSeq) {
        maxSeq = parsed;
      }
    }
  }
  return `${prefix}${String(maxSeq + 1).padStart(4, "0")}`;
}

function findActiveStockItem(id: string): StockItem {
  const item = db.stockItems.find((s) => s.id === id && !s.deletedAt);
  if (!item) {
    throw new Error("Item stok tidak ditemukan.");
  }
  return item;
}

export const mockApi: Api = {
  async servicesList(includeInactive: boolean): Promise<Service[]> {
    const list = db.services
      .filter((s) => !s.deletedAt && (includeInactive || s.active))
      .map((s) => ({
        ...s,
        tiers: [...s.tiers].sort((a, b) => a.minQty - b.minQty),
      }))
      .sort((a, b) => a.name.localeCompare(b.name, "id-ID"));
    return clone(list);
  },

  async serviceSave(input: ServiceInput): Promise<Service> {
    const name = input.name.trim();
    if (!name) {
      throw new Error("Nama layanan wajib diisi.");
    }
    if (!Number.isFinite(input.price) || input.price < 0) {
      throw new Error("Harga layanan tidak valid.");
    }

    const now = nowIso();
    const serviceId = input.id || uuid();

    const tiers: PriceTier[] = input.tiers
      .filter((t) => t.minQty > 0 && t.price >= 0)
      .map((t) => ({
        id: uuid(),
        serviceId,
        minQty: Math.round(t.minQty),
        price: Math.round(t.price),
        createdAt: now,
        updatedAt: now,
        deletedAt: null,
      }))
      .sort((a, b) => a.minQty - b.minQty);

    const stockUsage: StockUsage[] = input.stockUsage
      .filter((u) => u.stockItemId && u.qtyPerUnit > 0)
      .map((u) => ({
        id: uuid(),
        serviceId,
        stockItemId: u.stockItemId,
        qtyPerUnit: roundQty(u.qtyPerUnit),
        createdAt: now,
        updatedAt: now,
        deletedAt: null,
      }));

    const existingIdx = input.id
      ? db.services.findIndex((s) => s.id === input.id && !s.deletedAt)
      : -1;

    if (existingIdx >= 0) {
      const updated: Service = {
        ...db.services[existingIdx],
        name,
        category: input.category,
        unit: input.unit,
        price: Math.round(input.price),
        active: Boolean(input.active),
        tiers,
        stockUsage,
        updatedAt: now,
      };
      db.services[existingIdx] = updated;
      return clone(updated);
    }

    const created: Service = {
      id: serviceId,
      name,
      category: input.category,
      unit: input.unit,
      price: Math.round(input.price),
      active: Boolean(input.active),
      tiers,
      stockUsage,
      createdAt: now,
      updatedAt: now,
      deletedAt: null,
    };
    db.services.push(created);
    return clone(created);
  },

  async serviceDelete(id: string): Promise<void> {
    const existing = db.services.find((s) => s.id === id && !s.deletedAt);
    if (!existing) {
      throw new Error("Layanan tidak ditemukan.");
    }
    const now = nowIso();
    existing.deletedAt = now;
    existing.updatedAt = now;
  },

  async stockList(): Promise<StockItem[]> {
    const list = db.stockItems
      .filter((s) => !s.deletedAt)
      .map((s) => ({
        ...s,
        isLow: s.qty <= s.minQty,
      }))
      .sort((a, b) => {
        if (a.isLow !== b.isLow) return a.isLow ? -1 : 1;
        return a.name.localeCompare(b.name, "id-ID");
      });
    return clone(list);
  },

  async stockSave(input: StockItemInput): Promise<StockItem> {
    const name = input.name.trim();
    const unit = input.unit.trim();
    if (!name) throw new Error("Nama barang stok wajib diisi.");
    if (!unit) throw new Error("Satuan stok wajib diisi.");
    if (!Number.isFinite(input.minQty) || input.minQty < 0) {
      throw new Error("Batas minimum stok tidak boleh negatif.");
    }

    const now = nowIso();
    const minQty = roundQty(input.minQty);

    if (input.id) {
      // Pada item yang sudah ada, qty diabaikan; perubahan stok hanya lewat stock_move.
      const existing = findActiveStockItem(input.id);
      existing.name = name;
      existing.unit = unit;
      existing.minQty = minQty;
      existing.isLow = existing.qty <= minQty;
      existing.updatedAt = now;
      return clone(existing);
    }

    if (!Number.isFinite(input.qty) || input.qty < 0) {
      throw new Error("Jumlah stok awal tidak boleh negatif.");
    }

    const qty = roundQty(input.qty);
    const created: StockItem = {
      id: uuid(),
      name,
      unit,
      qty,
      minQty,
      isLow: qty <= minQty,
      createdAt: now,
      updatedAt: now,
      deletedAt: null,
    };
    db.stockItems.push(created);
    if (qty > 0) {
      db.stockMovements.unshift({
        id: uuid(),
        stockItemId: created.id,
        type: "in",
        qty,
        note: "Stok awal",
        transactionId: null,
        createdAt: now,
        updatedAt: now,
        deletedAt: null,
      });
    }
    return clone(created);
  },

  async stockDelete(id: string): Promise<void> {
    const existing = findActiveStockItem(id);
    const now = nowIso();
    existing.deletedAt = now;
    existing.updatedAt = now;
  },

  async stockMove(input: StockMoveInput): Promise<StockItem> {
    const item = findActiveStockItem(input.stockItemId);
    if (!Number.isFinite(input.qty)) {
      throw new Error("Jumlah pergerakan stok tidak valid.");
    }

    const now = nowIso();
    let newQty = item.qty;
    let movementQty = roundQty(input.qty);

    if (input.type === "in") {
      if (input.qty <= 0) throw new Error("Jumlah barang masuk harus lebih dari 0.");
      movementQty = roundQty(input.qty);
      newQty = roundQty(item.qty + movementQty);
    } else if (input.type === "out") {
      if (input.qty <= 0) throw new Error("Jumlah barang keluar harus lebih dari 0.");
      movementQty = roundQty(input.qty);
      if (roundQty(item.qty - movementQty) < 0) {
        throw new Error(
          `Stok "${item.name}" tidak mencukupi (tersedia ${formatQty(item.qty)} ${item.unit}, diminta ${formatQty(movementQty)} ${item.unit}).`,
        );
      }
      newQty = roundQty(item.qty - movementQty);
    } else if (input.type === "adjust") {
      if (input.qty < 0) throw new Error("Stok fisik baru tidak boleh negatif.");
      newQty = roundQty(input.qty);
      movementQty = roundQty(newQty - item.qty);
    }

    item.qty = newQty;
    item.isLow = newQty <= item.minQty;
    item.updatedAt = now;

    db.stockMovements.unshift({
      id: uuid(),
      stockItemId: item.id,
      type: input.type,
      qty: movementQty,
      note: input.note?.trim() ? input.note.trim() : null,
      transactionId: null,
      createdAt: now,
      updatedAt: now,
      deletedAt: null,
    });

    return clone(item);
  },

  async stockMovementsList(stockItemId?: string, limit?: number): Promise<StockMovement[]> {
    let list = db.stockMovements.filter(
      (m) => !m.deletedAt && (!stockItemId || m.stockItemId === stockItemId),
    );
    list = [...list].sort((a, b) => b.createdAt.localeCompare(a.createdAt));
    if (limit && limit > 0) {
      list = list.slice(0, limit);
    }
    return clone(list);
  },

  async transactionCreate(input: TransactionCreateInput): Promise<Transaction> {
    if (!input.items || input.items.length === 0) {
      throw new Error("Keranjang transaksi masih kosong.");
    }

    const now = nowIso();
    const trxId = uuid();
    const trxNumber = nextTransactionNumber(todayLocalISO());

    const resolvedItems: TransactionItem[] = [];
    const stockDeductions: { stockItem: StockItem; amount: number }[] = [];
    let total = 0;

    for (const reqItem of input.items) {
      const qty = Math.round(reqItem.qty);
      if (!Number.isFinite(qty) || qty <= 0) {
        throw new Error("Jumlah layanan harus minimal 1.");
      }

      const service = db.services.find(
        (s) => s.id === reqItem.serviceId && !s.deletedAt && s.active,
      );
      if (!service) {
        throw new Error("Layanan tidak ditemukan atau tidak aktif.");
      }

      const { unitPrice } = resolveEffectiveUnitPrice(service, qty);
      const subtotal = unitPrice * qty;
      total += subtotal;

      resolvedItems.push({
        id: uuid(),
        transactionId: trxId,
        serviceId: service.id,
        nameSnapshot: service.name,
        unitSnapshot: service.unit,
        qty,
        unitPrice,
        subtotal,
        createdAt: now,
        updatedAt: now,
        deletedAt: null,
      });

      for (const usage of service.stockUsage) {
        const stockItem = db.stockItems.find((s) => s.id === usage.stockItemId && !s.deletedAt);
        if (stockItem) {
          stockDeductions.push({
            stockItem,
            amount: roundQty(usage.qtyPerUnit * qty),
          });
        }
      }
    }

    const paid = Math.round(input.paid);
    if (!Number.isFinite(paid) || paid < total) {
      throw new Error("Nominal pembayaran kurang dari total transaksi.");
    }

    // Validate aggregated stock availability before mutating (stock cannot go negative)
    const aggregatedDeductions = new Map<string, { stockItem: StockItem; amount: number }>();
    for (const { stockItem, amount } of stockDeductions) {
      if (amount <= 0) continue;
      const existing = aggregatedDeductions.get(stockItem.id);
      if (existing) {
        existing.amount = roundQty(existing.amount + amount);
      } else {
        aggregatedDeductions.set(stockItem.id, { stockItem, amount });
      }
    }

    for (const { stockItem, amount } of aggregatedDeductions.values()) {
      if (roundQty(stockItem.qty - amount) < 0) {
        throw new Error(
          `Stok "${stockItem.name}" tidak mencukupi (tersedia ${formatQty(stockItem.qty)} ${stockItem.unit}, dibutuhkan ${formatQty(amount)} ${stockItem.unit}).`,
        );
      }
    }

    // Apply stock deductions
    for (const { stockItem, amount } of aggregatedDeductions.values()) {
      stockItem.qty = roundQty(stockItem.qty - amount);
      stockItem.isLow = stockItem.qty <= stockItem.minQty;
      stockItem.updatedAt = now;

      db.stockMovements.unshift({
        id: uuid(),
        stockItemId: stockItem.id,
        type: "out",
        qty: amount,
        note: `Transaksi ${trxNumber}`,
        transactionId: trxId,
        createdAt: now,
        updatedAt: now,
        deletedAt: null,
      });
    }

    const transaction: Transaction = {
      id: trxId,
      number: trxNumber,
      total,
      paid,
      change: paid - total,
      paymentMethod: input.paymentMethod,
      customerName: input.customerName?.trim() ? input.customerName.trim() : null,
      note: input.note?.trim() ? input.note.trim() : null,
      status: "selesai",
      items: resolvedItems,
      createdAt: now,
      updatedAt: now,
      deletedAt: null,
    };

    db.transactions.unshift(transaction);
    return clone(transaction);
  },

  async transactionsList(filter: TransactionsFilter = {}): Promise<Transaction[]> {
    let list = db.transactions.filter((t) => {
      if (t.deletedAt) return false;
      const localDate = toLocalDateISO(t.createdAt);
      if (filter.dateFrom && localDate < filter.dateFrom) return false;
      if (filter.dateTo && localDate > filter.dateTo) return false;
      if (filter.status && t.status !== filter.status) return false;
      return true;
    });

    list = [...list].sort((a, b) => b.createdAt.localeCompare(a.createdAt));
    if (filter.limit && filter.limit > 0) {
      list = list.slice(0, filter.limit);
    }

    return clone(list);
  },

  async transactionGet(id: string): Promise<Transaction> {
    const trx = db.transactions.find((t) => t.id === id && !t.deletedAt);
    if (!trx) {
      throw new Error("Transaksi tidak ditemukan.");
    }
    return clone(trx);
  },

  async transactionVoid(id: string, reason?: string): Promise<Transaction> {
    const trx = db.transactions.find((t) => t.id === id && !t.deletedAt);
    if (!trx) {
      throw new Error("Transaksi tidak ditemukan.");
    }
    if (trx.status === "batal") {
      throw new Error("Transaksi sudah dibatalkan sebelumnya.");
    }

    const now = nowIso();
    trx.status = "batal";
    if (reason?.trim()) {
      trx.note = trx.note
        ? `${trx.note} | Batal: ${reason.trim()}`
        : `Batal: ${reason.trim()}`;
    }
    trx.updatedAt = now;

    // Restore stock for each recorded 'out' movement tied to this transaction
    const outMovements = db.stockMovements.filter(
      (m) => !m.deletedAt && m.transactionId === trx.id && m.type === "out",
    );

    for (const movement of outMovements) {
      const stockItem = db.stockItems.find((s) => s.id === movement.stockItemId && !s.deletedAt);
      if (stockItem) {
        stockItem.qty = roundQty(stockItem.qty + movement.qty);
        stockItem.isLow = stockItem.qty <= stockItem.minQty;
        stockItem.updatedAt = now;

        db.stockMovements.unshift({
          id: uuid(),
          stockItemId: stockItem.id,
          type: "in",
          qty: movement.qty,
          note: `Pembatalan ${trx.number}${reason?.trim() ? ` (${reason.trim()})` : ""}`,
          transactionId: trx.id,
          createdAt: now,
          updatedAt: now,
          deletedAt: null,
        });
      }
    }

    return clone(trx);
  },

  async reportDaily(date: string): Promise<DailyReport> {
    const completed = db.transactions.filter(
      (t) => !t.deletedAt && t.status === "selesai" && toLocalDateISO(t.createdAt) === date,
    );

    let revenue = 0;
    const paymentMap = new Map<PaymentMethod, { count: number; total: number }>([
      ["tunai", { count: 0, total: 0 }],
      ["transfer", { count: 0, total: 0 }],
      ["qris", { count: 0, total: 0 }],
    ]);
    const serviceMap = new Map<string, { serviceId: string; name: string; qty: number; total: number }>();

    for (const trx of completed) {
      revenue += trx.total;

      const pm = paymentMap.get(trx.paymentMethod) ?? { count: 0, total: 0 };
      pm.count += 1;
      pm.total += trx.total;
      paymentMap.set(trx.paymentMethod, pm);

      for (const item of trx.items ?? []) {
        const entry = serviceMap.get(item.serviceId) ?? {
          serviceId: item.serviceId,
          name: item.nameSnapshot,
          qty: 0,
          total: 0,
        };
        entry.qty += item.qty;
        entry.total += item.subtotal;
        serviceMap.set(item.serviceId, entry);
      }
    }

    const byPaymentMethod = Array.from(paymentMap.entries()).map(([method, stats]) => ({
      method,
      count: stats.count,
      total: stats.total,
    }));

    const byService = Array.from(serviceMap.values()).sort((a, b) => b.total - a.total);
    const lowStock = (await mockApi.stockList()).filter((s) => s.isLow);

    return clone({
      date,
      transactionCount: completed.length,
      revenue,
      byPaymentMethod,
      byService,
      lowStock,
    });
  },

  async reportRange(dateFrom: string, dateTo: string): Promise<RangeReport> {
    if (!parseLocalYmd(dateFrom) || !parseLocalYmd(dateTo)) {
      throw new Error("Format tanggal tidak valid. Gunakan format YYYY-MM-DD.");
    }
    const dayCount = diffDaysInclusive(dateFrom, dateTo);
    if (!Number.isFinite(dayCount) || dayCount < 1) {
      throw new Error("Tanggal mulai harus sebelum atau sama dengan tanggal akhir.");
    }
    if (dayCount > 366) {
      throw new Error("Rentang tanggal maksimal 366 hari.");
    }

    const dates = eachDateInRange(dateFrom, dateTo);
    const dayMap = new Map<string, RangeReportDay>();
    for (const d of dates) {
      dayMap.set(d, { date: d, count: 0, total: 0 });
    }

    const completed = db.transactions.filter((t) => {
      if (t.deletedAt || t.status !== "selesai") return false;
      const localDate = toLocalDateISO(t.createdAt);
      return localDate >= dateFrom && localDate <= dateTo;
    });

    let revenue = 0;
    const paymentMap = new Map<PaymentMethod, { count: number; total: number }>([
      ["tunai", { count: 0, total: 0 }],
      ["transfer", { count: 0, total: 0 }],
      ["qris", { count: 0, total: 0 }],
    ]);
    const serviceMap = new Map<
      string,
      { serviceId: string; name: string; qty: number; total: number }
    >();

    for (const trx of completed) {
      revenue += trx.total;
      const localDate = toLocalDateISO(trx.createdAt);
      const dayEntry = dayMap.get(localDate);
      if (dayEntry) {
        dayEntry.count += 1;
        dayEntry.total += trx.total;
      }

      const pm = paymentMap.get(trx.paymentMethod) ?? { count: 0, total: 0 };
      pm.count += 1;
      pm.total += trx.total;
      paymentMap.set(trx.paymentMethod, pm);

      for (const item of trx.items ?? []) {
        const entry = serviceMap.get(item.serviceId) ?? {
          serviceId: item.serviceId,
          name: item.nameSnapshot,
          qty: 0,
          total: 0,
        };
        entry.qty += item.qty;
        entry.total += item.subtotal;
        serviceMap.set(item.serviceId, entry);
      }
    }

    return clone({
      dateFrom,
      dateTo,
      transactionCount: completed.length,
      revenue,
      byDay: Array.from(dayMap.values()),
      byPaymentMethod: Array.from(paymentMap.entries()).map(([method, stats]) => ({
        method,
        count: stats.count,
        total: stats.total,
      })),
      byService: Array.from(serviceMap.values()).sort((a, b) => b.total - a.total),
    });
  },

  async settingsGet(): Promise<Settings> {
    return clone(db.settings);
  },

  async settingsSave(input: SettingsInput): Promise<Settings> {
    const storeName = input.storeName.trim();
    if (!storeName) {
      throw new Error("Nama toko wajib diisi.");
    }
    db.settings = {
      storeName,
      storeAddress: (input.storeAddress ?? "").trim(),
      storePhone: (input.storePhone ?? "").trim(),
    };
    return clone(db.settings);
  },

  async backupExportDialog(): Promise<BackupInfo | null> {
    const now = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    const stamp = `${now.getFullYear()}${p(now.getMonth() + 1)}${p(now.getDate())}-${p(now.getHours())}${p(now.getMinutes())}`;
    return {
      path: `C:\\Users\\Kasir\\Documents\\fotocopy-backup-${stamp}.db`,
      sizeBytes: 156_672 + db.transactions.length * 512,
      createdAt: now.toISOString(),
    };
  },

  async backupImportDialog(): Promise<BackupInfo | null> {
    const now = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    const stamp = `${now.getFullYear()}${p(now.getMonth() + 1)}${p(now.getDate())}-${p(now.getHours())}${p(now.getMinutes())}${p(now.getSeconds())}`;
    const safetyName = uniqueBackupName("safety-before-import", now);
    db.backupSnapshots[safetyName] = clone(db.settings);
    db.autoBackups.unshift({
      name: safetyName,
      sizeBytes: 156_672 + db.transactions.length * 512,
      createdAt: now.toISOString(),
    });
    db.autoBackups = db.autoBackups.slice(0, 14);
    return {
      path: `C:\\Users\\Kasir\\Documents\\fotocopy-import-${stamp}.db`,
      sizeBytes: 162_816,
      createdAt: now.toISOString(),
    };
  },

  async backupAutoList(): Promise<BackupFile[]> {
    const sorted = [...db.autoBackups].sort((a, b) =>
      b.createdAt.localeCompare(a.createdAt),
    );
    return clone(sorted);
  },

  async backupNow(): Promise<BackupFile> {
    const now = new Date();
    const entry: BackupFile = {
      name: uniqueBackupName("manual-backup", now),
      sizeBytes: 156_672 + db.transactions.length * 512,
      createdAt: now.toISOString(),
    };
    db.backupSnapshots[entry.name] = clone(db.settings);
    db.autoBackups.unshift(entry);
    db.autoBackups = db.autoBackups.slice(0, 14);
    return clone(entry);
  },

  async backupRestore(name: string): Promise<BackupInfo> {
    if (!name || name.includes("/") || name.includes("\\") || name.includes("..")) {
      throw new Error("Nama file cadangan tidak valid.");
    }
    const target = db.autoBackups.find((b) => b.name === name);
    if (!target) {
      throw new Error(`File cadangan "${name}" tidak ditemukan.`);
    }

    const now = new Date();
    const safetyName = uniqueBackupName("safety-before-restore", now);
    const currentSnapshot = clone(db.settings);

    const restoredSettings = db.backupSnapshots[name];
    if (restoredSettings) {
      db.settings = clone(restoredSettings);
    }

    db.backupSnapshots[safetyName] = currentSnapshot;
    db.autoBackups.unshift({
      name: safetyName,
      sizeBytes: 156_672 + db.transactions.length * 512,
      createdAt: now.toISOString(),
    });
    db.autoBackups = db.autoBackups.slice(0, 14);

    return {
      path: `<AppData>/backups/${target.name}`,
      sizeBytes: target.sizeBytes,
      createdAt: now.toISOString(),
    };
  },

  async googleStatus(): Promise<GoogleStatus> {
    applyInitialGoogleQueryState();
    const mode = getGoogleMockParam();
    if (mode === "offline" || mode === "error") {
      throw new Error("Tidak dapat memuat status Google Drive. Periksa koneksi Anda.");
    }
    return clone(db.google);
  },

  async googleSignIn(): Promise<GoogleStatus> {
    applyInitialGoogleQueryState();
    if (googleSignInPending) {
      throw new Error("Proses masuk sedang berlangsung.");
    }
    if (!db.google.configured) {
      throw new Error("Fitur cadangan Google Drive belum dikonfigurasi pada versi ini.");
    }

    googleSignInPending = true;
    try {
      await delay(800);
      const mode = getGoogleMockParam();
      if (mode === "unconfigured") {
        db.google.configured = false;
        throw new Error("Fitur cadangan Google Drive belum dikonfigurasi pada versi ini.");
      }
      if (mode === "fail" || mode === "denied") {
        throw new Error("Masuk dibatalkan");
      }
      if (mode === "timeout") {
        throw new Error("Waktu masuk habis");
      }
      if (mode === "offline" || mode === "error") {
        throw new Error("Gagal terhubung ke Google. Periksa koneksi internet Anda.");
      }

      db.google.signedIn = true;
      db.google.email = "toko.berkah@example.com";
      db.google.lastCloudError = null;
      if (!db.google.lastCloudBackupAt && db.cloudBackups.length > 0) {
        db.google.lastCloudBackupAt = db.cloudBackups[0].createdAt;
      }
      return clone(db.google);
    } finally {
      googleSignInPending = false;
    }
  },

  async googleSignOut(): Promise<GoogleStatus> {
    applyInitialGoogleQueryState();
    db.google.signedIn = false;
    db.google.email = null;
    db.google.lastCloudError = null;
    return clone(db.google);
  },

  async googleSetAutoBackup(enabled: boolean): Promise<GoogleStatus> {
    applyInitialGoogleQueryState();
    if (!db.google.configured) {
      throw new Error("Fitur cadangan Google Drive belum dikonfigurasi pada versi ini.");
    }
    if (!db.google.signedIn) {
      throw new Error("Silakan masuk dengan Google terlebih dahulu.");
    }
    db.google.autoBackup = Boolean(enabled);
    return clone(db.google);
  },

  async cloudBackupNow(): Promise<CloudBackup> {
    applyInitialGoogleQueryState();
    if (!db.google.configured) {
      throw new Error("Fitur cadangan Google Drive belum dikonfigurasi pada versi ini.");
    }
    if (!db.google.signedIn) {
      throw new Error("Silakan masuk dengan Google terlebih dahulu.");
    }
    const mode = getGoogleMockParam();
    if (mode === "offline" || mode === "error") {
      throw new Error("Gagal mengunggah cadangan ke Google Drive. Periksa koneksi internet Anda.");
    }

    const now = new Date();
    const entry: CloudBackup = {
      id: `cloud-${uuid()}`,
      name: uniqueCloudBackupName(now),
      sizeBytes: 68_608 + db.transactions.length * 256,
      createdAt: now.toISOString(),
    };
    db.cloudSnapshots[entry.id] = clone(db.settings);
    db.cloudBackups.unshift(entry);
    db.cloudBackups = db.cloudBackups
      .sort((a, b) => b.createdAt.localeCompare(a.createdAt))
      .slice(0, 14);
    db.google.lastCloudBackupAt = entry.createdAt;
    db.google.lastCloudError = null;
    return clone(entry);
  },

  async cloudBackupList(): Promise<CloudBackup[]> {
    applyInitialGoogleQueryState();
    if (!db.google.configured) {
      throw new Error("Fitur cadangan Google Drive belum dikonfigurasi pada versi ini.");
    }
    if (!db.google.signedIn) {
      throw new Error("Silakan masuk dengan Google terlebih dahulu.");
    }
    const mode = getGoogleMockParam();
    if (mode === "offline" || mode === "error") {
      throw new Error("Gagal memuat daftar cadangan dari Google Drive. Periksa koneksi internet Anda.");
    }
    const sorted = [...db.cloudBackups].sort((a, b) =>
      b.createdAt.localeCompare(a.createdAt),
    );
    return clone(sorted);
  },

  async cloudBackupRestore(id: string): Promise<BackupInfo> {
    applyInitialGoogleQueryState();
    if (!db.google.configured) {
      throw new Error("Fitur cadangan Google Drive belum dikonfigurasi pada versi ini.");
    }
    if (!db.google.signedIn) {
      throw new Error("Silakan masuk dengan Google terlebih dahulu.");
    }
    if (!id || id.includes("/") || id.includes("\\") || id.includes("..")) {
      throw new Error("ID cadangan cloud tidak valid.");
    }
    const target = db.cloudBackups.find((b) => b.id === id);
    if (!target) {
      throw new Error("Cadangan di Google Drive tidak ditemukan.");
    }

    const now = new Date();
    const safetyName = uniqueBackupName("safety-before-cloud-restore", now);
    const currentSnapshot = clone(db.settings);

    const restoredSettings = db.cloudSnapshots[id];
    if (restoredSettings) {
      db.settings = clone(restoredSettings);
    }

    db.backupSnapshots[safetyName] = currentSnapshot;
    db.autoBackups.unshift({
      name: safetyName,
      sizeBytes: 156_672 + db.transactions.length * 512,
      createdAt: now.toISOString(),
    });
    db.autoBackups = db.autoBackups.slice(0, 14);

    return {
      path: `Google Drive/${target.name}`,
      sizeBytes: target.sizeBytes,
      createdAt: now.toISOString(),
    };
  },

  async cloudBackupDelete(id: string): Promise<void> {
    applyInitialGoogleQueryState();
    if (!db.google.configured) {
      throw new Error("Fitur cadangan Google Drive belum dikonfigurasi pada versi ini.");
    }
    if (!db.google.signedIn) {
      throw new Error("Silakan masuk dengan Google terlebih dahulu.");
    }
    if (!id || id.includes("/") || id.includes("\\") || id.includes("..")) {
      throw new Error("ID cadangan cloud tidak valid.");
    }
    const idx = db.cloudBackups.findIndex((b) => b.id === id);
    if (idx < 0) {
      throw new Error("Cadangan di Google Drive tidak ditemukan.");
    }
    db.cloudBackups.splice(idx, 1);
    delete db.cloudSnapshots[id];
  },
};
