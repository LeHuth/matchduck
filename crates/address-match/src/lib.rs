//! Decides whether two records name the same cinema, from name, street, postal code and
//! city. The name and city logic (folding, token similarity, the German word lists, postal
//! regions) is ported from sharc-api's `CinemaMatchScorer`, `CinemaMatchProfile` (`de` pack)
//! and `CinemaZipRules`, so a later change there can be carried over. It differs in three
//! ways: names compare symmetrically, a name of only generic words compares all its words,
//! and cities must agree token by token at the start or the end of one of their parts
//! (`Sylt / Westerland`, `Selsingen (für Zeven)`). The street and house number are new.
//! Pure functions, no I/O.

use strsim::{jaro_winkler, levenshtein};

/// Names agree from this similarity on.
const NAME_MIN: f64 = 0.6;
/// Names this similar in both directions tolerate different house numbers.
const NAME_NEAR_IDENTICAL: f64 = 0.95;
/// Street names agree from this Jaro-Winkler similarity on.
const STREET_MIN: f64 = 0.9;
/// Taken off the score when both postal codes are known, differ, and share a region.
const POSTAL_REGION_PENALTY: f64 = 0.1;
/// Leading digits that make one postal region (`CinemaZipRules::REGION_LENGTH`).
const POSTAL_REGION_DIGITS: usize = 2;
/// A postal code with fewer digits counts as unknown (`CinemaZipRules::MIN_KEY_DIGITS`).
const POSTAL_MIN_DIGITS: usize = 4;

/// `CinemaMatchProfile`'s `de` pack, unchanged.
const GENERIC_NAME_WORDS: [&str; 21] = [
    "kino", "kinos", "kinocenter", "filmtheater", "theater", "lichtspiele", "filmpalast", "cinema",
    "der", "die", "das", "the", "und", "am", "im", "in", "mit", "gmbh", "co", "kg", "imax",
];
const WEAK_CITY_WORDS: [&str; 4] = ["bad", "sankt", "st", "neu"];
const CITY_SEPARATORS: [&[&str]; 3] = [&["an", "der"], &["am"], &["a", "d"]];
/// Words between two places of one city field (`Fehmarn O.T.Burg`, `Selsingen (für Zeven)`).
const CITY_MARKERS: [&[&str]; 4] = [&["ot"], &["o", "t"], &["ortsteil"], &["fuer"]];
/// Words in front of a town name that make another town (`Königs Wusterhausen`).
const OTHER_TOWN_PREFIXES: [&str; 8] =
    ["gross", "klein", "alt", "ober", "unter", "nieder", "hohen", "koenigs"];
/// Words in front of a street name that sources write or leave out (`Am Holzmarkt`, `Holzmarkt`).
const STREET_ARTICLES: [&str; 13] =
    ["am", "an", "auf", "im", "in", "zum", "zur", "beim", "der", "die", "das", "dem", "den"];
/// Noise in names that the scorer's list lacks; years are dropped as well.
const NAME_NOISE_WORDS: [&str; 7] = ["incl", "inkl", "oa", "open", "air", "ev", "ek"];

/// One cinema as a source gives it. Empty strings mean unknown.
#[derive(Clone, Copy, Debug, Default)]
pub struct Place<'a> {
    pub name: &'a str,
    pub street: &'a str,
    pub postal_code: &'a str,
    pub city: &'a str,
}

/// The normalized form, computed once per record.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceKey {
    /// Folded name words without noise, generic words included.
    words: Vec<String>,
    street: String,
    house: Option<HouseNumber>,
    postal_code: String,
    /// The city's parts, the main place first.
    city: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq)]
struct HouseNumber {
    number: String,
    letter: Option<char>,
}

impl PlaceKey {
    /// Normalizes one record.
    pub fn new(place: &Place) -> PlaceKey {
        let (street, house) = split_street(without_article(&fold_field(place.street)));
        PlaceKey {
            words: name_words(&fold_field(place.name)),
            street,
            house,
            postal_code: postal_code(place.postal_code),
            city: city_parts(&fold_field(place.city)),
        }
    }

