import { ExternalLink, LoaderCircle } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Modal, ModalFooter } from "../../components/ui/Modal";

type BankLinkDialogProps = {
    canceling: boolean;
    onReopen: () => void;
    onCancel: () => void;
};

export function BankLinkDialog({ canceling, onReopen, onCancel }: BankLinkDialogProps) {
    return (
        <Modal
            title="Finish connecting in your browser"
            description="Plaid opened in your web browser. Choose your bank and sign in there, then come back to pick your accounts."
            onClose={canceling ? () => {} : onCancel}
            closeOnOutsideClick={false}
        >
            <div
                role="status"
                className="flex items-center gap-3 rounded-xl border border-line bg-raised p-4 text-sm leading-6 text-fg-muted"
            >
                <LoaderCircle aria-hidden="true" className="size-5 shrink-0 animate-spin text-positive" />
                Waiting for you to finish. Keep Kauri open until you do.
            </div>

            <ModalFooter>
                <Button onClick={onCancel} disabled={canceling}>
                    {canceling ? "Canceling…" : "Cancel"}
                </Button>
                <Button icon={ExternalLink} onClick={onReopen} disabled={canceling}>
                    Open again
                </Button>
            </ModalFooter>
        </Modal>
    );
}
