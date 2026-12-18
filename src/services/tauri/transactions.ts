import type { TransactionService } from "../../contexts/ServiceContext";
import type { TransactionFilters } from "../../domain/transactions";
import type { NewTransaction, TransactionClassification } from "../../gen/bindings";
import { commands } from "../../gen/bindings";
import { call } from "./invoke";

export class TauriTransactionService implements TransactionService {
    listTransactions(filters: TransactionFilters) {
        return call(
            commands.listTransactions({
                month: filters.month,
                query: filters.query,
                direction: filters.direction === "all" ? null : filters.direction,
                source: filters.source === "all" ? null : filters.source,
                categoryId: filters.categoryId === "all" ? null : filters.categoryId,
            }),
        );
    }

    listTransactionsForYear(year: number) {
        return call(commands.listTransactionsForYear(year));
    }

    createTransaction(transaction: NewTransaction) {
        return call(commands.createTransaction(transaction));
    }

    classifyTransaction(transactionId: string, classification: TransactionClassification) {
        return call(commands.classifyTransaction(transactionId, classification));
    }

    listTransferCandidates(transactionId: string) {
        return call(commands.listTransferCandidates(transactionId));
    }

    linkTransfer(transactionId: string, counterpartId: string) {
        return call(commands.linkTransfer(transactionId, counterpartId));
    }

    unlinkTransfer(transactionId: string) {
        return call(commands.unlinkTransfer(transactionId));
    }
}
