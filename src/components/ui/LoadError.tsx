import { CircleAlert, RotateCw } from "lucide-react";
import { Button } from "./Button";
import { EmptyState } from "./EmptyState";

export type FailedLoad = {
    retrying: boolean;
    retry: () => void;
};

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
