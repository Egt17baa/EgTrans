//! Utilidades de tiempo. Todo el transporte español usa la zona `Europe/Madrid`
//! (salvo Canarias, que no tiene feeds en este catálogo).

use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use chrono_tz::{Europe::Madrid, Tz};

pub fn now_madrid() -> DateTime<Tz> {
    Utc::now().with_timezone(&Madrid)
}

pub fn from_epoch(epoch: i64) -> DateTime<Tz> {
    Madrid
        .timestamp_opt(epoch, 0)
        .single()
        .unwrap_or_else(now_madrid)
}

/// Instante de referencia de un día de servicio GTFS: "mediodía menos 12 h",
/// que es correcto incluso en los días de cambio de hora.
pub fn service_day_base(date: NaiveDate) -> i64 {
    let noon = date.and_hms_opt(12, 0, 0).expect("hora válida");
    Madrid
        .from_local_datetime(&noon)
        .single()
        .map(|d| d.timestamp())
        .unwrap_or_else(|| noon.and_utc().timestamp())
        - 43_200
}

/// Segundos transcurridos desde la base del día de servicio.
pub fn secs_since_base(date: NaiveDate, epoch: i64) -> i64 {
    epoch - service_day_base(date)
}

pub fn date_to_int(d: NaiveDate) -> i64 {
    i64::from(d.year()) * 10_000 + i64::from(d.month()) * 100 + i64::from(d.day())
}

pub fn int_to_date(v: i64) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(
        (v / 10_000) as i32,
        ((v / 100) % 100) as u32,
        (v % 100) as u32,
    )
}

pub fn parse_gtfs_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y%m%d").ok()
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
        let d = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
        assert_eq!(date_to_int(d), 20261210);
        assert_eq!(int_to_date(20261210), Some(d));
        assert_eq!(parse_gtfs_date("20261210"), Some(d));
    }

    #[test]
    fn service_base_handles_dst() {
        // Último domingo de marzo de 2026: el día tiene 23 h. Según GTFS, las
        // horas se cuentan desde "mediodía − 12 h", así que 08:00:00 debe ser
        // las 08:00 locales (CEST) aunque la medianoche fuera en CET.
        let d = NaiveDate::from_ymd_opt(2026, 3, 29).unwrap();
        let eight = Madrid
            .from_local_datetime(&d.and_hms_opt(8, 0, 0).unwrap())
            .single()
            .unwrap()
            .timestamp();
        assert_eq!(
            service_day_base(d) + parse_gtfs_time("08:00:00").unwrap(),
            eight
        );
    }
}
