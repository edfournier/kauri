import { useRef, useState } from "react";
import { DropdownPopover } from "./DropdownPopover";
import { currentMonth } from "../../domain/transactions";
import { CalendarDays, ChevronLeft, ChevronRight } from "lucide-react";

type CalendarPickerProps = {
    mode: "date" | "month";
    value: string;
    ariaLabel: string;
    onChange: (value: string) => void;
};

const monthNames = Array.from({ length: 12 }, (_, index) =>
    new Date(2024, index, 1).toLocaleDateString("en-US", { month: "short" }),
);
const weekdays = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

function formatValue(value: string, mode: CalendarPickerProps["mode"]) {
    if (mode === "month" && /^\d{4}-\d{2}$/.test(value)) {
        const [year, month] = value.split("-").map(Number);
        return new Date(year, month - 1, 1).toLocaleDateString("en-US", { month: "long", year: "numeric" });
    }

    if (mode === "date" && /^\d{4}-\d{2}-\d{2}$/.test(value)) {
        const [year, month, day] = value.split("-").map(Number);
        return new Date(year, month - 1, day).toLocaleDateString("en-US", {
            month: "short",
            day: "numeric",
            year: "numeric",
        });
    }

    return mode === "month" ? "Choose month" : "Choose date";
}

export function CalendarPicker({ mode, value, ariaLabel, onChange }: CalendarPickerProps) {
    const [open, setOpen] = useState(false);
    const [displayedMonth, setDisplayedMonth] = useState(() => value.slice(0, 7) || currentMonth());
    const buttonRef = useRef<HTMLButtonElement>(null);
    const [year, monthNumber] = displayedMonth.split("-").map(Number);
    const monthIndex = monthNumber - 1;
    const firstWeekday = new Date(year, monthIndex, 1).getDay();
    const daysInMonth = new Date(year, monthIndex + 1, 0).getDate();
    const days = Array.from({ length: daysInMonth }, (_, index) => index + 1);
    const selectedDate = mode === "date" ? value : "";

    function changeDisplayedMonth(offset: number) {
        const next = new Date(year, monthIndex + offset, 1);
        setDisplayedMonth(`${next.getFullYear()}-${String(next.getMonth() + 1).padStart(2, "0")}`);
    }

    function selectDate(day: number) {
        onChange(`${displayedMonth}-${String(day).padStart(2, "0")}`);
        setOpen(false);
    }

    function selectMonth(index: number) {
        onChange(`${year}-${String(index + 1).padStart(2, "0")}`);
        setDisplayedMonth(`${year}-${String(index + 1).padStart(2, "0")}`);
        setOpen(false);
    }

    function toggleOpen() {
        if (!open) {
            setDisplayedMonth(value.slice(0, 7) || currentMonth());
        }
        setOpen((current) => !current);
    }

    return (
        <>
            <button
                ref={buttonRef}
                type="button"
                aria-label={ariaLabel}
                aria-haspopup="dialog"
                aria-expanded={open}
                onClick={toggleOpen}
                className="form-input flex items-center justify-between gap-2 text-left aria-expanded:border-line-strong"
            >
                <span className="truncate">{formatValue(value, mode)}</span>
                <CalendarDays aria-hidden="true" className="size-4 shrink-0 text-fg-subtle" />
            </button>
            {open && (
                <DropdownPopover
                    anchorRef={buttonRef}
                    minWidth={mode === "date" ? 300 : 280}
                    scrollable={false}
                    className="p-4"
                    onClose={() => setOpen(false)}
                >
                    {mode === "month" ? (
                        <div role="dialog" aria-label="Choose month">
                            <div className="mb-3 flex items-center justify-between">
                                <button
                                    type="button"
                                    aria-label="Previous year"
                                    onClick={() => changeDisplayedMonth(-12)}
                                    className="grid size-8 place-items-center rounded-full text-fg-muted transition hover:bg-tint/[0.06] hover:text-fg"
                                >
                                    <ChevronLeft aria-hidden="true" className="size-4" />
                                </button>
                                <div className="text-sm font-medium text-fg">{year}</div>
                                <button
                                    type="button"
                                    aria-label="Next year"
                                    onClick={() => changeDisplayedMonth(12)}
                                    className="grid size-8 place-items-center rounded-full text-fg-muted transition hover:bg-tint/[0.06] hover:text-fg"
                                >
                                    <ChevronRight aria-hidden="true" className="size-4" />
                                </button>
                            </div>
                            <div className="grid grid-cols-3 gap-2">
                                {monthNames.map((name, index) => (
                                    <button
                                        key={name}
                                        type="button"
                                        onClick={() => selectMonth(index)}
                                        className={`rounded-lg px-2 py-2 text-sm transition ${index === monthIndex ? "bg-accent font-medium text-on-accent hover:bg-accent-hover" : "text-fg-muted hover:bg-tint/[0.06] hover:text-fg"}`}
                                    >
                                        {name}
                                    </button>
                                ))}
                            </div>
                        </div>
                    ) : (
                        <div role="dialog" aria-label="Choose date">
                            <div className="mb-3 flex items-center justify-between">
                                <button
                                    type="button"
                                    aria-label="Previous month"
                                    onClick={() => changeDisplayedMonth(-1)}
                                    className="grid size-8 place-items-center rounded-full text-fg-muted transition hover:bg-tint/[0.06] hover:text-fg"
                                >
                                    <ChevronLeft aria-hidden="true" className="size-4" />
                                </button>
                                <div className="text-sm font-medium text-fg">
                                    {new Date(year, monthIndex, 1).toLocaleDateString("en-US", {
                                        month: "long",
                                        year: "numeric",
                                    })}
                                </div>
                                <button
                                    type="button"
                                    aria-label="Next month"
                                    onClick={() => changeDisplayedMonth(1)}
                                    className="grid size-8 place-items-center rounded-full text-fg-muted transition hover:bg-tint/[0.06] hover:text-fg"
                                >
                                    <ChevronRight aria-hidden="true" className="size-4" />
                                </button>
                            </div>
                            <div className="mb-1 grid grid-cols-7 text-center text-xs font-medium text-fg-muted">
                                {weekdays.map((weekday) => (
                                    <span key={weekday} className="py-2">
                                        {weekday}
                                    </span>
                                ))}
                            </div>
                            <div className="grid grid-cols-7 gap-1 text-center">
                                {Array.from({ length: firstWeekday }, (_, index) => (
                                    <span key={`empty-${index}`} />
                                ))}
                                {days.map((day) => {
                                    const dateValue = `${displayedMonth}-${String(day).padStart(2, "0")}`;
                                    const isSelected = dateValue === selectedDate;
                                    return (
                                        <button
                                            key={day}
                                            type="button"
                                            aria-pressed={isSelected}
                                            onClick={() => selectDate(day)}
                                            className={`mx-auto grid size-9 place-items-center rounded-full text-sm tabular-nums transition ${isSelected ? "bg-accent font-medium text-on-accent hover:bg-accent-hover" : "text-fg-muted hover:bg-tint/[0.06] hover:text-fg"}`}
                                        >
                                            {day}
                                        </button>
                                    );
                                })}
                            </div>
                        </div>
                    )}
                </DropdownPopover>
            )}
        </>
    );
}
