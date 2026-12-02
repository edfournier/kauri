import type { ReactNode } from "react";
import type { BudgetSummary } from "../../domain/budgets";
import { amountOverPlan, amountUnderPlan } from "../../domain/budgets";
import { formatMoney } from "../../domain/transactions";
import { BudgetPlanInput } from "./BudgetPlanInput";

type MonthlyBudgetTableProps = {
    summary: BudgetSummary;
    saving: boolean;
    onIncomePlanChange: (amountCents: number) => void;
    onCategoryPlanChange: (categoryId: string, amountCents: number) => void;
};

type BudgetRowProps = {
    label: string;
    plan: ReactNode;
    actualCents: number;
    differenceCents?: number;
    isTotal?: boolean;
};

function formatAmount(amountCents: number) {
    return amountCents === 0 ? "—" : formatMoney(amountCents);
}

function differenceColor(differenceCents: number) {
    return differenceCents >= 0 ? "text-emerald-800" : "text-rose-700";
}

function BudgetRow({ label, plan, actualCents, differenceCents, isTotal = false }: BudgetRowProps) {
    const cellColor = isTotal ? "bg-stone-50" : "bg-white";

    return (
        <tr className={isTotal ? "" : "border-b border-stone-100"}>
            <th
                scope="row"
                className={`px-5 py-3 text-left text-sm font-medium ${isTotal ? "text-stone-600" : ""} ${cellColor}`}
            >
                {label}
            </th>
            <td className={`px-3 py-2 text-right sm:px-5 ${cellColor}`}>{plan}</td>
            <td className={`px-3 py-3 text-right text-sm tabular-nums text-stone-700 sm:px-5 ${cellColor}`}>
                {formatAmount(actualCents)}
            </td>
            <td
                className={`px-3 py-3 text-right text-sm tabular-nums sm:px-5 ${cellColor} ${differenceCents === undefined ? "text-stone-700" : differenceColor(differenceCents)}`}
            >
                {differenceCents === undefined ? "—" : formatAmount(differenceCents)}
            </td>
        </tr>
    );
}

function PlanAmount({ amountCents }: { amountCents?: number }) {
    return (
        <span className="text-sm tabular-nums text-stone-700">
            {amountCents === undefined ? "—" : formatMoney(amountCents)}
        </span>
    );
}

export function MonthlyBudgetTable({
    summary,
    saving,
    onIncomePlanChange,
    onCategoryPlanChange,
}: MonthlyBudgetTableProps) {
    const { income, categories, totals } = summary;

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
                    <BudgetRow
                        label="Income"
                        plan={
                            <BudgetPlanInput
                                label="Income"
                                amountCents={income.plannedCents}
                                disabled={saving}
                                onSave={onIncomePlanChange}
                            />
                        }
                        actualCents={income.actualCents}
                        differenceCents={amountOverPlan(income)}
                    />
                    {categories.map((line) => (
                        <BudgetRow
                            key={line.category.id}
                            label={line.category.name}
                            plan={
                                <BudgetPlanInput
                                    label={line.category.name}
                                    amountCents={line.plannedCents}
                                    disabled={saving}
                                    onSave={(amountCents) => onCategoryPlanChange(line.category.id, amountCents)}
                                />
                            }
                            actualCents={line.actualCents}
                            differenceCents={amountUnderPlan(line)}
                        />
                    ))}
                </tbody>
                <tbody className="border-t border-stone-300">
                    <BudgetRow
                        isTotal
                        label="Expenses"
                        plan={<PlanAmount amountCents={totals.expenses.plannedCents} />}
                        actualCents={totals.expenses.actualCents}
                        differenceCents={amountUnderPlan(totals.expenses)}
                    />
                    <BudgetRow
                        isTotal
                        label="Uncategorized"
                        plan={<PlanAmount />}
                        actualCents={totals.uncategorizedCents}
                    />
                    <BudgetRow
                        isTotal
                        label="Excess"
                        plan={<PlanAmount amountCents={totals.excess.plannedCents} />}
                        actualCents={totals.excess.actualCents}
                        differenceCents={amountOverPlan(totals.excess)}
                    />
                </tbody>
            </table>
        </div>
    );
}
