//! Turns a messy gym note into exercises. What it can't place stays a comment.
use crate::{Entry, Set};

const MOST_SETS: u32 = 30;

/// A number at the start of `s`, with `.` or `,` as the decimal mark, and what follows it.
fn number(s: &str) -> Option<(f64, &str)> {
    let digits = |t: &str| t.bytes().take_while(u8::is_ascii_digit).count();
    let whole = digits(s);
    if whole == 0 || whole > 4 {
        return None;
    }
    let mut end = whole;
    if let Some(rest) = s[whole..].strip_prefix(['.', ',']) {
        let part = digits(rest);
        // "80x7,90x3" never gets here with "7,90": reps are read as whole numbers.
        if (1..=2).contains(&part) {
            end += 1 + part;
        }
    }
    Some((s[..end].replace(',', ".").parse().ok()?, &s[end..]))
}

fn times(s: &str) -> Option<&str> {
    s.trim_start().strip_prefix(['x', 'X', '×', '*']).map(str::trim_start)
}

fn whole(s: &str) -> Option<(u32, &str)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 || n > 3 { None } else { Some((s[..n].parse().ok()?, &s[n..])) }
}

/// `80 x 7`, `80kg×7`, `80 x 7 x 3` (three sets) or `bw x 12` at the start of `s`.
fn set(s: &str) -> Option<(Set, u32, &str)> {
    let (kg, rest) = match s.get(..2) {
        Some(b) if b.eq_ignore_ascii_case("bw") => (0.0, &s[2..]),
        _ => number(s)?,
    };
    let rest = rest.trim_start();
    let rest = match rest.get(..2) {
        Some(k) if k.eq_ignore_ascii_case("kg") => &rest[2..],
        _ => rest,
    };
    let (reps, rest) = whole(times(rest)?)?;
    if reps == 0 {
        return None;
    }
    match times(rest).and_then(whole) {
        Some((n, after)) if (1..=MOST_SETS).contains(&n) => Some((Set { kg, reps }, n, after)),
        _ => Some((Set { kg, reps }, 1, rest)),
    }
}

/// All sets in a line, and the text before the first one.
fn sets(line: &str) -> (Vec<Set>, &str) {
    let (mut found, mut before, mut at, mut fresh) = (Vec::new(), line, 0, true);
    while at < line.len() {
        let s = &line[at..];
        if fresh && let Some((one, n, rest)) = set(s) {
            if found.is_empty() {
                before = &line[..at];
            }
            found.extend(std::iter::repeat_n(one, n as usize));
            at = line.len() - rest.len();
            continue;
        }
        let c = s.chars().next().unwrap();
        // Only at the start of a word, so the 5 in "22.5" or "a5" never begins a set.
        fresh = !c.is_alphanumeric() && c != '.';
        at += c.len_utf8();
    }
    (found, before)
}

