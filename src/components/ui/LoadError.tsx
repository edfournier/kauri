import { CircleAlert, RotateCw } from "lucide-react";
import type { FailedLoad } from "../../hooks/failed-load";
import { Button } from "./Button";
import { EmptyState } from "./EmptyState";

type LoadErrorProps = {
    title: string;
    failure: FailedLoad;
};

export function LoadError({ title, failure }: LoadErrorProps) {
    return (
        <EmptyState
            icon={CircleAlert}
            title={title}
            action={
                <Button icon={RotateCw} onClick={failure.retry} disabled={failure.retrying}>
                    {failure.retrying ? "Retrying…" : "Try again"}
                </Button>
            }
        />
    );
}
