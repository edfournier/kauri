import { useState } from "react";
import type { SyntheticEvent } from "react";
import { Alert } from "../../components/ui/Alert";
import { Button } from "../../components/ui/Button";
import { Field } from "../../components/ui/Field";
import type { PlaidCredentialsInput, PlaidEnvironment } from "../../gen/bindings";

type PlaidCredentialsFormProps = {
    initialEnvironment?: PlaidEnvironment;
    saving: boolean;
    error?: string;
    onSave: (credentials: PlaidCredentialsInput) => void;
    onCancel?: () => void;
};

const environments: { value: PlaidEnvironment; label: string; description: string }[] = [
    { value: "sandbox", label: "Sandbox", description: "Test data from Plaid's fake banks" },
    { value: "production", label: "Production", description: "Your real bank accounts" },
];

export function PlaidCredentialsForm({
    initialEnvironment = "sandbox",
    saving,
    error,
    onSave,
    onCancel,
}: PlaidCredentialsFormProps) {
    const [environment, setEnvironment] = useState(initialEnvironment);
    const [clientId, setClientId] = useState("");
    const [secret, setSecret] = useState("");

    const [validationError, setValidationError] = useState("");

    function submit(event: SyntheticEvent<HTMLFormElement>) {
        event.preventDefault();

        const trimmedClientId = clientId.trim();
        const trimmedSecret = secret.trim();
        if (!trimmedClientId || !trimmedSecret) {
            setValidationError("Enter both your client ID and secret.");
            return;
        }

        onSave({ clientId: trimmedClientId, secret: trimmedSecret, environment });
    }

    const message = validationError || error;

    return (
        <form onSubmit={submit} className="space-y-5">
            <fieldset>
                <legend className="mb-2 text-[13px] font-medium text-fg-muted">Environment</legend>
                <div className="grid gap-2 sm:grid-cols-2">
                    {environments.map((option) => (
                        <label
                            key={option.value}
                            className={`flex cursor-pointer flex-col rounded-xl border px-4 py-3.5 text-sm transition ${environment === option.value ? "border-positive/60 bg-accent-soft/60" : "border-line bg-surface hover:border-line-strong"}`}
                        >
                            <span className="flex items-center gap-2.5 font-medium text-fg">
                                <input
                                    type="radio"
                                    name="plaid-environment"
                                    value={option.value}
                                    checked={environment === option.value}
                                    onChange={() => setEnvironment(option.value)}
                                    className="form-check"
                                />
                                {option.label}
                            </span>
                            <span className="mt-1.5 pl-6.5 text-xs text-fg-muted">{option.description}</span>
                        </label>
                    ))}
                </div>
            </fieldset>

            <div className="grid gap-4 sm:grid-cols-2">
                <Field label="Client ID">
                    <input
                        required
                        autoComplete="off"
                        spellCheck={false}
                        value={clientId}
                        onChange={(event) => {
                            setClientId(event.target.value);
                            setValidationError("");
                        }}
                        className="form-input font-mono"
                    />
                </Field>
                <Field label={environment === "sandbox" ? "Sandbox secret" : "Production secret"}>
                    <input
                        required
                        type="password"
                        autoComplete="off"
                        spellCheck={false}
                        value={secret}
                        onChange={(event) => {
                            setSecret(event.target.value);
                            setValidationError("");
                        }}
                        className="form-input font-mono"
                    />
                </Field>
            </div>

            {message && <Alert>{message}</Alert>}

            <div className="flex justify-end gap-2 border-t border-line pt-5">
                {onCancel && <Button onClick={onCancel}>Cancel</Button>}
                <Button type="submit" variant="primary" disabled={saving}>
                    {saving ? "Saving…" : "Save credentials"}
                </Button>
            </div>
        </form>
    );
}
