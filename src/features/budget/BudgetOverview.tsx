import { Money } from "../../components/ui/Money";
import { Skeleton } from "../../components/ui/Skeleton";
import { StatCard, StatGrid } from "../../components/ui/StatCard";
import type { BudgetSummary, PlanLine } from "../../domain/budget";
import { amountOverPlan } from "../../domain/budget";

type BudgetOverviewProps = {
    summary?: BudgetSummary;
};

type PlanFooterProps = {
    line: PlanLine;
    overIsGood: boolean;
};

function PlanFooter({ line, overIsGood }: PlanFooterProps) {
    const overCents = amountOverPlan(line);
    const good = overCents === 0 || overCents > 0 === overIsGood;
    const tone = good ? "text-positive" : "text-negative";

    return (
        <div className="mt-3 flex items-center justify-between gap-3 text-xs">
            <span className="text-fg-muted">
                Plan <Money cents={line.plannedCents} />
            </span>
            <span className={tone}>
                {overCents === 0 ? (
                    "On plan"
                ) : (
                    <>
                        <Money cents={Math.abs(overCents)} /> {overCents > 0 ? "over plan" : "under plan"}
                    </>
                )}
            </span>
        </div>
    );
}

export function BudgetOverview({ summary }: BudgetOverviewProps) {
    const loadingValue = <Skeleton className="h-7 w-32" />;

    return (
        <StatGrid>
            <StatCard
                label="Income"
                value={summary ? <Money cents={summary.income.total.actualCents} /> : loadingValue}
            >
                {summary ? <PlanFooter line={summary.income.total} overIsGood /> : <Skeleton className="h-3 w-2/3" />}
            </StatCard>

            <StatCard
                label="Spending"
                value={summary ? <Money cents={summary.expenses.total.actualCents} /> : loadingValue}
            >
                {summary ? (
                    <PlanFooter line={summary.expenses.total} overIsGood={false} />
                ) : (
                    <Skeleton className="h-3 w-2/3" />
                )}
            </StatCard>

            <StatCard label="Net" value={summary ? <Money cents={summary.excess.actualCents} /> : loadingValue}>
                {summary ? <PlanFooter line={summary.excess} overIsGood /> : <Skeleton className="h-3 w-2/3" />}
            </StatCard>
        </StatGrid>
    );
}