    /// Keys to group candidates by, so not every pair is compared: the postal code when
    /// known, and every city word that isn't weak, of every part of the city.
    pub fn blocks(&self) -> Vec<String> {
        let mut blocks = Vec::new();
        if !self.postal_code.is_empty() {
            blocks.push(self.postal_code.clone());
        }
        for part in &self.city {
            let strong: Vec<&String> =
                part.iter().filter(|word| !is_weak_city_word(word)).collect();
            let words = if strong.is_empty() { part.iter().collect() } else { strong };
            for word in words {
                if !blocks.contains(word) {
                    blocks.push(word.clone());
                }
            }
        }
        blocks
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Same cinema: address and name agree.
    Same,
    /// Same building, but the names don't agree: another cinema there, or a renamed one.
    SameAddress,
    /// Same town and name, but the address doesn't agree: moved, or a postal address.
    SameName,
    Different,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comparison {
    pub verdict: Verdict,
    /// 0.0–1.0, for ranking candidates of one verdict; 0.0 when the towns don't agree.
    pub score: f64,
    /// Street-name similarity, halved when the house numbers differ.
    pub street: f64,
    pub name: f64,
}

impl Comparison {
    /// The names agree, whether or not the address and the town do.
    pub fn names_agree(&self) -> bool {
        self.name >= NAME_MIN
    }
}

/// Compares two places; `compare(a, b)` equals `compare(b, a)`.
pub fn compare(a: &PlaceKey, b: &PlaceKey) -> Comparison {
    let (name, name_mutual) = name_similarity(a, b);
    let street_name = street_similarity(&a.street, &b.street);
    let houses_agree = house_numbers_agree(a.house.as_ref(), b.house.as_ref());
    let street = if houses_agree { street_name } else { street_name / 2.0 };

    let Some(penalty) = town_penalty(a, b) else {
        return Comparison { verdict: Verdict::Different, score: 0.0, street, name };
    };
    let address_agrees =
        street_name >= STREET_MIN && (houses_agree || name_mutual >= NAME_NEAR_IDENTICAL);
    let verdict = match (address_agrees, name >= NAME_MIN) {
        (true, true) => Verdict::Same,
        (true, false) => Verdict::SameAddress,
        (false, true) => Verdict::SameName,
        (false, false) => Verdict::Different,
    };
    let score = ((name + street) / 2.0 - penalty).clamp(0.0, 1.0);
    Comparison { verdict, score, street, name }
}

/// `None` when the towns don't agree, else the score penalty.
fn town_penalty(a: &PlaceKey, b: &PlaceKey) -> Option<f64> {
    let (pa, pb) = (&a.postal_code, &b.postal_code);
    if !pa.is_empty() && !pb.is_empty() {
        if pa == pb {
            return Some(0.0);
        }
        if pa[..POSTAL_REGION_DIGITS] != pb[..POSTAL_REGION_DIGITS] {
            return None;
        }
        return cities_compatible(&a.city, &b.city).then_some(POSTAL_REGION_PENALTY);
    }
    cities_compatible(&a.city, &b.city).then_some(0.0)
}

/// One city's main part agrees with any part of the other.
fn cities_compatible(a: &[Vec<String>], b: &[Vec<String>]) -> bool {
    let (Some(a_main), Some(b_main)) = (a.first(), b.first()) else {
        return false;
    };
    // Two side parts alone don't make one town: `Heide/Holstein`, `Neustadt (Holstein)`.
    a.iter().any(|part| parts_compatible(part, b_main))
        || b.iter().any(|part| parts_compatible(a_main, part))
}

/// Equal, or the shorter part matches the start or the end of the longer one at a token
/// boundary, typos tolerated per word.
fn parts_compatible(a: &[String], b: &[String]) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    // "Bad" against "Bad Homburg": weak words alone don't name a town.
    let only_weak = short.iter().all(|word| is_weak_city_word(word));
    if only_weak && short.len() < long.len() {
        return false;
    }
    let agree = |part: &[String]| short.iter().zip(part).all(|(x, y)| typo_similarity(x, y) >= 0.9);
    if agree(&long[..short.len()]) {
        return true;
    }
    let start = long.len() - short.len();
    // "Lutherstadt Wittenberg" is Wittenberg, "Neu-Ulm" and "Bad Homburg" are other towns.
    start > 0
        && !is_weak_city_word(&long[start - 1])
        && !OTHER_TOWN_PREFIXES.contains(&long[start - 1].as_str())
        && agree(&long[start..])
}

fn is_weak_city_word(word: &str) -> bool {
    WEAK_CITY_WORDS.contains(&word)
}

/// The name similarity and its mutual form (both names cover each other), each 0..1.
fn name_similarity(a: &PlaceKey, b: &PlaceKey) -> (f64, f64) {
    let a_all = without_city(&a.words, &a.city, &b.city);
    let b_all = without_city(&b.words, &a.city, &b.city);
    let a_distinct: Vec<&str> = a_all.iter().copied().filter(|word| !is_generic(word)).collect();
    let b_distinct: Vec<&str> = b_all.iter().copied().filter(|word| !is_generic(word)).collect();
    let generic_only = a_distinct.is_empty() || b_distinct.is_empty();
    let (x, y) = if generic_only { (&a_all, &b_all) } else { (&a_distinct, &b_distinct) };
    if x.is_empty() || y.is_empty() {
        return (0.0, 0.0);
    }

    let (xy, yx) = (coverage(x, y), coverage(y, x));
    let mutual = xy.min(yx);
    let tokens = if generic_only || x.len() == y.len() {
        mutual
    } else if x.len() < y.len() {
        xy
    } else {
        yx
    };
    let joined = typo_similarity(&a_all.concat(), &b_all.concat());
    (tokens.max(joined), mutual.max(joined))
}

/// The words without those of either city, unless nothing else is left.
fn without_city<'a>(
    words: &'a [String],
    city_a: &[Vec<String>],
    city_b: &[Vec<String>],
) -> Vec<&'a str> {
    let in_city = |word: &String| city_a.iter().chain(city_b).any(|part| part.contains(word));
    let kept: Vec<&str> = words
        .iter()
        .filter(|word| !in_city(word))
        .map(String::as_str)
        .collect();
    if kept.is_empty() { words.iter().map(String::as_str).collect() } else { kept }
}

fn is_generic(word: &str) -> bool {
    GENERIC_NAME_WORDS.contains(&word)
}

/// Mean best similarity of each token in `from` against the tokens in `against`.
fn coverage(from: &[&str], against: &[&str]) -> f64 {
    let sum: f64 = from
        .iter()
        .map(|token| against.iter().map(|other| token_similarity(token, other)).fold(0.0, f64::max))
        .sum();
    sum / from.len() as f64
}

/// Exact 1.0, prefix 0.9 (three letters and more), else as `typo_similarity`.
fn token_similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.len().min(b.len()) >= 3 && (a.starts_with(b) || b.starts_with(a)) {
        return 0.9;
    }
    typo_similarity(a, b)
}

