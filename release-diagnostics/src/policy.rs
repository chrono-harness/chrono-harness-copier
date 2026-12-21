//! Coordinates use CPython bytecode positions when its interpreter supplies them.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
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

pub fn presentation<T>(positions: bool, end: usize, columns: Option<T>)
    -> (show: Option<(usize, Option<T>)>)
    ensures show == if positions { Some((end, columns)) } else { None },
{
    if positions { Some((end, columns)) } else { None }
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

pub type LibraryFrame = (&'static str, &'static str, &'static str);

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
    ensures spawn == (class@ == "ValueError"@ && (site@ == "event.source_config"@
        || site@ == "event.receipt_config"@ || site@ == "event.workflow_config"@
        || site@ == "main.config"@)),
{
    class == "ValueError" && (site == "event.source_config" || site == "event.receipt_config"
        || site == "event.workflow_config" || site == "main.config")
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
