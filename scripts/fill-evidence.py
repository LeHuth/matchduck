#!/usr/bin/env python3
"""Writes why a customer's theaters got their FFA numbers: one list for us, and one for the customer
without the names of other customers. Duplicate numbers come first, because customers ask about those.

Usage: scripts/fill-evidence.py CUSTOMER --out FOLDER [--url URL] [--token-file FILE]
                                [--preview-suggestions]

It reads the running app through its MCP endpoint and only sends SELECT statements. The token is in
the file `mcp-token` in the app data folder: pass it with --token-file, or its text in the
environment variable MATCHDUCK_MCP_TOKEN.

Files, `;`-separated for Excel:
  <customer>_evidence_<date>_INTERNAL.csv   everything, with sources, notes, and what needs a check
  <customer>_evidence_<date>_customer.csv   only numbers in the export, other customers left out
  <customer>_evidence_<date>_INTERNAL.json  the tables and stamps that the lists were made from

Sections: 1 duplicates, 2 numbers that differ from the reference, 3 all other filled numbers.
The customer's list has no suggestions that nobody accepted; --preview-suggestions adds them, to see
what the list would say, and marks the file as a preview.

Evidence only counts numbers that other databases had themselves, never numbers matchduck filled in.
"""

import argparse
import csv
import json
import os
import re
import sys
import unicodedata
import urllib.request
from collections import Counter, defaultdict
from dataclasses import dataclass
from datetime import datetime, timezone
from difflib import SequenceMatcher
from pathlib import Path

PAGE = 1000
# Sources a customer may see by name. Every other source counts as a customer's database, so a new
# source is withheld until someone adds it here.
PUBLIC_SOURCES = {"SHARC": "SHARC", "openair": "the open-air list for distributors"}
# Words that say nothing about which cinema it is.
GENERIC = {
    "kino", "kinos", "kinocenter", "filmtheater", "filmtheaterbetriebe", "lichtspiele", "theater", "cinema", "gmbh",
    "ev", "e", "v", "co", "kg", "der", "die", "das", "im", "in", "am", "an", "und", "inkl", "incl", "mit", "open", "air",
}

# A record for a cinema's screenings elsewhere or for someone else, not a second record of the cinema.
SPECIAL = re.compile(r"open ?-?air|auto ?kino|drive ?-?in|festival|sommerkino|freiluft|\bf\.|\bfuer\b|\bc/o")

WRONG, UNEXPLAINED, LINKED, SCREENINGS, OTHER_ADDRESS, OTHER_NAME, TWICE, THEIRS = (
    "existing number looks wrong",
    "assigned after a manual review",
    "both listed under this number",
    "open-air or special screenings of the cinema",
    "same name, other or no address",
    "same address, other name",
    "same cinema twice",
    "was double before",
)
UNLIKE = "other name and address"
CATEGORY_ORDER = [WRONG, UNEXPLAINED, LINKED, SCREENINGS, OTHER_ADDRESS, OTHER_NAME, TWICE, THEIRS]


def fold(text):
    text = (text or "").lower().replace("ß", "ss").replace("ä", "ae").replace("ö", "oe").replace("ü", "ue")
    return "".join(c for c in unicodedata.normalize("NFKD", text) if not unicodedata.combining(c))


def words(text):
    return re.findall(r"[a-z0-9]+", fold(text))


def town_words(city):
    return [word for word in words(city) if word not in ("a", "am", "an", "d", "der", "i", "im", "in", "ob", "ortsteil")]


def same_city(a, b):
    """One has all words of the other: Frankfurt and Frankfurt am Main, not Hagen and Hagenow."""
    a, b = town_words(a), town_words(b)
    if not a or not b:
        return False
    return set(a) <= set(b) or set(b) <= set(a) or "".join(a) == "".join(b)


def split_street(street):
    text = re.sub(r"str(asse|\.)?(?![a-z])", "str", fold(street))
    match = re.match(r"^(.*?)(\d+)\s*[a-z]?\b(?:\s*[-–/]\s*(\d+))?", text)
    name, first, last = match.groups() if match else (text, None, None)
    first = int(first) if first else None
    return re.sub(r"[^a-z]", "", name), first, max(int(last), first) if last else first


