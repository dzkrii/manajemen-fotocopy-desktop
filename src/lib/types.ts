export type ServiceCategory =
  | "fotocopy"
  | "print"
  | "scan"
  | "jilid"
  | "laminating"
  | "atk"
  | "lainnya";

export type ServiceUnit = "lembar" | "pcs" | "jilid" | "file";

export type StockMovementType = "in" | "out" | "adjust";

export type PaymentMethod = "tunai" | "transfer" | "qris";

export type TransactionStatus = "selesai" | "batal";

export interface BaseEntity {
  id: string;
  createdAt: string;
  updatedAt: string;
  deletedAt?: string | null;
}

export interface PriceTier extends BaseEntity {
  serviceId: string;
  minQty: number;
  price: number;
}

export interface StockUsage extends BaseEntity {
  serviceId: string;
  stockItemId: string;
  qtyPerUnit: number;
}

export interface Service extends BaseEntity {
  name: string;
  category: ServiceCategory;
  unit: ServiceUnit;
  price: number;
  active: boolean;
  tiers: PriceTier[];
  stockUsage: StockUsage[];
}

export interface StockItem extends BaseEntity {
  name: string;
  unit: string;
  qty: number;
  minQty: number;
  isLow: boolean;
}

export interface StockMovement extends BaseEntity {
  stockItemId: string;
  type: StockMovementType;
  qty: number;
  note: string | null;
  transactionId: string | null;
}

export interface TransactionItem extends BaseEntity {
  transactionId: string;
  serviceId: string;
  nameSnapshot: string;
  unitSnapshot: ServiceUnit | string;
  qty: number;
  unitPrice: number;
  subtotal: number;
}

export interface Transaction extends BaseEntity {
  number: string;
  total: number;
  paid: number;
  change: number;
  paymentMethod: PaymentMethod;
  customerName: string | null;
  note: string | null;
  status: TransactionStatus;
  items?: TransactionItem[];
}

export interface DailyReportPaymentSummary {
  method: PaymentMethod;
  count: number;
  total: number;
}

export interface DailyReportServiceSummary {
  serviceId: string;
  name: string;
  qty: number;
  total: number;
}

export interface DailyReport {
  date: string;
  transactionCount: number;
  revenue: number;
  byPaymentMethod: DailyReportPaymentSummary[];
  byService: DailyReportServiceSummary[];
  lowStock: StockItem[];
}

export interface RangeReportDay {
  date: string;
  count: number;
  total: number;
}

export interface RangeReport {
  dateFrom: string;
  dateTo: string;
  transactionCount: number;
  revenue: number;
  byDay: RangeReportDay[];
  byPaymentMethod: DailyReportPaymentSummary[];
  byService: DailyReportServiceSummary[];
}

export interface Settings {
  storeName: string;
  storeAddress: string;
  storePhone: string;
}

export interface SettingsInput {
  storeName: string;
  storeAddress: string;
  storePhone: string;
}

export interface BackupInfo {
  path: string;
  sizeBytes: number;
  createdAt: string;
}

export interface BackupFile {
  name: string;
  sizeBytes: number;
  createdAt: string;
}

export interface GoogleStatus {
  configured: boolean;
  signedIn: boolean;
  email: string | null;
  autoBackup: boolean;
  lastCloudBackupAt: string | null;
  lastCloudError: string | null;
}

export interface CloudBackup {
  id: string;
  name: string;
  sizeBytes: number;
  createdAt: string;
}

// === Input & Filter Types ===

export interface PriceTierInput {
  minQty: number;
  price: number;
}

export interface StockUsageInput {
  stockItemId: string;
  qtyPerUnit: number;
}

export interface ServiceInput {
  id?: string;
  name: string;
  category: ServiceCategory;
  unit: ServiceUnit;
  price: number;
  active: boolean;
  tiers: PriceTierInput[];
  stockUsage: StockUsageInput[];
}

export interface StockItemInput {
  id?: string;
  name: string;
  unit: string;
  qty: number;
  minQty: number;
}

export interface StockMoveInput {
  stockItemId: string;
  type: StockMovementType;
  qty: number;
  note?: string;
}

export interface TransactionItemInput {
  serviceId: string;
  qty: number;
}

export interface TransactionCreateInput {
  customerName?: string;
  note?: string;
  paymentMethod: PaymentMethod;
  paid: number;
  items: TransactionItemInput[];
}

export interface TransactionsFilter {
  dateFrom?: string;
  dateTo?: string;
  status?: TransactionStatus;
  limit?: number;
}