/// Exact 1.0, one typo 0.9 (five letters and more), two typos 0.8 (eight and more), else 0.
fn typo_similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let longer = a.len().max(b.len());
    let allowed = if longer >= 8 { 2 } else if longer >= 5 { 1 } else { 0 };
    if allowed == 0 || a.len().abs_diff(b.len()) > allowed {
        return 0.0;
    }
    match levenshtein(a, b) {
        1 => 0.9,
        d if d <= allowed => 0.8,
        _ => 0.0,
    }
}

fn street_similarity(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    // Ordered, so the result can't depend on the argument order.
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    jaro_winkler(first, second)
}

fn house_numbers_agree(a: Option<&HouseNumber>, b: Option<&HouseNumber>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            let letters_agree = a.letter == b.letter || a.letter.is_none() || b.letter.is_none();
            a.number == b.number && letters_agree
        }
        _ => true,
    }
}

/// Lower case, umlauts spelled out, other accents stripped, whitespace collapsed; a
/// placeholder such as `<ohne>` or `<ohne Ort>` is empty.
fn fold_field(text: &str) -> String {
    let folded = fold(text);
    let folded = folded.split_whitespace().collect::<Vec<_>>().join(" ");
    if folded.starts_with('<') && folded.ends_with('>') { String::new() } else { folded }
}

fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match transliteration(c) {
            Some(replacement) => out.push_str(replacement),
            None if ('\u{300}'..='\u{36f}').contains(&c) => {}
            None => out.push(c),
        }
    }
    out
}

fn transliteration(c: char) -> Option<&'static str> {
    Some(match c {
        'ä' => "ae",
        'ö' => "oe",
        'ü' => "ue",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'þ' => "th",
        'à' | 'á' | 'â' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ō' | 'ŏ' | 'ő' | 'ø' => "o",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'ù' | 'ú' | 'û' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

/// Words of letters and digits in folded text.
fn words(folded: &str) -> impl Iterator<Item = &str> {
    folded.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty())
}

fn name_words(folded: &str) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for word in words(folded) {
        let noise = word.len() < 2 || NAME_NOISE_WORDS.contains(&word) || is_year(word);
        if !noise && !kept.iter().any(|k| k == word) {
            kept.push(word.to_string());
        }
    }
    kept
}

fn is_year(word: &str) -> bool {
    word.len() == 4 && (word.starts_with("19") || word.starts_with("20")) && word.bytes().all(|b| b.is_ascii_digit())
}

/// The city's parts, split at `/`, `(`, `,` and the markers, each with `st` as `sankt` and
/// cut at a separator (`an der`, `am`, `a. d.`).
fn city_parts(folded: &str) -> Vec<Vec<String>> {
    let mut parts: Vec<Vec<String>> = Vec::new();
    for text in folded.split(['/', '(', ',']) {
        let tokens: Vec<&str> =
            words(text).map(|word| if word == "st" { "sankt" } else { word }).collect();
        let mut piece: Vec<&str> = Vec::new();
        let mut i = 0;
        while i <= tokens.len() {
            let marker = CITY_MARKERS.iter().find(|marker| tokens[i..].starts_with(marker));
            if i < tokens.len() && marker.is_none() {
                piece.push(tokens[i]);
                i += 1;
                continue;
            }
            let part = cut_at_separator(&piece);
            if !part.is_empty() && !parts.contains(&part) {
                parts.push(part);
            }
            piece.clear();
            i += marker.map_or(1, |marker| marker.len());
        }
    }
    parts
}

fn cut_at_separator(tokens: &[&str]) -> Vec<String> {
    let cut = (1..tokens.len())
        .find(|&i| CITY_SEPARATORS.iter().any(|separator| tokens[i..].starts_with(separator)))
        .unwrap_or(tokens.len());
    tokens[..cut].iter().map(|word| word.to_string()).collect()
}

fn postal_code(text: &str) -> String {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < POSTAL_MIN_DIGITS { String::new() } else { digits }
}

/// The folded street without leading prepositions and articles (`Am Rossmarkt 7` is
/// `Rossmarkt 7`), unless no word would be left.
fn without_article(folded: &str) -> &str {
    let mut rest = folded;
    while let Some((word, after)) = rest.split_once(' ') {
        let still_named = after.chars().any(char::is_alphabetic);
        if !STREET_ARTICLES.contains(&word) || !still_named {
            break;
        }
        rest = after;
    }
    rest
}

