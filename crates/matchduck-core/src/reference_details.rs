//! The details of one difference in the reference, for the person or the assistant who
//! assesses it: the original rows of both sides in every table of their source, who else
//! has each side's number and which differences involve it, and the cinemas that other
//! rows of the reference have at the same place under another number. Reads only.

use address_match::{Place, PlaceKey, Verdict, compare};
use duckdb::Connection;
use serde::Serialize;

use crate::catalog::Catalog;
use crate::error::Result;
use crate::fill_details::{self, NumberDetails, SourceRows};
use crate::reference::{self, IssueSide, ReferenceIssue, ReferenceStore};

const MAX_RELATED: usize = 20;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueDetails {
    pub issue: ReferenceIssue,
    /// A's rows, per table of its source that has the cinema, such as SHARC's hall sheet.
    pub a: Vec<SourceRows>,
    pub b: Vec<SourceRows>,
    /// Who has each side's number, once per number.
    pub numbers: Vec<NumberDetails>,
    /// Reference rows with another number that look like the cinema of a side.
    pub related: Vec<RelatedCinema>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatedCinema {
    /// `a` or `b`: the side it looks like.
    pub side: &'static str,
    /// `same`, `sameAddress`, or `sameName`.
    pub relation: &'static str,
    #[serde(flatten)]
    pub cinema: IssueSide,
}

pub fn details(connection: &Connection, store: &ReferenceStore, key: &str) -> Result<IssueDetails> {
    let issue = reference::issue(connection, store, key)?;
    let catalog = Catalog::read(connection)?;
    let rows = |side: &IssueSide| -> Vec<SourceRows> {
        let Some(source) = store.sources.iter().find(|known| known.name.eq_ignore_ascii_case(&side.source)) else {
            return Vec::new();
        };
        source
            .tables
            .iter()
            .map(|table| fill_details::source_rows(connection, &catalog, table, &side.id))
            .filter(|rows| rows.total > 0 || rows.problem.is_some())
            .collect()
    };
    let sides: Vec<(&'static str, &IssueSide)> =
        [("a", Some(&issue.a)), ("b", issue.b.as_ref())].into_iter().filter_map(|(name, side)| Some((name, side?))).collect();
    let mut numbers: Vec<u32> = Vec::new();
    for (_, side) in &sides {
        if let Ok(number) = side.ffa.parse::<u32>() {
            if !numbers.contains(&number) {
                numbers.push(number);
            }
        }
    }
    let number_details = numbers
        .iter()
        .map(|&number| fill_details::number_details(connection, true, number))
        .collect::<Result<Vec<_>>>()?;
    let related = related(connection, &sides)?;
    Ok(IssueDetails {
        a: rows(&issue.a),
        b: issue.b.as_ref().map(rows).unwrap_or_default(),
        numbers: number_details,
        related,
        issue,
    })
}

/// Rows of the reference that compare as the same place as a side but have another number.
fn related(connection: &Connection, sides: &[(&'static str, &IssueSide)]) -> Result<Vec<RelatedCinema>> {
    let key = |side: &IssueSide| {
        PlaceKey::new(&Place {
            name: &side.name,
            street: &side.street,
            postal_code: &side.postal_code,
            city: &side.city,
        })
    };
    let keys: Vec<PlaceKey> = sides.iter().map(|(_, side)| key(side)).collect();
    let mut related = Vec::new();
    for cinema in reference::rows(connection)? {
        let is_side = sides
            .iter()
            .any(|(_, side)| side.source.eq_ignore_ascii_case(&cinema.source) && side.id == cinema.id);
        if is_side {
            continue;
        }
        let place = key(&cinema);
        for ((name, side), side_key) in sides.iter().zip(&keys) {
            if side.ffa == cinema.ffa {
                continue;
            }
            let relation = match compare(side_key, &place).verdict {
                Verdict::Same => "same",
                Verdict::SameAddress => "sameAddress",
                Verdict::SameName => "sameName",
                Verdict::Different => continue,
            };
            related.push(RelatedCinema { side: name, relation, cinema: cinema.clone() });
        }
    }
    related.sort_by_key(|cinema| (cinema.side, cinema.relation != "same"));
    related.truncate(MAX_RELATED);
    Ok(related)
}
