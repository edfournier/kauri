type CommandError = { message: string };

function isCommandError(error: unknown): error is CommandError {
    return typeof error === "object" && error !== null && typeof (error as CommandError).message === "string";
}

export async function call<T>(command: Promise<T>): Promise<T> {
    try {
        return await command;
    } catch (error) {
        if (error instanceof Error) {
            throw error;
        }
        throw new Error(isCommandError(error) ? error.message : String(error), { cause: error });
    }
}