/// The street name without spaces, punctuation and house number, `straße` as `str`; the
/// house number is the first number plus an optional single letter.
fn split_street(folded: &str) -> (String, Option<HouseNumber>) {
    let Some(start) = folded.find(|c: char| c.is_ascii_digit()) else {
        return (street_name(folded), None);
    };
    let end = folded[start..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(folded.len(), |i| start + i);
    let mut rest = &folded[end..];
    let mut letter = None;
    let after_blanks = rest.trim_start_matches(' ');
    let mut chars = after_blanks.chars();
    if let Some(c) = chars.next().filter(char::is_ascii_lowercase)
        && !chars.next().is_some_and(char::is_alphabetic)
    {
        letter = Some(c);
        rest = &after_blanks[1..];
    }
    let number = match folded[start..end].trim_start_matches('0') {
        "" => "0",
        number => number,
    };
    let house = HouseNumber { number: number.to_string(), letter };

    let before = &folded[..start];
    // A number in front ("7, avenue du Rock'n'Roll") puts the street after it.
    let name = if before.chars().any(char::is_alphabetic) { before } else { rest };
    (street_name(name), Some(house))
}

fn street_name(folded: &str) -> String {
    words(folded)
        .map(|word| match word.strip_suffix("strasse") {
            Some(stem) => format!("{stem}str"),
            None => word.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `name | street | postal code | city`, fields untrimmed.
    fn key(row: &str) -> PlaceKey {
        let fields: Vec<&str> = row.split('|').collect();
        assert_eq!(fields.len(), 4, "{row}");
        let [name, street, postal_code, city] = fields[..] else { unreachable!() };
        PlaceKey::new(&Place { name, street, postal_code, city })
    }

    fn named(name: &str) -> PlaceKey {
        PlaceKey::new(&Place { name, ..Place::default() })
    }

    fn name_score(a: &str, b: &str) -> f64 {
        compare(&named(a), &named(b)).name
    }

    fn city_parts_of(city: &str) -> Vec<Vec<String>> {
        city_parts(&fold_field(city))
    }

    /// The main part of the city.
    fn city(city: &str) -> Vec<String> {
        city_parts_of(city).into_iter().next().unwrap_or_default()
    }

    fn compatible(a: &str, b: &str) -> bool {
        cities_compatible(&city_parts_of(a), &city_parts_of(b))
    }

    const SAME: &[(&str, &str)] = &[
        ("Kinocenter Gernsbach | Bleichstr.40 | 76593 | Gernsbach", "Kinocenter Gernsbach | Bleichstraße 40 | | Gernsbach"),
        ("Luxor-Filmtheater | Marstallstr. 23 | | Schwetzingen", "Luxor Filmtheater Schwetzingen | Marstallstraße 23 | | Schwetzingen"),
        ("Cinema | Alter Hof 11 | | Ahlen", "Cinema Ahlen | Alter Hof 11 | | Ahlen"),
        ("Kur Lichtspiele | Kirchstr.5 | | Bad Rothenfelde", "Kur-Lichtspiele Bad Rothenfelde | Kirchstraße 5  | | Bad Rothenfelde"),
        ("Lichtblick | Süderstr. 22-24 | | Heide/Holstein", "Lichtblick | Süderstraße 22-24 | | Heide"),
        ("Kino Onikon Filminitiative e.V. | Zweibrücker Hof 4 | | Herdecke", "Kino Onikon - (Filminitiative e.v.) | \tZweibrücker Hof 4 | | Herdecke"),
        ("Brazil | Hirschgässle 7 a | | Schwäbisch-Gmünd", "Brazilkino incl. OA | Hirschgäßle 7  | | Schwäbisch Gmünd"),
        ("Filmhaus | Mainzer Str. 8 | | Saarbrücken", "Filmhaus Saarbrücken | Mainzer Straße 8 | | Saarbrücken"),
        ("Mike's Kino | Bernauer Str. 13 a | | Prien", "Mikes Kino incl. Open Air | Berauerstraße 13a | | Prien am Chiemsee"),
        ("Bali | Teltower Damm 33 | | Berlin", "Bali Kino Berlin | Teltower Damm 33 | | Berlin-Zehlendorf "),
        ("Kuki | Marienplatz 6 | | Landau/Isar", "KUKI Das Kultkino | Marienplatz 6 | | Landau an der Isar"),
        ("Kino-Center Rhein-Ahr | Hauptstr.67 | | Bad Neuenahr", "Kino-Center Rhein-Ahr e.K. (Scala) | Hauptstraße 67 | | Bad Neuenahr-Ahrweiler"),
        ("Der Tu-Film  | Arcisstr. 21 | | München", "der tu film - Filmclub an der Technischen Universität München e.V. | Arcisstraße 21 | | München"),
        ("Scala | Klosterstr. 5 | | Warendorf", "Scala-Studio Filmtheater | Klosterstraße 5 | | Warendorf"),
        ("Welttheater | Backofenstr. 5 | | Einbeck", "Welttheater-Einbeck  | Backofenstr. 5 | | Einbeck"),
        ("Linden-Theater | Lindenstr. 16 | | Frechen", "Linden-Theater / Frechen-Film e. V. | Lindenstraße 16 | | Frechen"),
        ("Cineplex | Kressensteiner Str. 21 | | Kulmbach", "Cineplex Kulmbach + OA Thurnau | Kressenstein 21 | | Kulmbach"),
        ("Das neue Capitol | Im Herrengarten 8 | | Bad Berleburg", " Das neue Capitol  | Im Herrengarten 1 | | Bad Berleburg"),
    ];

    const SAME_ADDRESS: &[(&str, &str)] = &[
        ("EM | Bolzstr. 4 | | Stuttgart", "Gloria | \tBolzstr. 4 | | Stuttgart"),
        ("Cinema | Königstr. 22 | | Stuttgart", "Kino EM | \tKönigsstr. 22 | | Stuttgart"),
        ("Cinema-Kinos | Rossmarkt 7 | | Frankfurt", "Eldorado | Rossmarkt 7 | | Frankfurt am Main"),
        ("Cineplex Titania | Gutsmuthsstr. 27 - 28 | | Berlin", "Cinema Bundesallee / Cinema am Walther-Schreiber-Platz | Gutsmuthsstr. 27 - 28 | | Berlin"),
        ("Kino am Olympiasee | Arcisstr. 21 | | München", "der tu film - Filmclub an der Technischen Universität München e.V. | Arcisstraße 21 | | München"),
        ("Kinostar Arthaus | Kirchbrunnenstr. 3 | | Heilbronn", "Universum (Kinostar) | Kirchbrunnenstr. 3  | | Heilbronn"),
        ("Cinemathek | Bischofsgartenstr. 1 | | Köln", "Filmforum im Museum Ludwig | Bischofsgartenstr. 1 | | Köln"),
        ("Gemeinde Kirchlengern | Rathausplatz 1 | | Kirchlengern", "Kommunales Kino Lichtblick Kirchlengern | \tRathausplatz 1 | | Kirchlengern"),
    ];

    const SAME_NAME: &[(&str, &str)] = &[
        ("Ring | Spitalgraben 2 a | | Amberg", "Ring Theater | Hörmannstr.10 | | Amberg"),
        ("Park | Zwanziger Str. 3 | | Lindau", "Parktheater inkl. Open Air 2024 | Dreierstrasse 7-9 | | Lindau"),
    ];

    const DIFFERENT: &[(&str, &str)] = &[
        ("Capitol | Biegenstr. 8 | 35037 | Marburg", "Studentischer Filmclub Marburg | Deutschhausstr. 32 | 35037 | Marburg"),
        ("UCI Kino Gera | Reichsstr. 3 | | Gera", "Kino im COMMA | Heinrichstr. 47 | | Gera"),
        ("Kino am Tegernsee | Karl-Theodor-Str. 63 | | Rottach-Egern", "FT Thalia / Hollywood (Cineplex) | Moritzstr. 6 | | Wiesbaden"),
        ("Obscura | Schillerstr. 1 | | Ulm", "Obscura - Filmkunst im Roxy | Marlene-Dietrich-Str. 11 | | Neu-Ulm"),
        ("Cineplex | Hauptstr. 1 | 10115 | Berlin", "Cineplex | Hauptstr. 1 | 80331 | München"),
    ];

    /// Name and street agree, the cities are written differently.
    const CITY_VARIANTS_SAME: &[(&str, &str)] = &[
        ("Central | Markt 1 | | Lutherstadt  Wittenberg", "Central | Markt 1 | | Wittenberg"),
        ("Central | Markt 1 | | Ostseebad Kühlungsborn", "Central | Markt 1 | | Kühlungsborn"),
        ("Central | Markt 1 | | Sylt / Westerland", "Central | Markt 1 | | Westerland"),
        ("Central | Markt 1 | | Fehmarn O.T.Burg", "Central | Markt 1 | | Burg/Fehmarn"),
        ("Central | Markt 1 | | Leuna /OT Günthersdorf", "Central | Markt 1 | | Günthersdorf"),
        ("Central | Markt 1 | | Selsingen (für Zeven)", "Central | Markt 1 | | Zeven"),
        ("Central | Markt 1 | | Kelkheim (für Kronberg)", "Central | Markt 1 | | Kronberg"),
        ("Central | Markt 1 | | Südlohn (Dülmen)", "Central | Markt 1 | | Dülmen"),
        ("Central | Markt 1 | | St. Ingbert", "Central | Markt 1 | | Sankt Ingbert"),
    ];

    /// Name and street agree, the cities are other towns.
    const CITY_VARIANTS_DIFFERENT: &[(&str, &str)] = &[
        ("Central | Markt 1 | | Ulm", "Central | Markt 1 | | Neu-Ulm"),
        ("Central | Markt 1 | | Homburg", "Central | Markt 1 | | Bad Homburg"),
        ("Central | Markt 1 | | Wusterhausen", "Central | Markt 1 | | Königs Wusterhausen"),
        ("Central | Markt 1 | 60311 | Frankfurt am Main", "Central | Markt 1 | 15230 | Frankfurt (Oder)"),
        ("Central | Markt 1 | | Selsingen (für Zeven)", "Central | Markt 1 | | Bremervörde"),
        ("Central | Markt 1 | | Heide/Holstein", "Central | Markt 1 | | Neustadt (Holstein)"),
    ];

    fn assert_verdicts(pairs: &[(&str, &str)], expected: Verdict) {
        let failures: Vec<String> = pairs
            .iter()
            .filter_map(|(a, b)| {
                let comparison = compare(&key(a), &key(b));
                (comparison.verdict != expected).then(|| format!("{a}  vs  {b}: {comparison:?}"))
            })
            .collect();
        assert!(failures.is_empty(), "expected {expected:?}:\n{}", failures.join("\n"));
    }

    #[test]
    fn same_pairs_are_same() {
        assert_verdicts(SAME, Verdict::Same);
    }

    #[test]
    fn same_address_pairs_are_same_address_and_never_same() {
        assert_verdicts(SAME_ADDRESS, Verdict::SameAddress);
    }

    #[test]
    fn same_name_pairs_are_same_name() {
        assert_verdicts(SAME_NAME, Verdict::SameName);
    }

    #[test]
    fn different_pairs_are_different() {
        assert_verdicts(DIFFERENT, Verdict::Different);
    }

    #[test]
    fn cities_written_differently_still_make_one_town() {
        assert_verdicts(CITY_VARIANTS_SAME, Verdict::Same);
    }

    #[test]
    fn other_towns_stay_different_however_the_city_is_written() {
        assert_verdicts(CITY_VARIANTS_DIFFERENT, Verdict::Different);
    }

    #[test]
    fn compare_is_symmetric_for_every_pair_of_example_records() {
        let tables =
            [SAME, SAME_ADDRESS, SAME_NAME, DIFFERENT, CITY_VARIANTS_SAME, CITY_VARIANTS_DIFFERENT];
        let rows: Vec<&str> = tables
            .iter()
            .flat_map(|pairs| pairs.iter().flat_map(|(a, b)| [*a, *b]))
            .collect();
        for a in &rows {
            for b in &rows {
                assert_eq!(compare(&key(a), &key(b)), compare(&key(b), &key(a)), "{a}  vs  {b}");
            }
        }
    }

    #[test]
    fn score_ranks_a_full_match_above_a_partial_one() {
        let same = compare(&key("Scala | Klosterstr. 5 | | Warendorf"), &key("Scala | Klosterstraße 5 | | Warendorf"));
        let moved = compare(&key("Scala | Klosterstr. 5 | | Warendorf"), &key("Scala | Marktplatz 2 | | Warendorf"));
        assert_eq!(same.score, 1.0);
        assert!(moved.score < same.score, "{moved:?}");
    }

    #[test]
    fn fields_fold_case_umlauts_accents_and_whitespace() {
        assert_eq!(fold_field("  \tMÜNCHEN  Straße\t"), "muenchen strasse");
        assert_eq!(fold_field("Cinéma Øst Æble Łódź"), "cinema ost aeble lodz");
        assert_eq!(fold_field("Cine\u{301}ma"), "cinema");
        assert_eq!(fold_field("<ohne>"), "");
        assert_eq!(fold_field("<ohne Ort>"), "");
    }

    #[test]
    fn street_spellings_of_strasse_normalize_alike() {
        let spellings =
            ["Hamburger Straße", "Hamburgerstr.", "Hamburger Str", "Hamburger Strasse", "Hamburgerstraße"];
        for street in spellings {
            assert_eq!(split_street(&fold_field(street)), ("hamburgerstr".to_string(), None), "{street}");
        }
    }

    #[test]
    fn names_agree_follows_the_name_also_when_the_town_differs() {
        let agree = |a: &str, b: &str| compare(&key(a), &key(b)).names_agree();
        for (a, b) in SAME.iter().chain(SAME_NAME) {
            assert!(agree(a, b), "{a}  vs  {b}");
        }
        for (a, b) in SAME_ADDRESS {
            assert!(!agree(a, b), "{a}  vs  {b}");
        }
        let operator = compare(&key("Central | Markt 1 | 89073 | Ulm"), &key("Central Kino | Hauptstr. 9 | | Bonn"));
        assert_eq!(operator.verdict, Verdict::Different);
        assert!(operator.names_agree());
        assert!(!agree("Capitol | Biegenstr. 8 | 35037 | Marburg", "Studentischer Filmclub Marburg | Deutschhausstr. 32 | 35037 | Marburg"));
    }

    #[test]
    fn a_leading_article_of_the_street_does_not_count() {
        let pairs: &[(&str, &str)] = &[
            ("Central | Am Rossmarkt 7 | | Frankfurt am Main", "Central-Kino | Rossmarkt 7 | 60311 | Frankfurt"),
            ("Central | Am Oberen Marienbach 3 | | Schweinfurt", "Central | Oberer Marienbach 3 | | Schweinfurt"),
            ("Central | An der Alten Fahrt 2 | | Ulm", "Central | Alten Fahrt 2 | | Ulm"),
            ("Central | In Wöhrden 1 | | Tuttlingen", "Central | Im Wöhrden 1 | | Tuttlingen"),
        ];
        assert_verdicts(pairs, Verdict::Same);
        assert_eq!(without_article("am 7"), "am 7");
        assert_eq!(without_article("unter den linden 1"), "unter den linden 1");
    }

    #[test]
    fn house_numbers_split_off_in_every_form() {
        let cases: &[(&str, &str, Option<(&str, Option<char>)>)] = &[
            ("Hauptstr.67", "hauptstr", Some(("67", None))),
            ("Süderstr. 22-24", "suederstr", Some(("22", None))),
            ("Gutsmuthsstr. 27 - 28", "gutsmuthsstr", Some(("27", None))),
            ("Bernauer Str. 13 a", "bernauerstr", Some(("13", Some('a')))),
            ("Berauerstraße 13a", "berauerstr", Some(("13", Some('a')))),
            ("7, avenue du Rock'n'Roll", "avenuedurocknroll", Some(("7", None))),
            ("An Der Alten Fahrt", "anderaltenfahrt", None),
            ("Teltower Damm 033", "teltowerdamm", Some(("33", None))),
            ("<ohne>", "", None),
            ("", "", None),
        ];
        for (street, name, house) in cases {
            let expected =
                house.map(|(number, letter)| HouseNumber { number: number.to_string(), letter });
            assert_eq!(split_street(&fold_field(street)), (name.to_string(), expected), "{street}");
        }
    }

    #[test]
    fn house_numbers_agree_on_the_number_and_tolerate_a_missing_letter() {
        let house = |text: &str| split_street(text).1;
        assert!(house_numbers_agree(house("x 13a").as_ref(), house("x 13").as_ref()));
        assert!(house_numbers_agree(house("x 13a").as_ref(), house("x").as_ref()));
        assert!(!house_numbers_agree(house("x 13a").as_ref(), house("x 13b").as_ref()));
        assert!(!house_numbers_agree(house("x 8").as_ref(), house("x 1").as_ref()));
    }

    #[test]
    fn cities_compare_by_token_prefix() {
        let compatible_pairs = [
            ("Prien", "Prien am Chiemsee"),
            ("Berlin", "Berlin-Zehlendorf"),
            ("Bad Neuenahr", "Bad Neuenahr-Ahrweiler"),
            ("Landau/Isar", "Landau an der Isar"),
            ("Frankfurt", "Frankfurt am Main"),
            ("Heide/Holstein", "Heide"),
            ("Schwäbisch-Gmünd", "Schwäbisch Gmünd"),
            ("Bad", "Bad"),
        ];
        for (a, b) in compatible_pairs {
            assert!(compatible(a, b), "{a} vs {b}");
            assert!(compatible(b, a), "{b} vs {a}");
        }
        let incompatible_pairs = [
            ("Ulm", "Neu-Ulm"),
            ("Schwäbisch Hall", "Schwäbisch Gmünd"),
            ("Ulm", "Ulmen"),
            ("Bad", "Bad Homburg"),
            ("Berlin", ""),
            ("<ohne Ort>", "<ohne Ort>"),
        ];
        for (a, b) in incompatible_pairs {
            assert!(!compatible(a, b), "{a} vs {b}");
            assert!(!compatible(b, a), "{b} vs {a}");
        }
    }

    #[test]
    fn equal_postal_codes_make_one_town_even_with_other_city_names() {
        let a = key("Kinocenter | Bleichstr. 40 | 76593 | Gernsbach");
        let b = key("Kinocenter | Bleichstr. 40 | 76593 | Obertsrot");
        assert_eq!(compare(&a, &b).verdict, Verdict::Same);
    }

    #[test]
    fn postal_codes_of_different_regions_rule_out_a_compatible_city() {
        let a = key("Lichtburg | Bahnhofstr. 1 | 60311 | Frankfurt am Main");
        let b = key("Lichtburg | Bahnhofstr. 1 | 15230 | Frankfurt (Oder)");
        assert_eq!(compare(&a, &b).verdict, Verdict::Different);
    }

    #[test]
    fn postal_codes_of_one_region_lower_the_score_and_a_missing_code_is_neutral() {
        let a = key("Lichtburg | Bahnhofstr. 1 | 10115 | Berlin");
        let near = compare(&a, &key("Lichtburg | Bahnhofstr. 1 | 10117 | Berlin"));
        let unknown = compare(&a, &key("Lichtburg | Bahnhofstr. 1 | | Berlin"));
        assert_eq!(near.verdict, Verdict::Same);
        assert_eq!(unknown.verdict, Verdict::Same);
        assert!(near.score < unknown.score, "{near:?} {unknown:?}");
        assert_eq!(postal_code("D-123"), "");
        assert_eq!(postal_code(" 01067 "), "01067");
    }

    #[test]
    fn blocks_are_the_postal_code_and_every_strong_city_word() {
        assert_eq!(key("Kino | | 76593 | Gernsbach").blocks(), ["76593", "gernsbach"]);
        assert_eq!(key("Kino | | | Bad Neuenahr-Ahrweiler").blocks(), ["neuenahr", "ahrweiler"]);
        assert_eq!(key("Kino | | | Fehmarn O.T.Burg").blocks(), ["fehmarn", "burg"]);
        assert_eq!(key("Kino | | | Frankfurt am Main").blocks(), ["frankfurt"]);
        assert_eq!(key("Kino | | | Bad").blocks(), ["bad"]);
        assert_eq!(key("Kino | | | <ohne Ort>").blocks(), Vec::<String>::new());
    }

    #[test]
    fn records_of_compatible_cities_share_a_block() {
        for (a, b) in SAME.iter().chain(CITY_VARIANTS_SAME) {
            let (a_blocks, b_blocks) = (key(a).blocks(), key(b).blocks());
            assert!(a_blocks.iter().any(|block| b_blocks.contains(block)), "{a}  vs  {b}");
        }
    }

    #[test]
    fn name_noise_years_and_the_city_do_not_count() {
        assert_eq!(key("Parktheater inkl. Open Air 2024 e.V. | | | Lindau").words, ["parktheater"]);
        assert_eq!(name_score("Cinema", "Cinema Ahlen"), 0.5);
        assert_eq!(compare(&key("Cinema | | | Ahlen"), &key("Cinema Ahlen | | | Ahlen")).name, 1.0);
    }

    // Ported from CinemaMatchScorerTest::nameCases.

    #[test]
    fn name_similarity_grades_typos_prefixes_and_glued_words() {
        let cases: &[(&str, &str, f64, f64)] = &[
            ("Filmpalast Nord", "Filmpalast Nord", 1.0, 1.0),
            ("CINÉ-STAR Münster", "Cine Star Muenster", 0.9, 1.0),
            ("Twin - Der Filmpalast", "Twin Kino GmbH", 1.0, 1.0),
            ("Lichtburg Essen", "Lichtbrug Essen", 0.9, 0.96),
            ("Metropolis", "Metroplois", 0.8, 0.9),
            ("Rex", "Rax", 0.0, 0.0),
            ("Metro Nord", "Metropol Nord", 0.9, 1.0),
            ("CinemaXX Nord", "Cinema XX Nord", 0.9, 1.0),
            ("Metro Pol", "Metropol", 0.9, 1.0),
            ("Metropol", "Lichtburg", 0.0, 0.0),
            ("Cinépolis Plaza Satélite", "Cinepolis Plaza Satelite", 1.0, 1.0),
            ("São Luís", "SÃO LUÍS", 1.0, 1.0),
            ("Colón", "Colon", 1.0, 1.0),
            ("Kino Øst", "Kino Ost", 1.0, 1.0),
        ];
        for (a, b, min, max) in cases {
            for (x, y) in [(a, b), (b, a)] {
                let similarity = name_score(x, y);
                assert!((*min..=*max).contains(&similarity), "{x} vs {y}: {similarity}");
            }
        }
    }

    #[test]
    fn changed_kino_against_kino_nord_no_longer_scores_zero_because_all_words_compare() {
        let similarity = name_score("Kino", "Kino Nord");
        assert!(similarity > 0.0 && similarity < NAME_MIN, "{similarity}");
        assert_eq!(name_score("Kinocenter", "Kino Center"), 1.0);
    }

    #[test]
    fn changed_metropol_against_metropol_zentrum_scores_the_same_both_ways_by_shorter_coverage() {
        let forward = name_score("Metropol", "Metropol Zentrum");
        assert_eq!(forward, name_score("Metropol Zentrum", "Metropol"));
        assert_eq!(forward, 1.0);
    }

    // Ported from CinemaMatchScorerTest::cityCases (the `de` ones).

    #[test]
    fn city_cases_of_the_scorer_that_still_hold() {
        assert!(compatible("Berlin Mitte", "Berlin"));
        assert!(compatible("Frankfurt", "Frankfurt am Main"));
        assert!(compatible("MÜNCHEN", "Muenchen"));
        assert!(compatible("Düseldorf", "Düsseldorf"));
        assert!(!compatible("Bad Homburg", "Bad Vilbel"));
        assert!(compatible("Bad Homburg", "Bad Homburg vor der Höhe"));
        assert!(!compatible("Neu-Ulm", "Ulm"));
        assert!(compatible("São Paulo", "Sao Paulo"));
        assert!(!compatible("Sankt", "Sankt Augustin"));
    }

    #[test]
    fn changed_cities_follow_the_token_prefix_rule_not_the_first_word_after_weak_words() {
        assert!(!compatible("Schwäbisch Hall", "Schwäbisch Gmünd"));
        assert!(!compatible("Berlin Mitte", "Berlin Spandau"));
    }

    #[test]
    fn city_parts_markers_suffixes_and_sankt() {
        let compatible_pairs = [
            ("Lutherstadt  Wittenberg", "Wittenberg"),
            ("Ostseebad Kühlungsborn", "Kühlungsborn"),
            ("Sylt / Westerland", "Westerland"),
            ("Fehmarn O.T.Burg", "Burg/Fehmarn"),
            ("Leuna /OT Günthersdorf", "Günthersdorf"),
            ("Selsingen (für Zeven)", "Zeven"),
            ("Kelkheim (für Kronberg)", "Kronberg"),
            ("Südlohn (Dülmen)", "Dülmen"),
            ("St. Ingbert", "Sankt Ingbert"),
            ("Zehlendorf", "Berlin-Zehlendorf"),
        ];
        for (a, b) in compatible_pairs {
            assert!(compatible(a, b), "{a} vs {b}");
            assert!(compatible(b, a), "{b} vs {a}");
        }
        let incompatible_pairs = [
            ("Ulm", "Neu-Ulm"),
            ("Homburg", "Bad Homburg"),
            ("Wusterhausen", "Königs Wusterhausen"),
            ("Selsingen (für Zeven)", "Bremervörde"),
            ("Heide/Holstein", "Neustadt (Holstein)"),
            ("Frankfurt am Main", "Main"),
            ("Sankt", "Sankt Ingbert"),
        ];
        for (a, b) in incompatible_pairs {
            assert!(!compatible(a, b), "{a} vs {b}");
            assert!(!compatible(b, a), "{b} vs {a}");
        }
        assert_eq!(city_parts_of("Fehmarn O.T.Burg"), [vec!["fehmarn"], vec!["burg"]]);
        assert_eq!(city_parts_of("Leuna /OT Günthersdorf"), [vec!["leuna"], vec!["guenthersdorf"]]);
        assert_eq!(city_parts_of("Selsingen (für Zeven)"), [vec!["selsingen"], vec!["zeven"]]);
        assert_eq!(city_parts_of("St. Ingbert"), [vec!["sankt", "ingbert"]]);
    }

    // Ported from CinemaMatchProfileTest.

    #[test]
    fn city_is_cut_at_the_separators_of_the_german_pack() {
        let cases = [
            ("MÜNSTER/WESTFALEN", vec!["muenster"]),
            ("FRANKFURT/ ODER", vec!["frankfurt"]),
            ("Frankfurt (Oder)", vec!["frankfurt"]),
            ("BIBERACH AN DER RISS", vec!["biberach"]),
            ("Frankfurt am Main", vec!["frankfurt"]),
            ("Neustadt a. d. Weinstraße", vec!["neustadt"]),
            ("Hamburg", vec!["hamburg"]),
            ("Rio de Janeiro - RJ", vec!["rio", "de", "janeiro", "rj"]),
        ];
        for (text, expected) in cases {
            assert_eq!(city(text), expected, "{text}");
        }
    }

    #[test]
    fn the_german_pack_keeps_the_calibrated_word_lists() {
        assert_eq!(
            GENERIC_NAME_WORDS,
            [
                "kino", "kinos", "kinocenter", "filmtheater", "theater", "lichtspiele", "filmpalast", "cinema",
                "der", "die", "das", "the", "und", "am", "im", "in", "mit", "gmbh", "co", "kg", "imax",
            ]
        );
        assert_eq!(WEAK_CITY_WORDS, ["bad", "sankt", "st", "neu"]);
        let words = named("Yelmo Cines Ideal").words;
        let distinct: Vec<&str> =
            words.iter().map(String::as_str).filter(|word| !is_generic(word)).collect();
        assert_eq!(distinct, ["yelmo", "cines", "ideal"]);
    }
}
