//! Turns DuckDB result values into JSON for the UI and the MCP tools. Dates and times
//! become ISO 8601 text; integers beyond JavaScript's safe range and decimals become
//! text, so no digit is lost on the way to the webview.

use chrono::{DateTime, NaiveDate, NaiveTime};
use duckdb::types::{TimeUnit, Value};
use serde_json::{Map, Value as Json, json};

/// 2^53 - 1: above it a JavaScript number silently rounds.
const MAX_SAFE_INTEGER: i128 = 9_007_199_254_740_991;

pub fn to_json(value: Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Boolean(flag) => Json::Bool(flag),
        Value::TinyInt(number) => json!(number),
        Value::SmallInt(number) => json!(number),
        Value::Int(number) => json!(number),
        Value::UTinyInt(number) => json!(number),
        Value::USmallInt(number) => json!(number),
        Value::UInt(number) => json!(number),
        Value::BigInt(number) => integer(i128::from(number)),
        Value::UBigInt(number) => integer(i128::from(number)),
        Value::HugeInt(number) => integer(number),
        Value::UHugeInt(number) => Json::String(number.to_string()),
        // NaN and infinity have no JSON number; serde_json turns them into null.
        Value::Float(number) => json!(number),
        Value::Double(number) => json!(number),
        Value::Decimal(decimal) => Json::String(decimal.to_string()),
        Value::Text(text) | Value::Enum(text) => Json::String(text),
        Value::Blob(bytes) | Value::Geometry(bytes) => Json::String(hex(&bytes)),
        Value::Date32(days) => Json::String(date(days)),
        Value::Time64(unit, amount) => Json::String(time(unit, amount)),
        Value::Timestamp(unit, amount) => Json::String(timestamp(unit, amount)),
        Value::Interval {
            months,
            days,
            nanos,
        } => json!({ "months": months, "days": days, "nanos": nanos }),
        Value::List(items) | Value::Array(items) => {
            Json::Array(items.into_iter().map(to_json).collect())
        }
        Value::Struct(fields) => Json::Object(
            fields
                .iter()
                .map(|(name, field)| (name.clone(), to_json(field.clone())))
                .collect::<Map<_, _>>(),
        ),
        // Map keys can be any type, so the entries stay [key, value] pairs.
        Value::Map(entries) => Json::Array(
            entries
                .iter()
                .map(|(key, entry)| json!([to_json(key.clone()), to_json(entry.clone())]))
                .collect(),
        ),
        Value::Union(inner) => to_json(*inner),
        // `Value` is non-exhaustive: a type that a newer duckdb crate adds shows up as its debug text.
        other => Json::String(format!("{other:?}")),
    }
}

fn integer(number: i128) -> Json {
    if number.abs() <= MAX_SAFE_INTEGER {
        json!(number as i64)
    } else {
        Json::String(number.to_string())
    }
}

/// DuckDB's own text form for blobs, e.g. `\xCA\xFE`.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("\\x{byte:02X}")).collect()
}

fn date(days_since_epoch: i32) -> String {
    NaiveDate::from_ymd_opt(1970, 1, 1)
        .and_then(|epoch| epoch.checked_add_signed(chrono::Duration::days(days_since_epoch.into())))
        .map_or_else(
            || format!("{days_since_epoch} days after 1970-01-01"),
            |date| date.to_string(),
        )
}

fn time(unit: TimeUnit, amount: i64) -> String {
    let micros = unit.to_micros(amount);
    let seconds = micros.div_euclid(1_000_000);
    let nanos = micros.rem_euclid(1_000_000) * 1000;
    u32::try_from(seconds)
        .ok()
        .and_then(|seconds| NaiveTime::from_num_seconds_from_midnight_opt(seconds, nanos as u32))
        .map_or_else(
            || format!("{micros} µs after midnight"),
            |time| time.to_string(),
        )
}

fn timestamp(unit: TimeUnit, amount: i64) -> String {
    let micros = unit.to_micros(amount);
    DateTime::from_timestamp_micros(micros).map_or_else(
        || format!("{micros} µs after 1970-01-01"),
        |moment| moment.naive_utc().to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_integers_become_text() {
        assert_eq!(to_json(Value::BigInt(42)), json!(42));
        assert_eq!(
            to_json(Value::BigInt(i64::MAX)),
            json!("9223372036854775807")
        );
    }

    #[test]
    fn dates_and_times_become_iso_text() {
        assert_eq!(to_json(Value::Date32(19_000)), json!("2022-01-08"));
        assert_eq!(
            to_json(Value::Timestamp(TimeUnit::Second, 86_400 + 3_661)),
            json!("1970-01-02 01:01:01")
        );
        assert_eq!(
            to_json(Value::Time64(TimeUnit::Microsecond, 3_661_500_000)),
            json!("01:01:01.500")
        );
    }
}
