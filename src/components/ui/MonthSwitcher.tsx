import { ChevronLeft, ChevronRight } from "lucide-react";
import { shiftMonth } from "../../domain/transactions";
import { CalendarPicker } from "./CalendarPicker";
import { IconButton } from "./IconButton";

type MonthSwitcherProps = {
    value: string;
    ariaLabel: string;
    onChange: (month: string) => void;
};

export function MonthSwitcher({ value, ariaLabel, onChange }: MonthSwitcherProps) {
    return (
        <div className="flex items-center gap-1.5">
            <IconButton
                icon={ChevronLeft}
                label="Previous month"
                variant="outline"
                onClick={() => onChange(shiftMonth(value, -1))}
            />
            <div className="w-44">
                <CalendarPicker mode="month" value={value} onChange={onChange} ariaLabel={ariaLabel} />
            </div>
            <IconButton
                icon={ChevronRight}
                label="Next month"
                variant="outline"
                onClick={() => onChange(shiftMonth(value, 1))}
            />
        </div>
    );
}
