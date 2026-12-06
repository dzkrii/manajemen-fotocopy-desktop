import { invoke } from "@tauri-apps/api/core";
import type { Api } from "$lib/api/types";
import type {
  BackupFile,
  BackupInfo,
  CloudBackup,
  DailyReport,
  GoogleStatus,
  RangeReport,
  Service,
  ServiceInput,
  Settings,
  SettingsInput,
  StockItem,
  StockItemInput,
  StockMoveInput,
  StockMovement,
  Transaction,
  TransactionCreateInput,
  TransactionsFilter,
} from "$lib/types";

export const tauriApi: Api = {
  servicesList(includeInactive: boolean) {
    return invoke<Service[]>("services_list", { includeInactive });
  },

  serviceSave(input: ServiceInput) {
    return invoke<Service>("service_save", { input });
  },

  serviceDelete(id: string) {
    return invoke<void>("service_delete", { id });
  },

  stockList() {
    return invoke<StockItem[]>("stock_list");
  },

  stockSave(input: StockItemInput) {
    return invoke<StockItem>("stock_save", { input });
  },

  stockDelete(id: string) {
    return invoke<void>("stock_delete", { id });
  },

  stockMove(input: StockMoveInput) {
    return invoke<StockItem>("stock_move", { input });
  },

  stockMovementsList(stockItemId?: string, limit?: number) {
    return invoke<StockMovement[]>("stock_movements_list", {
      stockItemId: stockItemId ?? null,
      limit: limit ?? null,
    });
  },

  transactionCreate(input: TransactionCreateInput) {
    return invoke<Transaction>("transaction_create", { input });
  },

  transactionsList(filter: TransactionsFilter = {}) {
    return invoke<Transaction[]>("transactions_list", { filter });
  },

  transactionGet(id: string) {
    return invoke<Transaction>("transaction_get", { id });
  },

  transactionVoid(id: string, reason?: string) {
    return invoke<Transaction>("transaction_void", {
      id,
      reason: reason ?? null,
    });
  },

  reportDaily(date: string) {
    return invoke<DailyReport>("report_daily", { date });
  },

  reportRange(dateFrom: string, dateTo: string) {
    return invoke<RangeReport>("report_range", { dateFrom, dateTo });
  },

  settingsGet() {
    return invoke<Settings>("settings_get");
  },

  settingsSave(input: SettingsInput) {
    return invoke<Settings>("settings_save", { input });
  },

  backupExportDialog() {
    return invoke<BackupInfo | null>("backup_export_dialog");
  },

  backupImportDialog() {
    return invoke<BackupInfo | null>("backup_import_dialog");
  },

  backupAutoList() {
    return invoke<BackupFile[]>("backup_auto_list");
  },

  backupNow() {
    return invoke<BackupFile>("backup_now");
  },

  backupRestore(name: string) {
    return invoke<BackupInfo>("backup_restore", { name });
  },

  googleStatus() {
    return invoke<GoogleStatus>("google_status");
  },

  googleSignIn() {
    return invoke<GoogleStatus>("google_sign_in");
  },

  googleSignOut() {
    return invoke<GoogleStatus>("google_sign_out");
  },

  googleSetAutoBackup(enabled: boolean) {
    return invoke<GoogleStatus>("google_set_auto_backup", { enabled });
  },

  cloudBackupNow() {
    return invoke<CloudBackup>("cloud_backup_now");
  },

  cloudBackupList() {
    return invoke<CloudBackup[]>("cloud_backup_list");
  },

  cloudBackupRestore(id: string) {
    return invoke<BackupInfo>("cloud_backup_restore", { id });
  },

  cloudBackupDelete(id: string) {
    return invoke<void>("cloud_backup_delete", { id });
  },
};
