//! Coordinates use CPython bytecode positions when its interpreter supplies them.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::string::StringSliceAdditionalSpecFns;

verus! {
/// Match rsplit_once('.') even for empty components and non-ASCII names.
pub fn class_parts(class: &str) -> (parts: (&str, &str))
    ensures
        if exists|i: int| 0 <= i < class.len() && class.spec_bytes()[i] == b'.' {
            exists|i: int| 0 <= i < class.len() && class.spec_bytes()[i] == b'.'
                && parts.0.spec_bytes() == class.spec_bytes().take(i)
                && parts.1.spec_bytes() == class.spec_bytes().skip(i + 1)
                && (forall|j: int| i < j < class.len() ==> class.spec_bytes()[j] != b'.')
        } else {
            parts.0@ == "builtins"@ && parts.1@ == class@
        },
{
    let bytes = class.as_bytes();
    let mut end = bytes.len();
    while end > 0
        invariant
            bytes@ == class.spec_bytes(),
            end <= bytes.len(),
            forall|j: int| end <= j < bytes.len() ==> bytes[j] != b'.',
        decreases end,
    {
        end -= 1;
        if bytes[end] == b'.' {
            proof {
                use vstd::utf8::*;
                encode_utf8_valid_utf8(class@);
                is_char_boundary_iff_not_is_continuation_byte(class.spec_bytes(), end as int);
            }
            let (module, tail) = class.split_at(end);
            proof {
                use vstd::utf8::*;
                encode_utf8_valid_utf8(tail@);
                assert(tail.spec_bytes()[0] == b'.');
                assert(length_of_first_scalar(tail.spec_bytes()) == 1);
                reveal_with_fuel(is_char_boundary, 2);
                assert(is_char_boundary(tail.spec_bytes(), 1));
            }
            let (_, name) = tail.split_at(1);
            assert(name.spec_bytes() =~= class.spec_bytes().skip(end + 1));
            return (module, name);
        }
    }
    ("builtins", class)
}

/// Each successful lookup supplies the receiver of the next attribute.
/// A failed prefix ends either at import (length zero) or the first missing member.
#[verifier::prophetic]
pub open spec fn lookup_prefix<'a, T, E, F: Fn(T, &'a str) -> Result<T, E>>(
    module: Result<T, E>, path: Seq<&'a str>, get: F, n: int, value: Result<T, E>,
) -> bool
    decreases n,
{
    if n <= 0 { value == module }
    else {
        exists|parent: T| #[trigger] get.ensures((parent, path[n - 1]), value)
            && lookup_prefix(module, path, get, n - 1, Ok(parent))
    }
}

pub fn attributes<'a, T, E, F: Fn(T, &'a str) -> Result<T, E>>(
    module: Result<T, E>, path: &[&'a str], get: F,
) -> (out: Result<T, E>)
    requires forall|t: T, i: int| 0 <= i < path.len()
        && #[trigger] lookup_prefix(module, path@, get, i, Ok(t)) ==> get.requires((t, path[i])),
    ensures
        out.is_ok() ==> lookup_prefix(module, path@, get, path.len() as int, out),
        out.is_err() ==> exists|i: int| 0 <= i <= path.len()
            && #[trigger] lookup_prefix(module, path@, get, i, out),
{
    let mut value = module;
    let mut i = 0usize;
    while i < path.len()
        invariant
            i <= path.len(),
            lookup_prefix(module, path@, get, i as int, value),
            forall|t: T, j: int| 0 <= j < path.len()
                && #[trigger] lookup_prefix(module, path@, get, j, Ok(t)) ==> get.requires((t, path[j])),
        decreases path.len() - i,
    {
        let parent = match value { Ok(object) => object, Err(_) => return value };
        value = get(parent, path[i]);
        i += 1;
        assert(get.ensures((parent, path@[i - 1]), value));
        assert(lookup_prefix(module, path@, get, i as int, value));
    }
    value
}

pub fn first_source<F: Fn(usize) -> bool>(count: usize, matches_line: F)
    -> (offset: Option<usize>)
    requires forall|k: usize| k < count ==> matches_line.requires((k,)),
    ensures match offset {
        Some(i) => i < count && matches_line.ensures((i,), true)
            && forall|j: usize| j < i ==> matches_line.ensures((j,), false),
        None => forall|j: usize| j < count ==> matches_line.ensures((j,), false),
    },
{
    let mut i = 0usize;
    while i < count
        invariant
            i <= count,
            forall|k: usize| k < count ==> matches_line.requires((k,)),
            forall|j: usize| j < i ==> matches_line.ensures((j,), false),
        decreases count - i,
    {
        if matches_line(i) { return Some(i); }
        i += 1;
    }
    None
}

pub fn install_sources<E, P, U>(publish: bool, plan: P, publisher: U) -> (out: Result<(), E>)
    where P: FnOnce() -> Result<(), E>, U: FnOnce() -> Result<(), E>,
    requires plan.requires(()), publish ==> publisher.requires(()),
    ensures exists|first: Result<(), E>| #[trigger] plan.ensures((), first)
        && if first.is_ok() && publish { publisher.ensures((), out) } else { out == first },
{
    let first = plan();
    assert(plan.ensures((), first));
    if first.is_ok() && publish { publisher() } else { first }
}

pub fn source_line(first: usize, offset: Option<usize>) -> (line: Option<usize>)
    ensures match offset {
        Some(i) if first + i <= usize::MAX => line matches Some(n) && n == first + i,
        _ => line.is_none(),
    },
{
    match offset {
        Some(i) if i <= usize::MAX - first => Some(first + i),
        _ => None,
    }
}

pub fn at_source_line(expected: usize, reported: Option<usize>) -> (selected: bool)
    ensures selected == (reported == Some(expected)),
{
    reported == Some(expected)
}

pub fn frame_range(
    line: usize, end: Option<usize>, left: Option<usize>, right: Option<usize>,
) -> (range: (usize, Option<(usize, usize)>))
    ensures
        range.0 == match end { Some(n) => n, None => line },
        range.1 == match (left, right) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => None,
        },
{
    let last = match end { Some(n) => n, None => line };
    let columns = match (left, right) {
        (Some(a), Some(b)) => Some((a, b)),
        _ => None,
    };
    (last, columns)
}