def same_street(a, b):
    (name_a, from_a, to_a), (name_b, from_b, to_b) = split_street(a), split_street(b)
    if not name_a or not name_b:
        return False
    short, long = sorted((name_a, name_b), key=len)
    alike = short == long or (len(short) >= 8 and long.endswith(short)) or SequenceMatcher(None, name_a, name_b).ratio() >= 0.85
    # Without a house number on both sides the street alone doesn't show it is the same house.
    if from_a is None and from_b is None:
        return alike
    return alike and None not in (from_a, from_b) and from_a <= to_b and from_b <= to_a


def same_name(a, b, city):
    skip = GENERIC | set(words(city))
    all_a, all_b = words(a), words(b)
    a, b = ([w for w in found if w not in skip] for found in (all_a, all_b))
    if not a or not b:
        # Kino Wolfratshausen in Wolfratshausen has only general words, so then all of them must agree.
        return bool(all_a) and "".join(all_a) == "".join(all_b)
    return set(a) <= set(b) or set(b) <= set(a) or SequenceMatcher(None, "".join(a), "".join(b)).ratio() >= 0.8


@dataclass
class Place:
    name: str
    street: str
    postal_code: str
    city: str

    def __str__(self):
        town = " ".join(part for part in (self.postal_code, self.city) if part)
        return ", ".join(part.strip() for part in (self.name, self.street, town) if part and part.strip())


@dataclass
class Theater:
    """A theater of the customer. role: existing (own number), filled (in the export), suggested, or None."""

    id: str
    place: Place
    current: int | None
    status: str
    reason: str
    ffa: int | None = None
    role: str | None = None
    origin: str = ""
    confirmed: str = ""
    decided_at: str = ""
    note: str = ""


@dataclass
class Record:
    """A number that another table had itself."""

    source: str
    id: str
    place: Place
    ffa: int
    closed: bool = False

    @property
    def public(self):
        return self.source in PUBLIC_SOURCES


def relation(a, b):
    """How two places are alike: (same name, same address)."""
    if not same_city(a.city, b.city):
        return False, False
    return same_name(a.name, b.name, a.city), same_street(a.street, b.street)


def is_same_cinema(a, b):
    """Name and address agree, or the name agrees and one side has no street."""
    name, address = relation(a, b)
    return name and (address or not (a.street or "").strip() or not (b.street or "").strip())


class App:
    def __init__(self, url, token):
        self.url, self.token = url, token

    def select(self, sql):
        if not re.match(r"\s*(SELECT|WITH)\b", sql):
            raise ValueError("only SELECT statements")
        body = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "query", "arguments": {"sql": sql}}}
        request = urllib.request.Request(
            self.url,
            json.dumps(body).encode(),
            {
                "Content-Type": "application/json",
                "Accept": "application/json, text/event-stream",
                "Authorization": f"Bearer {self.token}",
            },
        )
        with urllib.request.urlopen(request, timeout=60) as response:
            answer = json.load(response)
        if "error" in answer:
            sys.exit(f"matchduck refused the query: {answer['error'].get('message')}")
        result = answer["result"]
        text = result["content"][0]["text"]
        if result.get("isError"):
            sys.exit(f"The query failed: {text}\n{sql}")
        data = json.loads(text)
        return [dict(zip(data["columns"], row)) for row in data["rows"]]

    def all(self, sql, order):
        """Every row, page by page: the app returns at most 1,000 at a time."""
        rows = []
        while True:
            page = self.select(f"SELECT * FROM ({sql}) ORDER BY {order} LIMIT {PAGE} OFFSET {len(rows)}")
            rows += page
            if len(page) < PAGE:
                return rows


def literal(text):
    return "'" + text.replace("'", "''") + "'"


def place(row):
    return Place(row["name"] or "", row["street"] or "", row["postal_code"] or "", row["city"] or "")


def number(value):
    try:
        return int(value) or None
    except (TypeError, ValueError):
        return None