fn low(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

/// `2 sets`, `2 each side`, `1 set maybe 2`, `2-3 sets` or a bare `3`: the count, the other number, and the words left over.
fn count(line: &str) -> Option<(u32, Option<u32>, String)> {
    let spaced = line.replace(['-', '–', '/'], " or ");
    let line = if line.chars().any(|c| c.is_ascii_digit()) { spaced.as_str() } else { line };
    let words: Vec<&str> = line.split_whitespace().collect();
    let num = |w: &str| low(w).parse::<u32>().ok().filter(|n| (1..=MOST_SETS).contains(n));
    let is = |i: usize, any: &[&str]| words.get(i).is_some_and(|w| any.contains(&low(w).as_str()));
    let unit = ["set", "sets", "each", "per"];
    let doubt = ["maybe", "or", "to", "perhaps"];
    let at = (0..words.len()).find(|&i| num(words[i]).is_some() && (words.len() == 1 || is(i + 1, &unit) || (is(i + 1, &doubt) && words.get(i + 2).is_some_and(|w| num(w).is_some()))))?;
    let n = num(words[at])?;
    let (mut other, mut left) = (None, words[..at].to_vec());
    let mut i = at + 1;
    while i < words.len() {
        if is(i, &doubt) && let Some(m) = words.get(i + 1).and_then(|w| num(w)) {
            other = Some(m);
            i += 2;
        } else {
            if !is(i, &["set", "sets"]) {
                left.push(words[i]);
            }
            i += 1;
        }
    }
    let (n, other) = match other {
        Some(m) if m < n => (m, Some(n)),
        Some(m) if m == n => (n, None),
        o => (n, o),
    };
    Some((n, other, name(&left.join(" "))))
}

/// "Sets of triceps pushdowns to failure" is "Triceps pushdowns".
fn name(s: &str) -> String {
    let mut words: Vec<&str> = s.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).collect();
    while words.first().is_some_and(|w| ["set", "sets", "of", "and", "then"].contains(&low(w).as_str())) {
        words.remove(0);
    }
    for tail in [&["to", "failure"][..], &["till", "failure"], &["each", "side"], &["per", "side"], &["each", "arm"], &["per", "arm"], &["each"], &["of"]] {
        if words.len() >= tail.len() && words[words.len() - tail.len()..].iter().map(|w| low(w)).eq(tail.iter().map(|t| t.to_string())) {
            words.truncate(words.len() - tail.len());
        }
    }
    let s = words.join(" ");
    let s = s.trim_matches(|c: char| !c.is_alphanumeric() && c != ')');
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn only_numbers(line: &str) -> bool {
    let (found, before) = sets(line);
    if found.is_empty() { count(line).is_some_and(|(.., rest)| rest.is_empty()) } else { count(before).map_or(name(before), |c| c.2).is_empty() }
}

pub fn read(text: &str) -> (Vec<Entry>, Vec<String>) {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let (mut entries, mut comments): (Vec<Entry>, Vec<String>) = Default::default();
    // True while the last exercise can still take the numbers of the next line.
    let mut open = false;
    for (i, line) in lines.iter().enumerate() {
        let (found, before) = sets(line);
        let lower = line.to_lowercase();
        if ["remember", "last time", "used to"].iter().any(|w| lower.contains(w)) {
            if let Some(e) = entries.last_mut() {
                e.remembered.extend(found);
            }
            comments.push(line.to_string());
        } else if !found.is_empty() {
            let (n, title) = count(before).map_or((1, name(before)), |(n, _, rest)| (n, rest));
            let found = found.iter().copied().cycle().take(found.len() * n as usize).take(MOST_SETS as usize);
            if !title.is_empty() {
                entries.push(Entry { name: title, sets: found.collect(), ..Default::default() });
            } else if open && let Some(e) = entries.last_mut() {
                e.sets.extend(found);
            } else {
                comments.push(line.to_string());
                continue;
            }
            open = true;
        } else if let Some((n, maybe, title)) = count(line) {
            if !title.is_empty() {
                entries.push(Entry { name: title, count: n, maybe, ..Default::default() });
                open = true;
            } else if open && let Some(e) = entries.last_mut().filter(|e| e.count == 0 && e.sets.is_empty()) {
                (e.count, e.maybe) = (n, maybe);
            } else {
                comments.push(line.to_string());
            }
        } else if lines.get(i + 1).is_some_and(|next| only_numbers(next)) && !name(line).is_empty() {
            entries.push(Entry { name: name(line), ..Default::default() });
            open = true;
        } else {
            comments.push(line.to_string());
            open = false;
        }
    }
    (entries, comments)
}

#[cfg(test)]
pub const TODAY: &str = include_str!("sample-note.txt");

#[cfg(test)]
mod tests {
    use super::*;

    fn s(kg: f64, reps: u32) -> Set {
        Set { kg, reps }
    }

    #[test]
    fn reads_the_sample_note() {
        let (e, c) = read(TODAY);
        let short: Vec<_> = e.iter().map(|e| (e.name.as_str(), e.sets.len(), e.count, e.maybe)).collect();
        assert_eq!(short, [
            ("Bench", 3, 0, None),
            ("Triceps pushdowns", 0, 3, None),
            ("Cable lateral raises", 0, 2, None),
            ("Cable front raises", 0, 1, None),
            ("Machine lateral raises", 0, 2, None),
            ("Dip machine", 0, 1, Some(2)),
            ("Pec fly", 0, 2, None),
            ("Abdominal crunch machine", 0, 2, None),
        ]);
        assert_eq!(e[0].sets, [s(60.0, 18), s(80.0, 7), s(90.0, 3)]);
        assert_eq!(e[0].remembered, [s(90.0, 7)]);
        assert_eq!(c, ["Performance very meh, I remember doing 90 x 7", "Weighed in at the gym scale", "Little walk"]);
    }

    #[test]
    fn other_ways_to_write_sets() {
        for (text, want) in [
            ("Curl\n22.5x10", vec![s(22.5, 10)]),
            ("Curl\n22,5 x 10", vec![s(22.5, 10)]),
            ("Curl\n80kg × 7", vec![s(80.0, 7)]),
            ("Curl\n80 KG*7", vec![s(80.0, 7)]),
            ("Curl 80x7, 90x3", vec![s(80.0, 7), s(90.0, 3)]),
            ("Curl: 80x7,90x3", vec![s(80.0, 7), s(90.0, 3)]),
            ("Curl\n3 sets of 80 x 7", vec![s(80.0, 7); 3]),
            ("Curl 3 sets of 80 x 7", vec![s(80.0, 7); 3]),
            ("Curl\n80 x 7 x 3", vec![s(80.0, 7); 3]),
            ("Curl\nbw x 12", vec![s(0.0, 12)]),
        ] {
            let (e, c) = read(text);
            assert_eq!((e.len(), c.len()), (1, 0), "{text}: {e:?} {c:?}");
            assert_eq!((e[0].name.as_str(), &e[0].sets), ("Curl", &want), "{text}");
        }
        for (text, count, maybe) in [("3 sets of curls", 3, None), ("Curls 3 sets", 3, None), ("Curls\n2-3 sets", 2, Some(3)), ("Curls\n3 or 2 sets", 2, Some(3))] {
            let (e, _) = read(text);
            assert_eq!((e.len(), e[0].name.as_str(), e[0].count, e[0].maybe), (1, "Curls", count, maybe), "{text}");
        }
    }

    #[test]
    fn odd_text_never_breaks_it_or_becomes_an_exercise() {
        for text in ["", "80 x 7", "3", "30 minutes cardio", "x x x", "99999999 x 9", "80 x 0", "é×7 ×", "Slept 7 hours, felt great"] {
            assert_eq!(read(text).0, [], "{text}");
        }
    }
}
