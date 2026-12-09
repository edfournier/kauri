import { create } from "zustand";
import { currentMonth } from "../../domain/transactions";
import type { TransactionDirection, TransactionSource } from "../../gen/bindings";

type DirectionFilter = TransactionDirection | "all";
type SourceFilter = TransactionSource | "all";

type TransactionFiltersState = {
    month: string;
    query: string;
    direction: DirectionFilter;
    source: SourceFilter;
    categoryId: string;
    setMonth: (month: string) => void;
    setQuery: (query: string) => void;
    setDirection: (direction: DirectionFilter) => void;
    setSource: (source: SourceFilter) => void;
    setCategoryId: (categoryId: string) => void;
};

export const useTransactionStore = create<TransactionFiltersState>((set) => ({
    month: currentMonth(),
    query: "",
    direction: "all",
    source: "all",
    categoryId: "all",

    setMonth: (month) => set({ month }),
    setQuery: (query) => set({ query }),
    setDirection: (direction) => set({ direction }),
    setSource: (source) => set({ source }),
    setCategoryId: (categoryId) => set({ categoryId }),
}));
