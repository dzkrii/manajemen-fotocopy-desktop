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

export interface Api {
  servicesList(includeInactive: boolean): Promise<Service[]>;
  serviceSave(input: ServiceInput): Promise<Service>;
  serviceDelete(id: string): Promise<void>;

  stockList(): Promise<StockItem[]>;
  stockSave(input: StockItemInput): Promise<StockItem>;
  stockDelete(id: string): Promise<void>;
  stockMove(input: StockMoveInput): Promise<StockItem>;
  stockMovementsList(stockItemId?: string, limit?: number): Promise<StockMovement[]>;

  transactionCreate(input: TransactionCreateInput): Promise<Transaction>;
  transactionsList(filter?: TransactionsFilter): Promise<Transaction[]>;
  transactionGet(id: string): Promise<Transaction>;
  transactionVoid(id: string, reason?: string): Promise<Transaction>;

  reportDaily(date: string): Promise<DailyReport>;
  reportRange(dateFrom: string, dateTo: string): Promise<RangeReport>;

  settingsGet(): Promise<Settings>;
  settingsSave(input: SettingsInput): Promise<Settings>;

  backupExportDialog(): Promise<BackupInfo | null>;
  backupImportDialog(): Promise<BackupInfo | null>;
  backupAutoList(): Promise<BackupFile[]>;
  backupNow(): Promise<BackupFile>;
  backupRestore(name: string): Promise<BackupInfo>;

  googleStatus(): Promise<GoogleStatus>;
  googleSignIn(): Promise<GoogleStatus>;
  googleSignOut(): Promise<GoogleStatus>;
  googleSetAutoBackup(enabled: boolean): Promise<GoogleStatus>;
  cloudBackupNow(): Promise<CloudBackup>;
  cloudBackupList(): Promise<CloudBackup[]>;
  cloudBackupRestore(id: string): Promise<BackupInfo>;
  cloudBackupDelete(id: string): Promise<void>;
}