class Data:
    def __init__(self, app, customer):
        self.runs = app.select("SELECT * FROM matchduck_fill_runs ORDER BY customer")
        run = next((run for run in self.runs if run["customer"].lower() == customer.lower()), None)
        if not run:
            sys.exit(f"No fill run for {customer}. There are runs for {', '.join(run['customer'] for run in self.runs)}.")
        self.run, self.customer = run, run["customer"]
        mine = f"customer = {literal(self.customer)}"
        self.sources = app.select("SELECT DISTINCT source, source_table, loaded_at FROM matchduck_reference ORDER BY 1, 2")

        self.theaters = {}
        for row in app.all(f"SELECT * FROM matchduck_fill WHERE {mine}", "theater_id"):
            self.theaters[row["theater_id"]] = Theater(
                row["theater_id"], place(row), number(row["current_ffa"]), row["status"], row["reason"] or ""
            )
        for theater in self.theaters.values():
            if theater.current:
                theater.ffa, theater.role = theater.current, "existing"
        for row in app.all(f"SELECT * FROM matchduck_fill_decisions WHERE {mine}", "theater_id"):
            theater = self.theaters.get(row["theater_id"])
            if not theater:
                continue
            theater.note, theater.decided_at = row["note"] or "", row["decided_at"] or ""
            theater.origin, theater.confirmed = row["decided_by"], "yes" if row["confirmed"] else "no"
            if row["kind"] == "suggest" and not theater.current:
                theater.ffa, theater.role = number(row["ffa_nr"]), "suggested"
        for row in app.all(f"SELECT * FROM matchduck_fill_result WHERE {mine}", "theater_id"):
            theater = self.theaters.get(row["theater_id"])
            if theater and not theater.current:
                theater.ffa, theater.role = number(row["ffa_nr"]), "filled"
                if row["origin"] == "auto":
                    theater.origin, theater.confirmed = "automatic", ""

        self.candidates = {}
        for row in app.all(f"SELECT * FROM matchduck_fill_candidates WHERE {mine}", "theater_id, rank, ref_source, ref_id"):
            self.candidates.setdefault((row["theater_id"], number(row["ffa_nr"])), row)
        self.conflicts = {
            row["theater_id"]: row
            for row in app.all(f"SELECT * FROM matchduck_fill_conflicts WHERE {mine}", "theater_id")
        }

        self.records = []
        other = f"customer <> {literal(self.customer)} AND current_ffa > 0"
        for row in app.all(f"SELECT * FROM matchduck_fill WHERE {other}", "customer, theater_id"):
            self.records.append(Record(row["customer"], row["theater_id"], place(row), row["current_ffa"], row["status"] == "closed"))
        # A VS dump that is also a fill customer is in the records already.
        customer_tables = {run["source_table"] for run in self.runs}
        reference = "SELECT source, source_table, source_id, ffa_nr, name, street, postal_code, city FROM matchduck_reference"
        for row in app.all(reference, "source, source_table, source_id, ffa_nr, name"):
            if row["source_table"] not in customer_tables and number(row["ffa_nr"]):
                self.records.append(Record(row["source"], row["source_id"], place(row), number(row["ffa_nr"])))

        self.by_number, self.by_town = defaultdict(list), defaultdict(list)
        for record in self.records:
            self.by_number[record.ffa].append(record)
            for word in set(town_words(record.place.city)):
                self.by_town[word].append(record)

    def withheld(self):
        """The names that must not reach the customer: the other customers, and every source that isn't public."""
        own = {self.customer.lower()}
        own |= {s["source"].lower() for s in self.sources if s["source_table"] == self.run["source_table"]}
        names = {run["customer"] for run in self.runs} | {source["source"] for source in self.sources}
        # A database is also known without its VS prefix: VSTOBIS is TOBIS.
        names |= {name[2:] for name in names if name.upper().startswith("VS")}
        own |= {name[2:] for name in own if name.startswith("vs")}
        return sorted(name for name in names if name.lower() not in own and name not in PUBLIC_SOURCES)

    def of_cinema(self, where):
        """The records of this very cinema, whatever their number."""
        nearby = {id(record): record for word in town_words(where.city) for record in self.by_town.get(word, [])}
        return [record for record in nearby.values() if is_same_cinema(where, record.place)]

    def supporting(self, theater):
        """The records that have the theater's number, for a place with its name or its address."""
        return [record for record in self.by_number[theater.ffa] if any(relation(theater.place, record.place))]

    def contradicting(self, theater):
        """The records of this cinema with another number, leaving out hall numbers and open-air numbers."""
        return [
            record
            for record in self.of_cinema(theater.place)
            if record.ffa != theater.ffa and not is_hall_number(record.ffa, theater.ffa) and record.ffa < 1_000_000
        ]


