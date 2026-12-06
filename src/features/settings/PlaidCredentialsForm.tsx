import { useState } from "react";
import type { SyntheticEvent } from "react";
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
                <legend className="mb-2.5 text-xs font-medium text-stone-700">Environment</legend>
                <div className="grid gap-2 sm:grid-cols-2">
                    {environments.map((option) => (
                        <label
                            key={option.value}
                            className={`flex cursor-pointer flex-col rounded-xl border px-4 py-3 text-sm transition ${environment === option.value ? "border-emerald-700 bg-emerald-50/60" : "border-stone-200 hover:bg-stone-50"}`}
                        >
                            <span className="flex items-center gap-2 font-medium text-stone-800">
                                <input
                                    type="radio"
                                    name="plaid-environment"
                                    value={option.value}
                                    checked={environment === option.value}
                                    onChange={() => setEnvironment(option.value)}
                                    className="accent-emerald-800"
                                />
                                {option.label}
                            </span>
                            <span className="mt-1 pl-5 text-xs text-stone-500">{option.description}</span>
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

            {message && (
                <p role="alert" className="text-xs text-rose-700">
                    {message}
                </p>
            )}

            <div className="flex justify-end gap-2">
                {onCancel && (
                    <button type="button" onClick={onCancel} className="button-secondary">
                        Cancel
                    </button>
                )}
                <button type="submit" disabled={saving} className="button-primary disabled:opacity-50">
                    {saving ? "Saving…" : "Save keys"}
                </button>
            </div>
        </form>
    );
}
