import { create } from "zustand";
import { currentMonth } from "../../domain/transactions";
import type { TransactionKind, TransactionSource } from "../../domain/transactions";

type KindFilter = TransactionKind | "all";
type SourceFilter = TransactionSource | "all";

type TransactionFiltersState = {
    month: string;
    query: string;
    kind: KindFilter;
    source: SourceFilter;
    categoryId: string;
    setMonth: (month: string) => void;
    setQuery: (query: string) => void;
    setKind: (kind: KindFilter) => void;
    setSource: (source: SourceFilter) => void;
    setCategoryId: (categoryId: string) => void;
};

export const useTransactionStore = create<TransactionFiltersState>((set) => ({
    month: currentMonth(),
    query: "",
    kind: "all",
    source: "all",
    categoryId: "all",

    setMonth: (month) => set({ month }),
    setQuery: (query) => set({ query }),
    setKind: (kind) => set({ kind }),
    setSource: (source) => set({ source }),
    setCategoryId: (categoryId) => set({ categoryId }),
}));