def is_hall_number(value, cinema):
    return len(str(value)) == len(str(cinema)) + 2 and str(value).startswith(str(cinema))


def named(record):
    closed = ", closed" if record.closed else ""
    return f"{record.source} {record.id}{closed}: {record.place} = {record.ffa}"


def databases(records):
    """Who has it, in words: the public sources by name, the others as a count."""
    public = sorted({PUBLIC_SOURCES[record.source] for record in records if record.public})
    others = len({record.source for record in records if not record.public})
    parts = list(public)
    if others:
        parts.append(f"{others} other database{'s' if others > 1 else ''}")
    return parts[0] if len(parts) == 1 else ", ".join(parts[:-1]) + " and " + parts[-1] if parts else ""


def matched_as(data, theater, where):
    """The likeness, or the fill's own verdict where it read a town or street that this script can't."""
    found = likeness(theater.place, where)
    candidate = data.candidates.get((theater.id, theater.ffa))
    if found != UNLIKE or not candidate:
        return found
    if candidate["verdict"] == "sameName" and not theater.place.street.strip():
        return "same name, no address to compare"
    verdicts = {"same": "same name and address", "sameAddress": "same address, other name", "sameName": "same name, other address"}
    return verdicts.get(candidate["verdict"], found)


def likeness(a, b):
    name, address = relation(a, b)
    if name and address:
        return "same name and address"
    if address:
        return "same address, other name"
    if name and not (a.street.strip() and b.street.strip()):
        return "same name, no address to compare"
    if name:
        return "same name, other address"
    return UNLIKE


def cinema_of(data, theater):
    """The place the number belongs to and its source: the candidate the fill matched, or the best record of the
    number. A public record of the same cinema goes before another customer's, whose data is never quoted."""
    alike = sorted(data.supporting(theater), key=lambda record: (not record.public, not is_same_cinema(theater.place, record.place)))
    candidate = data.candidates.get((theater.id, theater.ffa))
    if candidate and (candidate["ref_source"] in PUBLIC_SOURCES or not (alike and alike[0].public)):
        return reference_place(candidate, "ref"), candidate["ref_source"]
    records = alike or sorted(data.by_number[theater.ffa], key=lambda record: (not record.public, record.closed, record.source))
    return (records[0].place, records[0].source) if records else (None, None)


def reference_place(row, prefix):
    return Place(*(row[f"{prefix}_{column}"] or "" for column in ("name", "street", "postal_code", "city")))


def other_number(data, theater):
    """Another number that more databases give this cinema than give it its own: (number, records)."""
    records = data.of_cinema(theater.place)
    own = {record.source for record in records if record.ffa == theater.ffa}
    others = defaultdict(list)
    for record in records:
        if record.ffa != theater.ffa and record.ffa < 1_000_000 and not is_hall_number(record.ffa, theater.ffa):
            others[record.ffa].append(record)
    if not others:
        return None
    best = max(others.items(), key=lambda item: (len({record.source for record in item[1]}), -item[0]))
    return best if len({record.source for record in best[1]}) > len(own) else None


def is_special(theater):
    return bool(SPECIAL.search(fold(theater.place.name)))


def pair(data, theater, other):
    """How another theater with the same number relates to one that gets it."""
    name, address = relation(theater.place, other.place)
    if (name or address) and is_special(theater) != is_special(other):
        return SCREENINGS
    if name and address:
        return TWICE
    if address:
        return OTHER_NAME
    if name:
        return OTHER_ADDRESS
    if other.role == "existing" and other_number(data, other):
        return WRONG
    return LINKED if data.supporting(theater) and data.supporting(other) else UNEXPLAINED


def categorize(data, group):
    """What a duplicate is: the relation between its theaters that needs the most explaining."""
    new = [theater for theater in group if theater.role != "existing"]
    found = {pair(data, theater, other) for theater in new for other in group if other is not theater}
    return next(category for category in CATEGORY_ORDER if category in found) if new else THEIRS