pub fn has_receipt(bytes: u64) -> (show: bool)
    ensures show == (bytes > 0),
{
    bytes != 0
}

pub fn trace_sites<'a>(
    recorded: &'a [String], caught: Option<&[&'a str]>, spawn_failed: bool,
) -> (sites: Vec<&'a str>)
    ensures match caught {
        Some(frames) => sites@ == frames@,
        None => {
            &&& sites.len() == recorded.len() + if spawn_failed { 2int } else { 0int }
            &&& forall|i: int| 0 <= i < recorded.len() ==> sites[i]@ == recorded[i]@
            &&& spawn_failed ==> sites[recorded.len() as int]@ == "config.api"@
            &&& spawn_failed ==> sites[recorded.len() + 1]@ == "api.check_output"@
        },
    },
{
    let mut sites: Vec<&str> = Vec::new();
    if let Some(frames) = caught {
        let mut j = 0usize;
        while j < frames.len()
            invariant j <= frames.len(), sites@ == frames@.take(j as int),
            decreases frames.len() - j,
        {
            sites.push(frames[j]);
            assert(sites@ =~= frames@.take(j + 1));
            j += 1;
        }
        return sites;
    }
    let mut i = 0usize;
    while i < recorded.len()
        invariant
            i <= recorded.len(),
            sites.len() == i,
            forall|k: int| 0 <= k < i ==> sites[k]@ == recorded[k]@,
        decreases recorded.len() - i,
    {
        sites.push(recorded[i].as_str());
        i += 1;
    }
    if spawn_failed {
        sites.push("config.api");
        sites.push("api.check_output");
    }
    sites
}

pub fn supported_script(script: &str) -> (accepted: bool)
    ensures accepted == (script@ == "plan"@ || script@ == "publish"@),
{
    script == "plan" || script == "publish"
}

pub fn host_span(script: &str, start: usize, end: usize, lines: usize) -> (accepted: bool)
    ensures accepted == ((script@ == "plan"@ || script@ == "publish"@)
        && 0 < start <= end <= lines),
{
    supported_script(script) && valid_span(start, end, lines)
}

pub type HostSite = (String, String, usize, usize, usize, usize);

/// A site can refer only to its own script's retained rows. Keep both column
/// offsets intact, including a smaller final offset on a multiline expression.
pub fn host_frame<'a, F>(
    site: Option<&'a HostSite>, rows: F,
) -> (frame: Option<(&'a str, &'a str, usize, usize, usize, usize)>)
    where F: FnOnce(&'a String) -> Option<usize>,
    requires site matches Some(s) ==> rows.requires((&s.0,)),
    ensures match site {
        None => frame.is_none(),
        Some(s) => exists|count: Option<usize>| #[trigger] rows.ensures((&s.0,), count)
            && match count {
                Some(n) if (s.0@ == "plan"@ || s.0@ == "publish"@) && 0 < s.2 <= s.3 <= n =>
                    frame matches Some(f) && f.0@ == s.0@ && f.1@ == s.1@
                        && (f.2, f.3, f.4, f.5) == (s.2, s.3, s.4, s.5),
                _ => frame.is_none(),
            },
    },
{
    let s = site?;
    let count = rows(&s.0);
    assert(rows.ensures((&s.0,), count));
    if !host_span(s.0.as_str(), s.2, s.3, count?) { return None; }
    Some((s.0.as_str(), s.1.as_str(), s.2, s.3, s.4, s.5))
}

/// Decode the receipt before touching optional sources. A failed open cannot
/// supply a reader, and a failed decode must never select the built-in sources.
pub fn prepare_diagnostic<D, P, B, H, E, F, G>(
    receipt: Result<D, E>, source: Option<P>, open: F, decode: G,
) -> (out: Result<(D, Option<H>), E>)
    where F: FnOnce(P) -> Result<B, E>, G: FnOnce(B) -> Result<H, E>,
    requires
        receipt.is_ok() ==> (source matches Some(p) ==> open.requires((p,))),
        forall|p: P, b: B| receipt.is_ok() && source == Some(p)
            && #[trigger] open.ensures((p,), Ok(b)) ==> decode.requires((b,)),
    ensures match receipt {
        Err(e) => out == Err(e),
        Ok(d) => match source {
            None => out == Ok((d, None)),
            Some(p) => exists|file: Result<B, E>| #[trigger] open.ensures((p,), file)
                && match file {
                    Err(e) => out == Err(e),
                    Ok(b) => exists|data: Result<H, E>| #[trigger] decode.ensures((b,), data)
                        && out == match data { Err(e) => Err(e), Ok(h) => Ok((d, Some(h))) },
                },
        },
    },
{
    let diagnostic = receipt?;
    let Some(path) = source else { return Ok((diagnostic, None)); };
    let file = open(path);
    assert(open.ensures((path,), file));
    let reader = file?;
    let data = decode(reader);
    assert(decode.ensures((reader,), data));
    Ok((diagnostic, Some(data?)))
}

pub fn frame_source<H, T, F, G>(host: Option<H>, custom: F, original: G) -> (frame: Option<T>)
    where F: FnOnce(H) -> Option<T>, G: FnOnce() -> Option<T>,
    requires match host {
        Some(h) => custom.requires((h,)), None => original.requires(()),
    },
    ensures match host {
        Some(h) => custom.ensures((h,), frame), None => original.ensures((), frame),
    },
{
    match host { Some(h) => custom(h), None => original() }
}

pub fn frame_path<'a>(script: &str, plan: &'a str, publish: &'a str) -> (path: &'a str)
    ensures path == if script@ == "publish"@ { publish } else { plan },
{
    if script == "publish" { publish } else { plan }
}

