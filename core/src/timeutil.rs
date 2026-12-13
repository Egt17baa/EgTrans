//! Utilidades de tiempo. Todo el transporte del catálogo usa `Europe/Madrid`.
//! Se usa `jiff` con la base de datos de zonas horarias incluida, para no
//! depender del formato de tzdata de cada versión de Android.

use std::sync::OnceLock;

use jiff::{Timestamp, ToSpan, ZonedDateTime, civil, tz::TimeZone};

pub type Date = civil::Date;

pub fn madrid() -> &'static TimeZone {
    static TZ: OnceLock<TimeZone> = OnceLock::new();
    TZ.get_or_init(|| TimeZone::get("Europe/Madrid").unwrap_or(TimeZone::UTC))
}

pub fn now_epoch() -> i64 {
    Timestamp::now().as_second()
}

pub fn zoned(epoch: i64) -> ZonedDateTime {
    Timestamp::from_second(epoch)
        .unwrap_or_else(|_| Timestamp::now())
        .to_zoned_datetime(madrid().clone())
}

/// Fecha local (Madrid) de un instante.
pub fn local_date(epoch: i64) -> Date {
    zoned(epoch).date()
}

/// Instante (epoch) de una hora local en Madrid.
pub fn local_epoch(date: Date, hour: i8, minute: i8) -> i64 {
    date.at(hour, minute, 0, 0)
        .to_zoned_datetime(madrid().clone())
        .map(|z| z.timestamp().as_second())
        .unwrap_or(0)
}

pub fn add_days(date: Date, days: i64) -> Date {
    date.checked_add(days.days()).unwrap_or(date)
}

/// Día de la semana empezando en lunes = 0.
pub fn weekday_index(date: Date) -> usize {
    date.weekday().to_monday_zero_offset() as usize
}

/// Instante de referencia de un día de servicio GTFS: "mediodía menos 12 h",
/// que es correcto incluso en los días de cambio de hora.
pub fn service_day_base(date: Date) -> i64 {
    local_epoch(date, 12, 0) - 43_200
}

pub fn date_to_int(d: Date) -> i64 {
    i64::from(d.year()) * 10_000 + i64::from(d.month()) * 100 + i64::from(d.day())
}

pub fn int_to_date(v: i64) -> Option<Date> {
    let y = i16::try_from(v / 10_000).ok()?;
    let m = i8::try_from((v / 100) % 100).ok()?;
    let d = i8::try_from(v % 100).ok()?;
    Date::new(y, m, d).ok()
}

pub fn parse_gtfs_date(s: &str) -> Option<Date> {
    let s = s.trim();
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // Fechas razonables: fuera de este rango, recorrer los días no acabaría.
    let n: i64 = s.parse().ok()?;
    if !(20_000_101..=21_001_231).contains(&n) {
        return None;
    }
    int_to_date(n)
}

/// "8:30:00", "25:10:00" → segundos desde la base del día de servicio.
pub fn parse_gtfs_time(s: &str) -> Option<i64> {
    let mut it = s.trim().split(':');
    let h: i64 = it.next()?.trim().parse().ok()?;
    let m: i64 = it.next()?.trim().parse().ok()?;
    let sec: i64 = it
        .next()
        .map(|x| x.trim().parse().ok())
        .unwrap_or(Some(0))?;
    if it.next().is_some() || m >= 60 || sec >= 60 {
        return None;
    }
    Some(h * 3600 + m * 60 + sec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_times() {
        assert_eq!(parse_gtfs_time("8:30:00"), Some(30_600));
        assert_eq!(parse_gtfs_time(" 25:01:02 "), Some(90_062));
        assert_eq!(parse_gtfs_time("12:61:00"), None);
        assert_eq!(parse_gtfs_time("x"), None);
    }

    #[test]
    fn date_roundtrip() {
        let d = Date::new(2026, 12, 10).unwrap();
        assert_eq!(date_to_int(d), 20261210);
        assert_eq!(int_to_date(20261210), Some(d));
        assert_eq!(parse_gtfs_date("20261210"), Some(d));
        assert_eq!(parse_gtfs_date("2026121"), None);
        assert_eq!(weekday_index(d), 3); // jueves
        assert_eq!(add_days(d, 22), Date::new(2027, 1, 1).unwrap());
    }

    #[test]
    fn madrid_offset() {
        // 10/12/2026 08:00 en Madrid (CET, UTC+1) = 07:00 UTC.
        let e = local_epoch(Date::new(2026, 12, 10).unwrap(), 8, 0);
        assert_eq!(e, 1_796_886_000);
        assert_eq!(local_date(e), Date::new(2026, 12, 10).unwrap());
    }

    #[test]
    fn service_base_handles_dst() {
        // Último domingo de marzo de 2026: el día tiene 23 h. Según GTFS, las
        // horas se cuentan desde "mediodía − 12 h", así que 08:00:00 debe ser
        // las 08:00 locales (CEST) aunque la medianoche fuera en CET.
        let d = Date::new(2026, 3, 29).unwrap();
        assert_eq!(
            service_day_base(d) + parse_gtfs_time("08:00:00").unwrap(),
            local_epoch(d, 8, 0)
        );
    }
}