def lists(records):
    """The databases with their verb: SHARC lists, SHARC and 2 other databases list."""
    return f"{databases(records)} {'lists' if single(records) else 'list'}"


def has(records):
    return "has" if single(records) else "have"


def single(records):
    return len({record.source for record in records}) <= 1


def why(data, theater):
    """The basic reason for a filled number, safe for the customer."""
    where, source = cinema_of(data, theater)
    if not where:
        return f"{theater.ffa} was assigned in a manual review."
    records = data.supporting(theater)
    alike = matched_as(data, theater, where)
    if source not in PUBLIC_SOURCES:
        by = databases(records) or "another database"
        return f"{theater.ffa} comes from {by}. That cinema and your theater: {alike}."
    text = f"{theater.ffa} belongs to {where} ({PUBLIC_SOURCES[source]}). Compared with your theater: {alike}."
    others = [record for record in records if record.source != source]
    return f"{text} The number is also in {databases(others)}." if others else text


def about_duplicate(data, theater, group):
    """The reason for one theater of a duplicate, safe for the customer."""
    if theater.role == "existing":
        found = other_number(data, theater)
        if found and not any(all(relation(theater.place, other.place)) for other in group if other is not theater):
            value, records = found
            return (
                f"Your theater already had {theater.ffa}. {lists(records)} "
                f"this cinema under {value}. We changed nothing here; please check the number."
            )
        return f"Your theater already had {theater.ffa}. We changed nothing here."
    parts = [why(data, theater)]
    for other in group:
        if other is theater:
            continue
        verb = "already has" if other.role == "existing" else "also gets"
        label = f"Your theater {other.id} ({other.place}) {verb} {theater.ffa}"
        kind = pair(data, theater, other)
        if kind == WRONG:
            value, records = other_number(data, other)
            parts.append(f"{label}, but {lists(records)} that cinema under {value}. Please check the number of theater {other.id}.")
        elif kind == OTHER_ADDRESS:
            missing = not (theater.place.street.strip() and other.place.street.strip())
            parts.append(f"{label}: it has the same name, but {'one of the two has no address' if missing else 'another address'}.")
        else:
            parts.append(label + {
                TWICE: ": it is the same cinema, entered twice.",
                OTHER_NAME: ": it is at the same address under another name.",
                SCREENINGS: ": one of the two is for open-air or special screenings of the same cinema.",
                LINKED: ". The two have different names and addresses, but both are listed under this number.",
                UNEXPLAINED: ". The two have different names and addresses; the number was assigned after a manual review.",
            }[kind])
    return " ".join(parts)


def upper_first(text):
    return text[:1].upper() + text[1:]


def number_hint(theirs, reference):
    """A pattern that explains how a wrong number came about, if there is one."""
    if not reference:
        return ""
    if is_hall_number(theirs, reference):
        return f"{theirs} is a hall number: cinema {reference}, hall {str(theirs)[-2:]}."
    if reference >= 1_000_000:
        return f"{reference} is the number of an open-air venue, not of the cinema itself."
    a, b = str(theirs), str(reference)
    if len(a) == len(b) and sorted(a) == sorted(b):
        return f"{theirs} and {reference} have the same digits in another order, so it may be a typing error."
    if len(a) == len(b) and sum(x != y for x, y in zip(a, b)) == 1:
        return f"{theirs} and {reference} differ in one digit, so it may be a typing error."
    return ""


def about_difference(data, theater, conflict):
    reference = number(conflict["reference_ffa"])
    parts = [f"Your theater has {theater.ffa}. We changed nothing here."]
    records = data.of_cinema(theater.place)
    own = [record for record in records if record.ffa == theater.ffa]
    theirs = [record for record in records if record.ffa == reference]
    if reference:
        public = next((record for record in theirs if record.public), None)
        if public:
            parts.append(f"{upper_first(databases(theirs))} {has(theirs)} {reference} for {public.place}.")
        elif conflict["reference_source"] in PUBLIC_SOURCES:
            parts.append(f"{upper_first(PUBLIC_SOURCES[conflict['reference_source']])} has {reference} for {reference_place(conflict, 'reference')}.")
        else:
            parts.append(f"{upper_first(databases(theirs) or 'another database')} {has(theirs)} {reference} for a cinema with this name or address.")
    if own:
        parts.append(f"{theater.ffa} is also in {databases(own)} for this cinema.")
    holders = [record for record in data.by_number[theater.ffa] if not any(relation(theater.place, record.place))]
    if holders and not own:
        holder = sorted(holders, key=lambda record: not record.public)[0]
        parts.append(f"{theater.ffa} is listed for another cinema{f': {holder.place}' if holder.public else ''}.")
    hint = number_hint(theater.ffa, reference)
    if hint:
        parts.append(hint)
    return " ".join(parts)


