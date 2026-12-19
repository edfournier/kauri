import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { ReactNode, RefObject } from "react";

type DropdownPopoverProps = {
    anchorRef: RefObject<HTMLElement | null>;
    minWidth?: number;
    scrollable?: boolean;
    className?: string;
    onClose: () => void;
    children: ReactNode;
};

type DropdownPosition = {
    top: number;
    left: number;
    width: number;
    maxHeight?: number;
};

export function DropdownPopover({
    anchorRef,
    minWidth,
    scrollable = true,
    className = "",
    onClose,
    children,
}: DropdownPopoverProps) {
    const menuRef = useRef<HTMLDivElement>(null);
    const [position, setPosition] = useState<DropdownPosition | null>(null);

    useLayoutEffect(() => {
        function updatePosition() {
            const anchor = anchorRef.current;
            const menu = menuRef.current;
            if (!anchor || !menu) {
                return;
            }

            const rect = anchor.getBoundingClientRect();
            const width = Math.min(Math.max(rect.width, minWidth ?? rect.width), window.innerWidth - 16);
            const desiredHeight = scrollable ? Math.min(menu.scrollHeight, 400) : menu.scrollHeight;
            const spaceBelow = Math.max(0, window.innerHeight - rect.bottom - 8);
            const spaceAbove = Math.max(0, rect.top - 8);
            const openAbove = spaceBelow < desiredHeight && spaceAbove > spaceBelow;
            const availableSpace = openAbove ? spaceAbove : spaceBelow;
            const maxHeight = scrollable ? Math.max(80, Math.min(desiredHeight, availableSpace)) : undefined;
            const requestedTop = openAbove ? rect.top - (maxHeight ?? desiredHeight) - 8 : rect.bottom + 8;
            const top = scrollable
                ? requestedTop
                : Math.max(8, Math.min(requestedTop, window.innerHeight - desiredHeight - 8));
            const left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8));

            setPosition({ top, left, width, maxHeight });
        }

        updatePosition();
        window.addEventListener("resize", updatePosition);
        window.addEventListener("scroll", updatePosition, true);
        return () => {
            window.removeEventListener("resize", updatePosition);
            window.removeEventListener("scroll", updatePosition, true);
        };
    }, [anchorRef, minWidth, scrollable]);

    useEffect(() => {
        function handleOutsidePointer(event: PointerEvent) {
            if (!(event.target instanceof Node)) {
                return;
            }
            if (!anchorRef.current?.contains(event.target) && !menuRef.current?.contains(event.target)) {
                onClose();
            }
        }

        function handleEscape(event: KeyboardEvent) {
            if (event.key === "Escape") {
                onClose();
            }
        }

        document.addEventListener("pointerdown", handleOutsidePointer);
        document.addEventListener("keydown", handleEscape);
        return () => {
            document.removeEventListener("pointerdown", handleOutsidePointer);
            document.removeEventListener("keydown", handleEscape);
        };
    }, [anchorRef, onClose]);

    return createPortal(
        <div
            ref={menuRef}
            className={`fixed z-70 animate-pop-in rounded-xl border border-line bg-overlay shadow-xl ${scrollable ? "overflow-y-auto" : "overflow-visible"} ${className}`}
            style={{
                top: position?.top ?? 0,
                left: position?.left ?? 0,
                width: position?.width ?? minWidth,
                maxHeight: position?.maxHeight,
                visibility: position ? "visible" : "hidden",
            }}
        >
            {children}
        </div>,
        document.body,
    );
}