pub enum Origin<T> { Caught(T), Spawn(i32), Recorded }

pub fn origin<T>(caught: Option<T>, errno: Option<i32>) -> (choice: Origin<T>)
    ensures match caught {
        Some(value) => choice == Origin::Caught(value),
        None => match errno {
            Some(number) => choice == Origin::<T>::Spawn(number),
            None => choice == Origin::<T>::Recorded,
        },
    },
{
    if let Some(value) = caught { Origin::Caught(value) }
    else if let Some(number) = errno { Origin::Spawn(number) }
    else { Origin::Recorded }
}

/// Forward only available positions and keep the first failed keyword.
pub fn presentation<E, P>(positions: bool, end: usize, columns: Option<(usize, usize)>, put: P)
    -> (out: Result<(), E>)
    where P: Fn(&'static str, usize) -> Result<(), E>,
    requires
        positions ==> put.requires(("end_lineno", end)),
        match columns {
            Some((a,b)) if positions =>
                forall|line: Result<(), E>| #[trigger] put.ensures(("end_lineno",end),line)
                    && line is Ok ==> put.requires(("colno",a))
                    && (forall|left: Result<(), E>| #[trigger] put.ensures(("colno",a),left)
                        && left is Ok ==> put.requires(("end_colno",b))),
            _ => true,
        },
    ensures
        if !positions { out == Ok(()) }
        else {
            exists|line: Result<(), E>| #[trigger] put.ensures(("end_lineno", end), line)
                && match columns {
                    Some((a,b)) if line is Ok =>
                        exists|left: Result<(), E>| #[trigger] put.ensures(("colno",a),left)
                            && if left is Ok { put.ensures(("end_colno",b),out) } else { out == left },
                    _ => out == line,
                }
        },
{
    if !positions { return Ok(()); }
    let line = put("end_lineno", end);
    assert(put.ensures(("end_lineno",end),line));
    if line.is_err() { return line; }
    if let Some((a,b)) = columns {
        let left = put("colno", a);
        assert(put.ensures(("colno",a),left));
        if left.is_err() { return left; }
        put("end_colno", b)
    } else {
        line
    }
}

pub type FrameRange = (usize, Option<(usize, usize)>);

/// A nonmatching instruction is the only reason to keep scanning. The first
/// error or match ends the search, even if that match has no column data.
pub fn instruction_range<T, P, E, L, R>(
    line: usize, raise: bool, instruction: Result<(T, bool, bool), E>, locate: L, read: R,
) -> (out: Option<Result<FrameRange, E>>)
    where L: FnOnce(T) -> Result<(P, Option<usize>), E>,
          R: FnOnce(P) -> Result<FrameRange, E>,
    requires
        match instruction {
            Ok(i) if (if raise { i.1 } else { i.2 }) =>
                locate.requires((i.0,)) && (forall|p: P|
                    #[trigger] locate.ensures((i.0,), Ok((p, Some(line))))
                    ==> read.requires((p,))),
            _ => true,
        },
    ensures match instruction {
        Err(e) => out == Some(Err(e)),
        Ok(i) => if (if raise { i.1 } else { i.2 }) {
            exists|pos: Result<(P, Option<usize>), E>| #[trigger] locate.ensures((i.0,), pos)
                && match pos {
                    Err(e) => out == Some(Err(e)),
                    Ok((p, at)) => if at == Some(line) {
                        out matches Some(result) && read.ensures((p,), result)
                    } else { out.is_none() },
                }
        } else { out.is_none() },
    },
{
    let (item, raises, calls) = match instruction {
        Err(e) => return Some(Err(e)),
        Ok(i) => i,
    };
    if !opcode(raise, raises, calls) { return None; }
    let position = locate(item);
    assert(locate.ensures((item,), position));
    match position {
        Err(e) => Some(Err(e)),
        Ok((pos, at)) => {
            if !at_source_line(line, at) { return None; }
            Some(read(pos))
        },
    }
}

pub fn opcode(raise: bool, raises: bool, calls: bool) -> (selected: bool)
    ensures selected == if raise { raises } else { calls },
{
    if raise { raises } else { calls }
}

pub fn read_positions(minor: usize) -> (read: bool)
    ensures read == (minor >= 11),
{
    minor >= 11
}

pub fn modern_traceback(minor: usize) -> (modern: bool)
    ensures modern == (minor >= 13),
{
    minor >= 13
}

/// Only the modern formatter accepts colorize. A failed lookup precedes writing.
pub fn write_traceback<E, C, W>(minor: usize, colorize: C, write: W) -> (out: Result<(), E>)
    where C: FnOnce() -> Result<(), E>, W: FnOnce() -> Result<(), E>,
    requires
        minor >= 13 ==> colorize.requires(()),
        minor < 13 ==> write.requires(()),
        forall|first: Result<(), E>| minor >= 13 && #[trigger] colorize.ensures((), first)
            && first is Ok ==> write.requires(()),
    ensures
        if minor < 13 { write.ensures((), out) }
        else {
            exists|first: Result<(), E>| #[trigger] colorize.ensures((), first)
                && if first is Ok { write.ensures((),out) } else { out == first }
        },
{
    if modern_traceback(minor) {
        let first = colorize();
        assert(colorize.ensures((),first));
        if first.is_err() { return first; }
    }
    write()
}

pub type LibraryFrame = (&'static str, &'static str, &'static str);

/// Only a reproduced exception can supply a new message and traceback.
pub fn replay_decode<V, D, M, E, F, G>(
    json: bool, decoded: Result<V, D>, render: F, disagree: G,
) -> (out: Result<M, E>)
    where F: FnOnce(D) -> Result<M, E>, G: FnOnce(&'static str) -> E,
    requires
        decoded matches Err(e) ==> render.requires((e,)),
        decoded.is_ok() ==> disagree.requires((if json {
            "the original and current JSON decoders disagree"
        } else { "the original and current UTF-8 decoders disagree" },)),
    ensures match decoded {
        Err(e) => render.ensures((e,), out),
        Ok(_) => out matches Err(e) && disagree.ensures((if json {
            "the original and current JSON decoders disagree"
        } else { "the original and current UTF-8 decoders disagree" },), e),
    },
{
    match decoded {
        Err(error) => render(error),
        Ok(_) => Err(disagree(if json { "the original and current JSON decoders disagree" }
            else { "the original and current UTF-8 decoders disagree" })),
    }
}

pub fn child_message<'a, M, A, E, F>(recorded: M, child: Option<&'a (i32, A)>, render: F)
    -> (out: Result<M, E>)
    where F: FnOnce(i32, &'a A) -> Result<M, E>,
    requires child matches Some(c) ==> render.requires((c.0, &c.1)),
    ensures match child {
        Some(c) => render.ensures((c.0, &c.1), out),
        None => out == Ok(recorded),
    },
{
    match child { Some(c) => render(c.0, &c.1), None => Ok(recorded) }
}

/// Look up frames in call order, stopping on the first interpreter error.
pub fn library_trace<E, F: Fn(LibraryFrame) -> Option<E>>(frames: &[LibraryFrame], show: F)
    -> (out: Result<(), E>)
    requires forall|i: int| 0 <= i < frames.len() ==> show.requires((frames[i],)),
    ensures match out {
        Ok(()) => forall|i: int| 0 <= i < frames.len() ==> show.ensures((frames[i],), None),
        Err(e) => exists|i: int| 0 <= i < frames.len() && show.ensures((frames[i],), Some(e))
            && forall|j: int| 0 <= j < i ==> show.ensures((frames[j],), None),
    },
{
    let mut i = 0usize;
    while i < frames.len()
        invariant
            i <= frames.len(),
            forall|k: int| 0 <= k < frames.len() ==> show.requires((frames[k],)),
            forall|j: int| 0 <= j < i ==> show.ensures((frames[j],), None),
        decreases frames.len() - i,
    {
        let result = show(frames[i]);
        assert(show.ensures((frames[i as int],), result));
        match result {
            Some(e) => return Err(e),
            None => i += 1,
        }
    }
    Ok(())
}

// An open failure descends into Path.open. A decoding failure stops at f.read.
pub fn path_frames(minor: usize, decoding: bool) -> (frames: [Option<LibraryFrame>; 4])
    ensures
        frames[0] == if minor == 13 {
            Some(("pathlib", "Path.read_text", "return PathBase.read_text("))
        } else { None },
        frames[1] == Some((
            if minor == 13 { "pathlib._abc" } else { "pathlib" },
            if minor == 13 { "PathBase.read_text" } else { "Path.read_text" },
            if decoding { "return f.read(" } else { "with self.open(" },
        )),
        frames[2] == if decoding { None } else { Some(("pathlib", "Path.open", "return io.open(")) },
        frames[3] == if !decoding && minor <= 9 {
            Some(("pathlib", "Path._opener", "return self._accessor.open("))
        } else { None },
{
    let source = if decoding { "return f.read(" } else { "with self.open(" };
    let (wrapper, read) = if minor == 13 {
        (Some(("pathlib", "Path.read_text", "return PathBase.read_text(")),
            ("pathlib._abc", "PathBase.read_text", source))
    } else {
        (None, ("pathlib", "Path.read_text", source))
    };
    let open = if decoding { None } else { Some(("pathlib", "Path.open", "return io.open(")) };
    let opener = if !decoding && minor <= 9 {
        Some(("pathlib", "Path._opener", "return self._accessor.open("))
    } else { None };
    [wrapper, Some(read), open, opener]
}

pub fn config_failure(site: &str, class: &str) -> (spawn: bool)
    ensures spawn == spawn_site(site@, class@),
{
    class == "ValueError" && (site == "event.source_config" || site == "event.receipt_config"
        || site == "event.workflow_config" || site == "main.config")
}

// Spell out the bytes of "E_RELEASE_PUBLICATION: " and " (os error " so
// the proof can compare their contents with independent receipt examples.
pub const PREFIX: [u8; 23] = [
    b'E', b'_', b'R', b'E', b'L', b'E', b'A', b'S', b'E', b'_', b'P', b'U',
    b'B', b'L', b'I', b'C', b'A', b'T', b'I', b'O', b'N', b':', b' ',
];
pub const MARKER: [u8; 11] = [
    b' ', b'(', b'o', b's', b' ', b'e', b'r', b'r', b'o', b'r', b' ',
];

pub open spec fn token_at(s: Seq<u8>, i: int, token: Seq<u8>) -> bool {
    0 <= i && i + token.len() <= s.len() && s.subrange(i, i + token.len()) == token
}

fn token_at_offset(s: &[u8], i: usize, token: &[u8]) -> (found: bool)
    ensures found == token_at(s@, i as int, token@),
{
    if i > s.len() || token.len() > s.len() - i { return false; }
    let mut j = 0usize;
    while j < token.len()
        invariant
            i + token.len() <= s.len(),
            j <= token.len(),
            forall|k: int| 0 <= k < j ==> s@[i + k] == token@[k],
        decreases token.len() - j,
    {
        if s[i + j] != token[j] {
            assert(s@.subrange(i as int, i + token.len())[j as int] != token@[j as int]);
            return false;
        }
        j += 1;
    }
    assert(s@.subrange(i as int, i + token.len()) =~= token@);
    true
}

// Search from the end. A malformed final marker never falls back to an earlier one.
pub open spec fn marker_end(s: Seq<u8>, limit: int) -> Option<int>
    decreases limit,
{
    if limit < PREFIX@.len() + MARKER@.len() { None }
    else if token_at(s, limit - MARKER@.len(), MARKER@) { Some(limit) }
    else { marker_end(s, limit - 1) }
}

// Accumulate with the final sign, so -2147483648 remains representable.
pub open spec fn decimal(s: Seq<u8>, i: int, negative: bool, value: int) -> Option<i32>
    decreases s.len() - i,
{
    if i < 0 || value < i32::MIN || value > i32::MAX { None }
    else if i >= s.len() - 1 { Some(value as i32) }
    else if !(48 <= s[i] <= 57) { None }
    else {
        let digit = s[i] - 48;
        let next = value * 10 + if negative { -digit } else { digit };
        if i32::MIN <= next <= i32::MAX { decimal(s, i + 1, negative, next) }
        else { None }
    }
}

pub open spec fn signed_suffix(s: Seq<u8>, start: int) -> Option<i32> {
    if start < 0 || start >= s.len() - 1 { None }
    else {
        let negative = s[start] == b'-';
        let first = if negative || s[start] == b'+' { start + 1 } else { start };
        if first >= s.len() - 1 { None } else { decimal(s, first, negative, 0) }
    }
}

fn read_suffix(s: &[u8], start: usize) -> (number: Option<i32>)
    ensures number == signed_suffix(s@, start as int),
{
    if s.len() == 0 || start >= s.len() - 1 { return None; }
    let negative = s[start] == b'-';
    let mut i = if negative || s[start] == b'+' { start + 1 } else { start };
    if i >= s.len() - 1 { return None; }
    let mut value = 0i32;
    while i < s.len() - 1
        invariant
            0 < s.len(), i < s.len(),
            signed_suffix(s@, start as int) == decimal(s@, i as int, negative, value as int),
        decreases s.len() - i,
    {
        let b = s[i];
        if b < b'0' || b > b'9' { return None; }
        let digit = (b - b'0') as i64;
        let next = value as i64 * 10 + if negative { -digit } else { digit };
        if next < i32::MIN as i64 || next > i32::MAX as i64 { return None; }
        value = next as i32;
        i += 1;
    }
    Some(value)
}

pub open spec fn publication_errno(s: Seq<u8>) -> Option<i32> {
    if token_at(s, 0, PREFIX@) && s.last() == b')' {
        match marker_end(s, s.len() as int) {
            Some(start) => signed_suffix(s, start),
            None => None,
        }
    } else { None }
}

fn read_errno(s: &[u8]) -> (number: Option<i32>)
    ensures number == publication_errno(s@),
{
    if !token_at_offset(s, 0, &PREFIX) || s[s.len() - 1] != b')' {
        return None;
    }
    let mut i = s.len();
    while i >= PREFIX.len() + MARKER.len()
        invariant
            PREFIX@.len() <= i <= s.len(),
            token_at(s@, 0, PREFIX@), s@.last() == b')',
            marker_end(s@, s.len() as int) == marker_end(s@, i as int),
        decreases i,
    {
        if token_at_offset(s, i - MARKER.len(), &MARKER) {
            return read_suffix(s, i);
        }
        i -= 1;
    }
    None
}

pub open spec fn spawn_site(site: Seq<char>, class: Seq<char>) -> bool {
    class == "ValueError"@ && (site == "event.source_config"@ || site == "event.receipt_config"@
        || site == "event.workflow_config"@ || site == "main.config"@)
}

/// Decide once so the exception and its displayed frames have the same source.
pub fn diagnostic_route<'a, T>(
    recorded: &'a [String], class: &str, message: &[u8], caught: Option<(T, &[&'a str])>,
) -> (out: (&'a str, Vec<&'a str>, Origin<T>))
    ensures
        out.0@ == if recorded.len() == 0 { ""@ } else { recorded@[recorded.len() - 1]@ },
        match caught {
            Some((error, frames)) => out.2 == Origin::Caught(error) && out.1@ == frames@,
            None => {
                let number = if spawn_site(out.0@, class@) {
                    publication_errno(message@)
                } else { None };
                &&& out.2 == match number {
                    Some(n) => Origin::<T>::Spawn(n),
                    None => Origin::<T>::Recorded,
                }
                &&& out.1.len() == recorded.len() + if number.is_some() { 2int } else { 0int }
                &&& forall|i: int| 0 <= i < recorded.len() ==> out.1[i]@ == recorded[i]@
                &&& number.is_some() ==> out.1[recorded.len() as int]@ == "config.api"@
                &&& number.is_some() ==> out.1[recorded.len() + 1]@ == "api.check_output"@
            },
        },
{
    let site = if recorded.len() == 0 { "" } else { recorded[recorded.len() - 1].as_str() };
    let number = if config_failure(site, class) { read_errno(message) } else { None };
    let (exception, frames) = match caught {
        Some((error, sites)) => (Some(error), Some(sites)),
        None => (None, None),
    };
    let sites = trace_sites(recorded, frames, number.is_some());
    (site, sites, origin(exception, number))
}

