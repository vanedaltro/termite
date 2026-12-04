//! Wall time for header clocks, kept separate from the scheduler's monotonic clock.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{Error, Invalidation, Mode, Session, WallTime};

/// Where a session reads the wall time that clocks display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WallClock {
    /// Sample the host's local date, time, offset and zone abbreviation.
    Host,
    /// Count from a fixed start, mapped to a scheduler instant.
    Fixed { start: WallTime, at: Duration },
}

impl WallClock {
    pub(crate) fn headless() -> Self {
        Self::Fixed {
            start: WallTime::EPOCH,
            at: Duration::ZERO,
        }
    }

    pub(crate) fn sample(&self, now: Duration) -> WallTime {
        match self {
            Self::Host => host_time().0,
            Self::Fixed { start, at } => {
                let elapsed = now.saturating_sub(*at).as_secs();
                start.saturating_add_seconds(i64::try_from(elapsed).unwrap_or(i64::MAX))
            }
        }
    }

    /// The real time until the displayed second changes, for host clocks.
    pub(crate) fn until_next_second(&self) -> Option<Duration> {
        match self {
            Self::Host => Some(host_time().1),
            Self::Fixed { .. } => None,
        }
    }
}

/// Sample the host wall time and the real time left in its current second.
fn host_time() -> (WallTime, Duration) {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = i64::try_from(since.as_secs()).unwrap_or(i64::MAX);
    let remaining = Duration::from_secs(1) - Duration::from_nanos(u64::from(since.subsec_nanos()));
    let time = local_time(seconds)
        .or_else(|| WallTime::new(seconds, 0).ok())
        .unwrap_or(WallTime::EPOCH);
    (time, remaining)
}

#[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple",
    target_os = "freebsd"
))]
fn local_time(seconds: i64) -> Option<WallTime> {
    let time = libc::time_t::try_from(seconds).ok()?;
    // SAFETY: `tm` is plain data that `localtime_r` fully initializes on success,
    // and both pointers are valid for the duration of the call.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            return None;
        }
        tm
    };
    let local = WallTime::new(seconds, i32::try_from(tm.tm_gmtoff).ok()?).ok()?;
    if tm.tm_zone.is_null() {
        return Some(local);
    }
    // SAFETY: a non-null `tm_zone` points to a NUL-terminated abbreviation owned by libc.
    let zone = unsafe { std::ffi::CStr::from_ptr(tm.tm_zone as *const libc::c_char) };
    Some(match zone.to_str() {
        Ok(zone) => local.clone().with_zone(zone).unwrap_or(local),
        Err(_) => local,
    })
}

/// Windows has no `tm_gmtoff` or zone abbreviation, so the offset is the
/// difference between the local calendar time and the UTC instant, and the
/// clock shows the offset without a zone name.
#[cfg(windows)]
fn local_time(seconds: i64) -> Option<WallTime> {
    let time = libc::time_t::try_from(seconds).ok()?;
    // SAFETY: `tm` is plain data that `localtime_s` fully initializes on
    // success, and both pointers are valid for the duration of the call.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_s(&mut tm, &time) != 0 {
            return None;
        }
        tm
    };
    let days = days_from_civil(
        i64::from(tm.tm_year) + 1900,
        i64::from(tm.tm_mon) + 1,
        i64::from(tm.tm_mday),
    );
    let local = days * 86_400
        + i64::from(tm.tm_hour) * 3_600
        + i64::from(tm.tm_min) * 60
        + i64::from(tm.tm_sec);
    WallTime::new(seconds, i32::try_from(local - seconds).ok()?).ok()
}

/// Days from 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil`).
#[cfg(any(windows, test))]
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple",
    target_os = "freebsd",
    windows
)))]
fn local_time(_seconds: i64) -> Option<WallTime> {
    None
}

impl Session {
    /// Read the wall time that header clocks display.
    ///
    /// Live terminals and the browser host sample the host's local time. A headless
    /// session starts at the Unix epoch in UTC and follows [`Session::advance_clock`].
    pub fn wall_time(&self) -> Result<WallTime, Error> {
        self.ensure_open()?;
        Ok(self.wall_clock.sample(self.scheduler.now()))
    }

