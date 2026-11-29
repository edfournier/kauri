import type { BudgetLine } from "../../domain/budgets";
import { formatMoney } from "../../domain/transactions";
import { BudgetPlanInput } from "./BudgetPlanInput";

type MonthlyBudgetTableProps = {
    lines: BudgetLine[];
    saving: boolean;
    onPlanChange: (categoryId: string, amountCents: number) => void;
};

function formatActual(amountCents: number) {
    return amountCents === 0 ? "—" : formatMoney(amountCents);
}

function getDifferenceColor(line: BudgetLine) {
    if (line.type === "uncategorized") {
        return "text-stone-700";
    }
    const differenceCents = line.plannedCents - line.actualCents;
    const onTrack = line.type === "expense" ? differenceCents >= 0 : differenceCents <= 0;
    return onTrack ? "text-emerald-800" : "text-rose-700";
}

export function MonthlyBudgetTable({ lines, saving, onPlanChange }: MonthlyBudgetTableProps) {
    return (
        <div className="overflow-hidden rounded-2xl border border-stone-200 bg-white">
            <table className="w-full table-fixed border-collapse text-left">
                <thead>
                    <tr className="border-b border-stone-100 text-[10px] font-semibold tracking-[0.14em] text-stone-400 uppercase">
                        <th scope="col" className="w-[40%] bg-white px-5 py-3 font-semibold">
                            Category
                        </th>
                        <th scope="col" className="w-[20%] px-3 py-3 text-right font-semibold sm:px-5">
                            Plan
                        </th>
                        <th scope="col" className="w-[20%] px-3 py-3 text-right font-semibold sm:px-5">
                            Actual
                        </th>
                        <th scope="col" className="w-[20%] px-3 py-3 text-right font-semibold sm:px-5">
                            Difference
                        </th>
                    </tr>
                </thead>
                <tbody>
                    {lines.map((line) => {
                        const isEditable = line.editable && line.type !== "uncategorized";
                        const isSummary = ["expenses", "uncategorized", "excess"].includes(line.id);
                        const isSummaryStart = line.id === "expenses";
                        const rowColor = isSummary ? "bg-stone-100/70" : "bg-white";

                        return (
                            <tr
                                key={line.id}
                                className={`${isSummary ? "" : "border-b border-stone-100"} ${isSummaryStart ? "border-t-2 border-stone-300" : ""}`}
                            >
                                <th scope="row" className={`px-5 py-3 text-left text-sm font-medium ${rowColor}`}>
                                    {line.name}
                                </th>
                                <td className={`border-l border-stone-100 px-3 py-2 text-right sm:px-5 ${rowColor}`}>
                                    {isEditable ? (
                                        <BudgetPlanInput
                                            categoryId={line.id}
                                            categoryName={line.name}
                                            amountCents={line.plannedCents}
                                            disabled={saving}
                                            onSave={onPlanChange}
                                        />
                                    ) : (
                                        <span className="text-sm tabular-nums text-stone-700">
                                            {line.type === "uncategorized" ? "—" : formatMoney(line.plannedCents)}
                                        </span>
                                    )}
                                </td>
                                <td
                                    className={`border-l border-stone-50 px-3 py-3 text-right text-sm tabular-nums text-stone-700 sm:px-5 ${rowColor}`}
                                >
                                    {formatActual(line.actualCents)}
                                </td>
                                <td
                                    className={`border-l border-stone-50 px-3 py-3 text-right text-sm tabular-nums sm:px-5 ${rowColor} ${getDifferenceColor(line)}`}
                                >
                                    {formatActual(line.plannedCents - line.actualCents)}
                                </td>
                            </tr>
                        );
                    })}
                </tbody>
            </table>
        </div>
    );
}