pub open spec fn needs_environment(site: Seq<char>) -> bool {
    site == "plan.repository"@ || site == "plan.event_path"@
        || site == "plan.event_name"@ || site == "plan.workflow_sha"@
        || site == "plan.output_variable"@ || site == "publish.repository"@
        || site == "request.token"@ || site == "main.input_generator"@
        || site == "main.dist"@ || site == "main.preview"@
}

fn environment_site(site: &str) -> (env: bool)
    ensures env == needs_environment(site@),
{
    site == "plan.repository" || site == "plan.event_path" || site == "plan.event_name"
        || site == "plan.workflow_sha" || site == "plan.output_variable"
        || site == "publish.repository" || site == "request.token"
        || site == "main.input_generator" || site == "main.dist" || site == "main.preview"
}

pub enum Trace<'a> { Environment, Json(&'a str), Unicode(&'a [u8]), ReadEvent, Child, Http, Plain }

pub fn trace<'a>(class: &str, site: &str, json: Option<&'a str>, bytes: Option<&'a [u8]>)
    -> (kind: Trace<'a>)
    ensures
        (kind is Environment) == (needs_environment(site@) && class@ == "KeyError"@),
        (kind is Json) == (json.is_some() && class@ == "json.decoder.JSONDecodeError"@),
        kind matches Trace::Json(text) ==> json == Some(text),
        (kind is Unicode) == (bytes.is_some() && class@ == "UnicodeDecodeError"@),
        kind matches Trace::Unicode(data) ==> bytes == Some(data),
        (kind is ReadEvent) == (site@ == "plan.read_event"@ && (class@ == "FileNotFoundError"@ || class@ == "IsADirectoryError"@
            || class@ == "PermissionError"@ || class@ == "NotADirectoryError"@)),
        (kind is Child) == (class@ == "subprocess.CalledProcessError"@),
        (kind is Http) == (class@ == "urllib.error.HTTPError"@),
{
    if environment_site(site) && class == "KeyError" { return Trace::Environment; }
    if let Some(text) = json {
        if class == "json.decoder.JSONDecodeError" { return Trace::Json(text); }
    }
    if let Some(data) = bytes {
        if class == "UnicodeDecodeError" { return Trace::Unicode(data); }
    }
    if site == "plan.read_event" && (class == "FileNotFoundError" || class == "IsADirectoryError"
        || class == "PermissionError" || class == "NotADirectoryError") { Trace::ReadEvent }
    else if class == "subprocess.CalledProcessError" { Trace::Child }
    else if class == "urllib.error.HTTPError" { Trace::Http }
    else { Trace::Plain }
}

pub fn valid_span(start: usize, end: usize, lines: usize) -> (valid: bool)
    ensures valid == (0 < start && start <= end && end <= lines),
{
    0 < start && start <= end && end <= lines
}

pub fn put_excerpt<T>(text: &mut Vec<T>, line: usize, source: T) -> (written: bool)
    ensures
        written == (0 < line <= old(text).len()),
        final(text)@ == if written {
            old(text)@.update(line - 1, source)
        } else {
            old(text)@
        },
{
    if !valid_span(line, line, text.len()) {
        return false;
    }
    text[line - 1] = source;
    true
}

/// The source cache is one-based. Repeated coordinates keep the last excerpt.
pub open spec fn excerpt_at(rows: Seq<(usize,&str)>, end: int, line: int) -> Seq<char>
    recommends 0 <= end <= rows.len(),
    decreases end,
{
    if end <= 0 { "\n"@ }
    else if rows[end - 1].0 == line { rows[end - 1].1@ + "\n"@ }
    else { excerpt_at(rows,end - 1,line) }
}

pub open spec fn extent(rows: Seq<(usize,&str)>) -> int {
    if rows.len() == 0 { 0 } else { rows.last().0 as int }
}

pub fn excerpt_lines(rows: &[(usize,&str)]) -> (out: Option<Vec<String>>)
    ensures ({
        let count = extent(rows@);
        let valid = forall|i:int| 0 <= i < rows.len() ==> 0 < #[trigger] rows@[i].0 <= count;
        match out {
            None => !valid,
            Some(text) => valid && text.len() == count
                && forall|k:int| 0 <= k < count ==> #[trigger] text@[k]@ == excerpt_at(rows@,rows.len() as int,k+1),
        }
    }),
{
    let count = if rows.is_empty() { 0 } else { rows[rows.len()-1].0 };
    let mut text = Vec::with_capacity(count);
    while text.len() < count
        invariant text.len() <= count,
            forall|k:int| 0 <= k < text.len() ==> #[trigger] text@[k]@ == "\n"@,
        decreases count - text.len(),
    {
        text.push("\n".to_string());
    }
    let mut i = 0;
    while i < rows.len()
        invariant
            i <= rows.len(), count == extent(rows@), text.len() == count,
            forall|j:int| 0 <= j < i ==> 0 < #[trigger] rows@[j].0 <= count,
            forall|k:int| 0 <= k < count ==> #[trigger] text@[k]@ == excerpt_at(rows@,i as int,k+1),
        decreases rows.len() - i,
    {
        let (line, source) = rows[i];
        let mut shown = source.to_string();
        shown.push_str("\n");
        if !put_excerpt(&mut text,line,shown) {
            assert(!(0 < rows@[i as int].0 <= count));
            return None;
        }
        assert forall|k:int| 0 <= k < count implies
            #[trigger] text@[k]@ == excerpt_at(rows@,i+1,k+1) by {
            reveal(excerpt_at);
        }
        i += 1;
    }
    Some(text)
}

pub fn source_columns(supported: bool, multiline: bool, left: usize, right: usize) -> (columns: Option<(usize, usize)>)
    ensures
        columns == if supported && (multiline || left <= right) { Some((left, right)) } else { None },
{
    if supported && (multiline || left <= right) { Some((left, right)) } else { None }
}

/// Return the child status only once any diagnostic has been displayed.
pub fn complete_child<E, F: FnOnce() -> Result<(), E>>(
    exit: Option<i32>, signal: Option<i32>, bytes: u64, display: F,
) -> (out: Result<i32, E>)
    requires match signal { Some(value) => 0 <= value < 128, None => true },
        bytes > 0 ==> display.requires(()),
    ensures match out {
        Ok(code) => (bytes == 0 || display.ensures((), Ok(())))
            && code as int == match exit {
                Some(value) => value as int,
                None => match signal { Some(value) => 128 + value, None => 1 },
            },
        Err(error) => bytes > 0 && display.ensures((), Err(error)),
    },
{
    let code = child_exit(exit, signal);
    if has_receipt(bytes) { display()?; }
    Ok(code)
}

pub fn child_exit(exit: Option<i32>, signal: Option<i32>) -> (code: i32)
    requires match signal { Some(value) => 0 <= value < 128, None => true },
    ensures code as int == match exit { Some(value) => value as int, None => match signal {
        Some(value) => 128 + value, None => 1
    } },
{
    match exit { Some(value) => value, None => match signal {
        Some(value) => 128 + value, None => 1
    } }
}
}
