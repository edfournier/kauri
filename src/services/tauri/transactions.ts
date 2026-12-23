import type { TransactionService } from "../../contexts/ServiceContext";
import type { TransactionFilters } from "../../domain/transactions";
import type { TransactionClassification, TransactionDetails } from "../../gen/bindings";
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
                category: filters.category,
            }),
        );
    }

    createTransaction(transaction: TransactionDetails) {
        return call(commands.createTransaction(transaction));
    }

    updateTransaction(transactionId: string, details: TransactionDetails) {
        return call(commands.updateTransaction(transactionId, details));
    }

    async deleteTransaction(transactionId: string) {
        await call(commands.deleteTransaction(transactionId));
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
