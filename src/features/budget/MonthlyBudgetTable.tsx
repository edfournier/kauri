import type { ReactNode } from "react";
import { Card } from "../../components/ui/Card";
import { Money } from "../../components/ui/Money";
import { SegmentedControl } from "../../components/ui/SegmentedControl";
import type { BudgetSection, BudgetSummary, PlanLine } from "../../domain/budget";
import { amountOverPlan, amountUnderPlan } from "../../domain/budget";
import type { CategoryKind } from "../../gen/bindings";
import { BudgetPlanInput } from "./BudgetPlanInput";
import { categoryKindTabs } from "./kinds";
import { differenceTone } from "./tones";

type MonthlyBudgetTableProps = {
    summary: BudgetSummary;
    kind: CategoryKind;
    onKindChange: (kind: CategoryKind) => void;
    saving: boolean;
    onCategoryPlanChange: (categoryId: string, amountCents: number) => void;
    actions?: ReactNode;
};

type KindConfig = {
    value: CategoryKind;
    label: string;
    section: (summary: BudgetSummary) => BudgetSection;
    difference: (line: PlanLine) => number;
};

const kinds: KindConfig[] = [
    {
        value: "expense",
        label: "Expenses",
        section: (summary) => summary.expenses,
        difference: amountUnderPlan,
    },
    {
        value: "income",
        label: "Income",
        section: (summary) => summary.income,
        difference: amountOverPlan,
    },
];

const cell = "px-3 sm:px-5";

type RowProps = {
    label: string;
    plan: ReactNode;
    actualCents: number;
    difference: number;
};

function Row({ label, plan, actualCents, difference }: RowProps) {
    return (
        <tr className="border-t border-line/70 transition-colors hover:bg-tint/[0.022]">
            <th scope="row" className={`py-3 text-left text-sm font-medium text-fg ${cell}`}>
                <div className="truncate">{label}</div>
            </th>
            <td className={`py-2 text-right ${cell}`}>{plan}</td>
            <td className={`py-3 text-right text-sm font-medium text-fg ${cell}`}>
                <Money cents={actualCents} />
            </td>
            <td className={`py-3 text-right text-sm font-medium ${cell} ${differenceTone(difference)}`}>
                <Money cents={difference} />
            </td>
        </tr>
    );
}

export function MonthlyBudgetTable({
    summary,
    kind,
    onKindChange,
    saving,
    onCategoryPlanChange,
    actions,
}: MonthlyBudgetTableProps) {
    const config = kinds.find((option) => option.value === kind) ?? kinds[0];
    const section = config.section(summary);

    return (
        <div>
            <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
                <div className="w-64">
                    <SegmentedControl
                        value={kind}
                        options={categoryKindTabs}
                        ariaLabel="Category kind"
                        onChange={onKindChange}
                    />
                </div>
                {actions}
            </div>

            <Card className="overflow-clip">
                <table aria-label={config.label} className="w-full table-fixed border-collapse text-left">
                    <colgroup>
                        <col className="w-[40%]" />
                        <col className="w-[20%]" />
                        <col className="w-[20%]" />
                        <col className="w-[20%]" />
                    </colgroup>
                    <thead>
                        <tr>
                            <th scope="col" className={`eyebrow border-b border-line/70 py-2.5 font-medium ${cell}`}>
                                Category
                            </th>
                            <th
                                scope="col"
                                className={`eyebrow border-b border-line/70 py-2.5 text-right font-medium ${cell}`}
                            >
                                <span className="pr-3.5">Plan</span>
                            </th>
                            <th
                                scope="col"
                                className={`eyebrow border-b border-line/70 py-2.5 text-right font-medium ${cell}`}
                            >
                                Actual
                            </th>
                            <th
                                scope="col"
                                className={`eyebrow border-b border-line/70 py-2.5 text-right font-medium ${cell}`}
                            >
                                Vs plan
                            </th>
                        </tr>
                    </thead>

                    <tbody>
                        {section.lines.map((line) => (
                            <Row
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
                                difference={config.difference(line)}
                            />
                        ))}
                        <Row
                            label="Uncategorized"
                            plan={<Money cents={0} className="inline-block pr-3.5 text-sm text-fg" />}
                            actualCents={section.uncategorizedCents}
                            difference={config.difference({ plannedCents: 0, actualCents: section.uncategorizedCents })}
                        />
                    </tbody>
                </table>
            </Card>
        </div>
    );
}