def checks(data, theater, category=""):
    """What a person should look at before the number is defended to the customer."""
    found = []
    if category == UNEXPLAINED and theater.role != "existing":
        found.append("the script finds no link between the theaters: write the reason for the customer by hand")
    if theater.role in ("filled", "suggested"):
        if theater.role == "suggested":
            found.append("suggestion not accepted yet")
        elif theater.confirmed == "no":
            found.append("no person confirmed it")
        if not data.supporting(theater):
            found.append("no table has this number for this name or address")
        rivals = data.contradicting(theater)
        if rivals:
            found.append("other tables have " + ", ".join(str(ffa) for ffa in sorted({record.ffa for record in rivals})))
        if theater.origin == "person" and not theater.note:
            found.append("a person decided without a note")
    return "; ".join(found)


COMMON = ["section", "ffa_number", "case", "theater_id", "name", "street", "postal_code", "city", "number_is"]
INTERNAL = COMMON + [
    "check", "decided_by", "confirmed", "decided_at", "note", "supporting", "contradicting", "fill_reason", "text_for_customer",
]
CUSTOMER = COMMON + ["explanation"]
ROLE = {"existing": "already in your table", "filled": "filled in", "suggested": "suggested"}


def rows(data, with_suggestions):
    """The rows of one list, in order. The two lists differ in which theaters count, so each is built on its own."""
    roles = {"existing", "filled"} | ({"suggested"} if with_suggestions else set())
    theaters = [t for t in data.theaters.values() if t.role in roles and t.ffa and t.status != "closed"]
    by_number = defaultdict(list)
    for theater in theaters:
        by_number[theater.ffa].append(theater)
    number_order = lambda theater: (theater.role == "existing", int(theater.id) if theater.id.isdigit() else 0)

    result, shown = [], set()

    def add(section, theater, case, text):
        shown.add(theater.id)
        conflict = data.conflicts.get(theater.id)
        note = theater.note
        if conflict and conflict["assessment"]:
            note = f"{conflict['assessment']}: {conflict['assessment_note'] or ''}"
        where = theater.place
        result.append(
            {
                "section": section, "ffa_number": theater.ffa, "case": case, "theater_id": theater.id,
                "name": where.name, "street": where.street, "postal_code": where.postal_code, "city": where.city,
                "number_is": ROLE[theater.role], "check": checks(data, theater, case), "decided_by": theater.origin,
                "confirmed": theater.confirmed, "decided_at": theater.decided_at, "note": note,
                "supporting": " | ".join(named(record) for record in data.supporting(theater)),
                "contradicting": " | ".join(named(record) for record in data.contradicting(theater)),
                "fill_reason": theater.reason, "text_for_customer": text, "explanation": text,
            }
        )

    groups = [(categorize(data, group), ffa, group) for ffa, group in by_number.items() if len(group) > 1]
    # First the numbers the customer had already, then by how much there is to explain.
    groups.sort(key=lambda g: (g[0] == THEIRS, not any(t.role == "existing" for t in g[2]), CATEGORY_ORDER.index(g[0]), g[1]))
    for category, _, group in groups:
        for theater in sorted(group, key=number_order):
            add("1 duplicate", theater, category, about_duplicate(data, theater, group))
    for theater in sorted((t for t in theaters if t.id in data.conflicts and t.id not in shown), key=number_order):
        add("2 differs", theater, "differs from the reference", about_difference(data, theater, data.conflicts[theater.id]))
    for theater in sorted((t for t in theaters if t.role != "existing" and t.id not in shown), key=number_order):
        where, _ = cinema_of(data, theater)
        add("3 filled", theater, matched_as(data, theater, where) if where else "", why(data, theater))
    return result