    /// Start a headless session's wall time at `time` from the current scheduler instant.
    ///
    /// Elapsed timers, animations and earlier clock advances are unaffected.
    pub fn set_wall_time(&mut self, time: WallTime) -> Result<(), Error> {
        self.ensure_open()?;
        if !matches!(&self.mode, Mode::Headless) {
            return Err(Error::NotHeadless);
        }
        self.wall_clock = WallClock::Fixed {
            start: time,
            at: self.scheduler.now(),
        };
        Ok(())
    }

    /// Mark the painted clock stale when the sampled wall time moved since the last frame.
    pub(crate) fn invalidate_stale_clock(&mut self, now: Duration) -> WallTime {
        let painted = self
            .frame
            .as_ref()
            .is_some_and(|frame| frame.chrome_measurements.clock);
        let sample = self.wall_clock.sample(now);
        if painted && self.clock_sample.as_ref() != Some(&sample) {
            self.invalidate(Invalidation::Paint);
        }
        if self.progress_eta_painted() && self.motion_frame_time != Some(now) {
            self.invalidate(Invalidation::Paint);
        }
        sample
    }

    /// The current frame shows a progress ETA that counts down without new samples.
    fn progress_eta_painted(&self) -> bool {
        self.frame
            .as_ref()
            .is_some_and(|frame| frame.chrome_measurements.progress_eta)
    }

    /// The longest a live poll may wait before a displayed clock needs repainting.
    pub(crate) fn clock_refresh_wait(&self) -> Option<Duration> {
        // A counting-down ETA refreshes once per second, like the upstream status.
        let eta = self
            .progress_eta_painted()
            .then_some(Duration::from_secs(1));
        // A blinking caret wakes just after its next phase change.
        let blink = self.caret_blink_painted.map(|_| {
            let interval = crate::editor::CARET_BLINK_INTERVAL;
            let elapsed = self
                .scheduler
                .now()
                .saturating_sub(self.timeline.caret_epoch);
            let into = Duration::from_nanos(
                u64::try_from(elapsed.as_nanos() % interval.as_nanos()).unwrap_or_default(),
            );
            interval - into + Duration::from_millis(1)
        });
        let eta = match (eta, blink) {
            (Some(eta), Some(blink)) => Some(eta.min(blink)),
            (eta, blink) => eta.or(blink),
        };
        if !self
            .frame
            .as_ref()
            .is_some_and(|frame| frame.chrome_measurements.clock)
        {
            return eta;
        }
        // Wake just after the boundary so the new second is already visible.
        let clock = self
            .wall_clock
            .until_next_second()
            .map(|wait| wait + Duration::from_millis(1));
        match (clock, eta) {
            (Some(clock), Some(eta)) => Some(clock.min(eta)),
            (clock, eta) => clock.or(eta),
        }
    }

    /// Repaint a live terminal whose displayed clock is due, without any input.
    pub(crate) fn refresh_due_clock(&mut self) -> Result<(), Error> {
        if !matches!(&self.mode, Mode::Live(_)) {
            return Ok(());
        }
        if self.progress_eta_painted()
            || self.caret_blink_painted != self.caret_blink_phase(self.scheduler.now())
        {
            return self.draw().map(drop);
        }
        if !self
            .frame
            .as_ref()
            .is_some_and(|frame| frame.chrome_measurements.clock)
        {
            return Ok(());
        }
        if self.clock_sample.as_ref() != Some(&self.wall_clock.sample(self.scheduler.now())) {
            self.draw()?;
        }
        Ok(())
    }

    #[cfg(feature = "browser")]
    pub(crate) fn use_host_wall_time(&mut self) {
        self.wall_clock = WallClock::Host;
    }
}

#[cfg(test)]
mod tests {
    use super::days_from_civil;

    #[test]
    fn civil_dates_count_days_from_the_unix_epoch() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(2024, 2, 29), 19_782);
        assert_eq!(days_from_civil(2026, 12, 4), 20_791);
    }

    #[cfg(windows)]
    #[test]
    fn windows_local_time_has_a_whole_minute_offset() {
        let time = super::local_time(1_800_000_000).expect("localtime_s");
        assert_eq!(time.unix_seconds(), 1_800_000_000);
        assert_eq!(time.offset_seconds() % 60, 0);
    }
}
