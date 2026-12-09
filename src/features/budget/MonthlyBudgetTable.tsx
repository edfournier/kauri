import type { ReactNode } from "react";
import type { BudgetSection, BudgetSummary, PlanLine } from "../../domain/budget";
import { amountOverPlan, amountUnderPlan } from "../../domain/budget";
import { formatMoney } from "../../domain/transactions";
import { BudgetPlanInput } from "./BudgetPlanInput";

type MonthlyBudgetTableProps = {
    summary: BudgetSummary;
    saving: boolean;
    onCategoryPlanChange: (categoryId: string, amountCents: number) => void;
};

type BudgetRowProps = {
    label: string;
    plan: ReactNode;
    actualCents: number;
    differenceCents?: number;
    isTotal?: boolean;
};

function differenceColor(differenceCents: number) {
    if (differenceCents === 0) {
        return "text-stone-700";
    }
    return differenceCents > 0 ? "text-emerald-800" : "text-rose-700";
}

function BudgetRow({ label, plan, actualCents, differenceCents, isTotal = false }: BudgetRowProps) {
    const cellColor = isTotal ? "bg-stone-50" : "bg-white";

    return (
        <tr className="h-13 border-b border-stone-100 last:border-b-0">
            <th
                scope="row"
                className={`px-5 py-0 text-left text-sm ${isTotal ? "font-medium text-stone-600" : "font-normal text-stone-800"} ${cellColor}`}
            >
                {label}
            </th>
            <td className={`px-3 py-0 text-right sm:px-5 ${cellColor}`}>{plan}</td>
            <td className={`px-3 py-0 text-right text-sm tabular-nums text-stone-700 sm:px-5 ${cellColor}`}>
                {formatMoney(actualCents)}
            </td>
            <td
                className={`px-3 py-0 text-right text-sm tabular-nums sm:px-5 ${cellColor} ${differenceColor(differenceCents ?? 0)}`}
            >
                {formatMoney(differenceCents ?? 0)}
            </td>
        </tr>
    );
}

function PlanAmount({ amountCents }: { amountCents?: number }) {
    return <span className="text-sm tabular-nums text-stone-700">{formatMoney(amountCents ?? 0)}</span>;
}

function Columns() {
    return (
        <colgroup>
            <col className="w-[40%]" />
            <col className="w-[20%]" />
            <col className="w-[20%]" />
            <col className="w-[20%]" />
        </colgroup>
    );
}

const tones = {
    income: { text: "text-emerald-800", bar: "bg-emerald-600" },
    expense: { text: "text-rose-700", bar: "bg-rose-400" },
    summary: { text: "text-stone-500", bar: "bg-stone-300" },
};

type SegmentProps = {
    label?: string;
    tone?: keyof typeof tones;
    position?: "first" | "last";
    children: ReactNode;
};

function Segment({ label, tone, position, children }: SegmentProps) {
    const edge =
        position === "first"
            ? "rounded-t-2xl border-t"
            : position === "last"
              ? "rounded-b-2xl border-y border-t-stone-100"
              : "border-t border-t-stone-100";

    return (
        <>
            <div className="flex items-stretch gap-2 py-1.5 pr-2">
                {label && tone && (
                    <>
                        <span
                            className={`rotate-180 self-center text-[10px] font-semibold tracking-[0.14em] uppercase [writing-mode:vertical-rl] ${tones[tone].text}`}
                        >
                            {label}
                        </span>
                        <span aria-hidden="true" className={`w-0.5 rounded-full ${tones[tone].bar}`} />
                    </>
                )}
            </div>
            <div className={`overflow-hidden border-x border-stone-200 bg-white ${edge}`}>
                <table aria-label={label} className="h-full w-full table-fixed border-collapse text-left">
                    <Columns />
                    {children}
                </table>
            </div>
        </>
    );
}

type CategoryRowsProps = {
    emptyText: string;
    uncategorizedLabel: string;
    section: BudgetSection;
    saving: boolean;
    difference: (line: PlanLine) => number;
    onCategoryPlanChange: (categoryId: string, amountCents: number) => void;
};

function CategoryRows({
    emptyText,
    uncategorizedLabel,
    section,
    saving,
    difference,
    onCategoryPlanChange,
}: CategoryRowsProps) {
    return (
        <tbody>
            {section.lines.length === 0 && (
                <tr className="border-b border-stone-100">
                    <td colSpan={4} className="bg-white px-5 py-3 text-sm text-stone-400 italic">
                        {emptyText}
                    </td>
                </tr>
            )}
            {section.lines.map((line) => (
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
                    differenceCents={difference(line)}
                />
            ))}
            <BudgetRow label={uncategorizedLabel} plan={<PlanAmount />} actualCents={section.uncategorizedCents} />
        </tbody>
    );
}

export function MonthlyBudgetTable({ summary, saving, onCategoryPlanChange }: MonthlyBudgetTableProps) {
    const { income, expenses, excess } = summary;

    return (
        <div className="grid grid-cols-[auto_1fr]">
            <Segment position="first">
                <thead>
                    <tr className="text-[10px] font-semibold tracking-[0.14em] text-stone-400 uppercase">
                        <th scope="col" className="bg-white px-5 py-3 font-semibold">
                            Category
                        </th>
                        <th scope="col" className="px-3 py-3 text-right font-semibold sm:px-5">
                            Plan
                        </th>
                        <th scope="col" className="px-3 py-3 text-right font-semibold sm:px-5">
                            Actual
                        </th>
                        <th scope="col" className="px-3 py-3 text-right font-semibold sm:px-5">
                            Difference
                        </th>
                    </tr>
                </thead>
            </Segment>
            <Segment label="Income" tone="income">
                <CategoryRows
                    emptyText="No income categories yet. Add one to get started."
                    uncategorizedLabel="Uncategorized income"
                    section={income}
                    saving={saving}
                    difference={amountOverPlan}
                    onCategoryPlanChange={onCategoryPlanChange}
                />
            </Segment>
            <Segment label="Expenses" tone="expense">
                <CategoryRows
                    emptyText="No expense categories yet. Add one to get started."
                    uncategorizedLabel="Uncategorized expenses"
                    section={expenses}
                    saving={saving}
                    difference={amountUnderPlan}
                    onCategoryPlanChange={onCategoryPlanChange}
                />
            </Segment>
            <Segment label="Summary" tone="summary" position="last">
                <tbody>
                    <BudgetRow
                        isTotal
                        label="Monthly income"
                        plan={<PlanAmount amountCents={income.total.plannedCents} />}
                        actualCents={income.total.actualCents}
                        differenceCents={amountOverPlan(income.total)}
                    />
                    <BudgetRow
                        isTotal
                        label="Monthly expenses"
                        plan={<PlanAmount amountCents={expenses.total.plannedCents} />}
                        actualCents={expenses.total.actualCents}
                        differenceCents={amountUnderPlan(expenses.total)}
                    />
                    <BudgetRow
                        isTotal
                        label="Monthly excess"
                        plan={<PlanAmount amountCents={excess.plannedCents} />}
                        actualCents={excess.actualCents}
                        differenceCents={amountOverPlan(excess)}
                    />
                </tbody>
            </Segment>
        </div>
    );
}
