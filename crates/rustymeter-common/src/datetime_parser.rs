//! Rainmeter-compatible strftime date/time formatting (including Windows `%#` modifiers).

use chrono::{DateTime, Datelike, FixedOffset, Local, Timelike};

pub fn format_time(dt: &DateTime<FixedOffset>, format: &str) -> String {
    let mut out = String::with_capacity(format.len() + 16);
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let no_pad = if chars.peek() == Some(&'#') {
            chars.next();
            true
        } else if chars.peek() == Some(&'-') {
            chars.next();
            true
        } else {
            false
        };
        let Some(spec) = chars.next() else {
            out.push('%');
            break;
        };
        match spec {
            '%' => out.push('%'),
            'Y' => out.push_str(&format!("{:04}", dt.year())),
            'y' => push_num(&mut out, (dt.year() % 100) as u32, 2, no_pad),
            'm' => push_num(&mut out, dt.month(), 2, no_pad),
            'd' => push_num(&mut out, dt.day(), 2, no_pad),
            'e' => {
                if no_pad {
                    out.push_str(&dt.day().to_string());
                } else {
                    out.push_str(&format!("{:2}", dt.day()));
                }
            }
            'H' => push_num(&mut out, dt.hour(), 2, no_pad),
            'I' => {
                let h = match dt.hour() % 12 {
                    0 => 12,
                    v => v,
                };
                push_num(&mut out, h, 2, no_pad);
            }
            'M' => push_num(&mut out, dt.minute(), 2, no_pad),
            'S' => push_num(&mut out, dt.second(), 2, no_pad),
            'p' => out.push_str(if dt.hour() < 12 { "AM" } else { "PM" }),
            'P' => out.push_str(if dt.hour() < 12 { "am" } else { "pm" }),
            'A' => out.push_str(weekday_long(dt.weekday())),
            'a' => out.push_str(weekday_short(dt.weekday())),
            'B' => out.push_str(month_long(dt.month())),
            'b' | 'h' => out.push_str(month_short(dt.month())),
            'j' => push_num(&mut out, dt.ordinal(), 3, no_pad),
            'w' => out.push_str(&dt.weekday().num_days_from_sunday().to_string()),
            'u' => out.push_str(&dt.weekday().number_from_monday().to_string()),
            'U' => push_num(&mut out, week_number_sunday(dt.ordinal(), dt.weekday().num_days_from_sunday()), 2, no_pad),
            'W' => push_num(&mut out, week_number_monday(dt.ordinal(), dt.weekday().num_days_from_monday()), 2, no_pad),
            'x' => out.push_str(&format!("{:02}/{:02}/{:04}", dt.month(), dt.day(), dt.year())),
            'X' => out.push_str(&format!("{:02}:{:02}:{:02}", dt.hour(), dt.minute(), dt.second())),
            'c' => out.push_str(&format!(
                "{} {} {:02} {:02}:{:02}:{:02} {:04}",
                weekday_short(dt.weekday()),
                month_short(dt.month()),
                dt.day(),
                dt.hour(),
                dt.minute(),
                dt.second(),
                dt.year()
            )),
            'z' => {
                let secs = dt.offset().local_minus_utc();
                let sign = if secs >= 0 { '+' } else { '-' };
                let abs = secs.unsigned_abs();
                out.push_str(&format!("{sign}{:02}{:02}", abs / 3600, (abs % 3600) / 60));
            }
            'Z' => out.push_str(&dt.offset().to_string()),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            '#' => {}
            other => {
                out.push('%');
                out.push(other);
            }
        }
    }
    out
}

pub fn format_now_with_offset(format: &str, tz_hours: Option<f64>) -> String {
    let now_local = Local::now();
    let dt = if let Some(h) = tz_hours {
        let secs = (h * 3600.0).round() as i32;
        let offset = FixedOffset::east_opt(secs).unwrap_or_else(|| *now_local.offset());
        now_local.with_timezone(&offset)
    } else {
        now_local.fixed_offset()
    };
    format_time(&dt, format)
}

fn push_num(out: &mut String, val: u32, width: usize, no_pad: bool) {
    if no_pad {
        out.push_str(&val.to_string());
    } else {
        out.push_str(&format!("{val:0width$}"));
    }
}

fn week_number_sunday(ordinal: u32, wday_sun0: u32) -> u32 {
    (ordinal + 6 - wday_sun0) / 7
}

fn week_number_monday(ordinal: u32, wday_mon0: u32) -> u32 {
    (ordinal + 6 - wday_mon0) / 7
}

fn weekday_long(wd: chrono::Weekday) -> &'static str {
    match wd {
        chrono::Weekday::Mon => "Monday",
        chrono::Weekday::Tue => "Tuesday",
        chrono::Weekday::Wed => "Wednesday",
        chrono::Weekday::Thu => "Thursday",
        chrono::Weekday::Fri => "Friday",
        chrono::Weekday::Sat => "Saturday",
        chrono::Weekday::Sun => "Sunday",
    }
}

fn weekday_short(wd: chrono::Weekday) -> &'static str {
    match wd {
        chrono::Weekday::Mon => "Mon",
        chrono::Weekday::Tue => "Tue",
        chrono::Weekday::Wed => "Wed",
        chrono::Weekday::Thu => "Thu",
        chrono::Weekday::Fri => "Fri",
        chrono::Weekday::Sat => "Sat",
        chrono::Weekday::Sun => "Sun",
    }
}

fn month_long(m: u32) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

fn month_short(m: u32) -> &'static str {
    match m {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn format_specifiers_and_modifiers() {
        let off = FixedOffset::east_opt(0).unwrap();
        let dt = off.with_ymd_and_hms(2026, 3, 5, 9, 4, 7).unwrap();
        assert_eq!(format_time(&dt, "%H:%M:%S"), "09:04:07");
        assert_eq!(format_time(&dt, "%#I:%M %p"), "9:04 AM");
        assert_eq!(format_time(&dt, "%d.%m.%Y"), "05.03.2026");
        assert_eq!(format_time(&dt, "%#d %B %Y (%A)"), "5 March 2026 (Thursday)");
        assert_eq!(format_time(&dt, "100%%"), "100%");
    }
}
