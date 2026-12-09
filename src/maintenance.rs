use std::collections::HashMap;
use std::iter::successors;

use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;

use crate::models::{MaintenanceKind, MaintenanceWindow};

const MINUTES_PER_DAY: i32 = 24 * 60;

impl MaintenanceWindow {
    pub fn active_until(&self, now: Timestamp) -> Option<Timestamp> {
        let tz = TimeZone::get(&self.timezone).ok()?;
        let today = now.to_zoned_datetime(tz.clone()).date();
        let days_back = (self.duration_minutes + MINUTES_PER_DAY - 1) / MINUTES_PER_DAY;
        let duration = i64::from(self.duration_minutes).minutes();

        successors(Some(today), |day| day.yesterday().ok())
            .take(usize::try_from(days_back).unwrap_or(0) + 1)
            .filter(|day| self.runs_on(*day))
            .filter_map(|day| {
                let start = day
                    .to_datetime(self.start_time)
                    .to_zoned_datetime(tz.clone())
                    .ok()?
                    .timestamp();
                let end = start + duration;

                (start <= now && now < end).then_some(end)
            })
            .max()
    }

    fn runs_on(&self, day: Date) -> bool {
        match self.kind {
            MaintenanceKind::Once => self.start_date == Some(day),
            MaintenanceKind::Daily => true,
            MaintenanceKind::Weekly => self.weekdays & weekday_bit(day) != 0,
            MaintenanceKind::Monthly => self.day_of_month == Some(i16::from(day.day())),
        }
    }
}

pub fn weekday_bit(day: Date) -> i16 {
    1 << day.weekday().to_monday_zero_offset()
}

pub async fn maintenance_ends(now: Timestamp) -> laravel::Result<HashMap<u64, Timestamp>> {
    let windows = MaintenanceWindow::query()
        .with(MaintenanceWindow::monitors)
        .get()
        .await?;

    let mut ends: HashMap<u64, Timestamp> = HashMap::new();

    for window in &windows {
        let Some(end) = window.active_until(now) else {
            continue;
        };

        for monitor in window.monitors.iter() {
            let current = ends.entry(monitor.id).or_insert(end);
            *current = (*current).max(end);
        }
    }

    Ok(ends)
}