def check_censored(lines, data):
    """Refuses to write a list whose own words name another customer. Cinemas can carry the same word, such as
    Filmwelt, so the quoted places of the customer and of the public sources are taken out first."""
    names = "|".join(re.escape(name) for name in data.withheld())
    pattern = re.compile(rf"(?<![a-z0-9])({names})(?![a-z0-9])", re.IGNORECASE)
    quoted = {str(theater.place) for theater in data.theaters.values()}
    quoted |= {str(record.place) for record in data.records if record.public}
    quoted |= {str(reference_place(row, "ref")) for row in data.candidates.values() if row["ref_source"] in PUBLIC_SOURCES}
    quoted = sorted((text for text in quoted if pattern.search(text)), key=len, reverse=True)
    for line in lines:
        text = f"{line['case']} {line['explanation']}"
        for place_text in quoted:
            text = text.replace(place_text, "")
        found = pattern.search(text)
        if found:
            sys.exit(f"Nothing written: the text for theater {line['theater_id']} contains {found.group()!r}, the name of another customer.")


def write(path, columns, lines):
    def safe(value):
        # Excel runs a cell that starts with one of these as a formula.
        text = " ".join(str(value).split()) if value is not None else ""
        return "'" + text if text[:1] in ("=", "+", "-", "@") else text

    with path.open("w", encoding="utf-8-sig", newline="") as file:
        writer = csv.writer(file, delimiter=";", lineterminator="\r\n")
        writer.writerow(columns)
        writer.writerows([safe(line[column]) for column in columns] for line in lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("customer")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--url", default="http://127.0.0.1:8817/mcp")
    parser.add_argument("--token-file", type=Path)
    parser.add_argument("--preview-suggestions", action="store_true")
    options = parser.parse_args()
    token = options.token_file.read_text().strip() if options.token_file else os.environ.get("MATCHDUCK_MCP_TOKEN", "")
    if not token:
        sys.exit("Give the token of the MCP endpoint with --token-file or in MATCHDUCK_MCP_TOKEN.")
    if not options.out.is_dir():
        sys.exit(f"{options.out} is not a folder")

    data = Data(App(options.url, token), options.customer)
    internal, customer = rows(data, True), rows(data, options.preview_suggestions)
    check_censored(customer, data)

    now = datetime.now(timezone.utc)
    stem = f"{re.sub(r'[^A-Za-z0-9_-]+', '_', data.customer)}_evidence_{now:%Y-%m-%d}"
    paths = [
        options.out / f"{stem}_INTERNAL.csv",
        options.out / f"{stem}_customer{'_PREVIEW' if options.preview_suggestions else ''}.csv",
        options.out / f"{stem}_INTERNAL.json",
    ]
    write(paths[0], INTERNAL, internal)
    write(paths[1], CUSTOMER, customer)
    made_from = {"writtenAt": f"{now:%Y-%m-%dT%H:%M:%SZ}", "run": data.run, "otherRuns": data.runs, "reference": data.sources}
    paths[2].write_text(json.dumps(made_from, indent=2, ensure_ascii=False, default=str) + "\n", encoding="utf-8")

    for label, lines in (("internal", internal), ("customer", customer)):
        print(f"== {label}: {len(lines)} rows")
        for section, count in Counter(line["section"] for line in lines).items():
            print(f"   {section}: {count}")
        numbers = {line["ffa_number"]: line["case"] for line in lines if line["section"] == "1 duplicate"}
        for case, count in Counter(numbers.values()).most_common():
            print(f"      {case}: {count} numbers")
    unconfirmed = sum(line["number_is"] == ROLE["filled"] and line["confirmed"] == "no" for line in customer)
    if unconfirmed:
        print(f"!! {unconfirmed} filled numbers in the customer's list were not confirmed by a person")
    by_hand = [line["theater_id"] for line in customer if line["case"] == UNEXPLAINED and line["number_is"] != ROLE["existing"]]
    if by_hand:
        print(f"!! write the reason by hand for theaters {', '.join(by_hand)}")
    for path in paths:
        print(path)


if __name__ == "__main__":
    main()
