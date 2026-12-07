import type { MaintenanceWindow } from '../types/maintenance-window';

export const weekdays = [
    { value: 1, short: 'Mon', long: 'Monday' },
    { value: 2, short: 'Tue', long: 'Tuesday' },
    { value: 3, short: 'Wed', long: 'Wednesday' },
    { value: 4, short: 'Thu', long: 'Thursday' },
    { value: 5, short: 'Fri', long: 'Friday' },
    { value: 6, short: 'Sat', long: 'Saturday' },
    { value: 7, short: 'Sun', long: 'Sunday' },
];

export function weekdaysFromMask(mask: number): number[] {
    return weekdays.map((day) => day.value).filter((day) => (mask & (1 << (day - 1))) !== 0);
}

export function formatMinutes(minutes: number): string {
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;

    if (hours === 0) {
        return `${rest} min`;
    }

    return rest === 0 ? `${hours} h` : `${hours} h ${rest} min`;
}

function ordinal(day: number): string {
    if (day % 100 >= 11 && day % 100 <= 13) {
        return `${day}th`;
    }

    const suffixes: Record<number, string> = { 1: 'st', 2: 'nd', 3: 'rd' };

    return `${day}${suffixes[day % 10] ?? 'th'}`;
}

export function describeSchedule(window: MaintenanceWindow): string {
    const at = window.start_time.slice(0, 5);

    switch (window.kind) {
        case 'once':
            return `${window.start_date} at ${at}`;
        case 'daily':
            return `Every day at ${at}`;
        case 'weekly': {
            const days = weekdaysFromMask(window.weekdays)
                .map((value) => weekdays[value - 1].short)
                .join(', ');

            return `Every ${days} at ${at}`;
        }
        case 'monthly':
            return `Every month on the ${ordinal(window.day_of_month ?? 1)} at ${at}`;
    }
}
