import type {
  DailyReport,
  Service,
  ServiceInput,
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
}
