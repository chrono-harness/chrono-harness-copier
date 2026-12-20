//! Coordinates use CPython bytecode positions when its interpreter supplies them.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
pub fn supported_script(script: &str) -> (accepted: bool)
    ensures accepted == (script@ == "plan"@ || script@ == "publish"@),
{
    script == "plan" || script == "publish"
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

pub fn split_pathlib(minor: usize) -> (split: bool)
    ensures split == (minor == 13),
{
    minor == 13
}

pub fn legacy_opener(minor: usize) -> (legacy: bool)
    ensures legacy == (minor <= 9),
{
    minor <= 9
}

pub fn config_failure(site: &str, class: &str) -> (spawn: bool)
    ensures spawn == (class@ == "ValueError"@ && (site@ == "event.source_config"@
        || site@ == "event.receipt_config"@ || site@ == "event.workflow_config"@
        || site@ == "main.config"@)),
{
    class == "ValueError" && (site == "event.source_config" || site == "event.receipt_config"
        || site == "event.workflow_config" || site == "main.config")
}

pub fn environment_site(site: &str) -> (env: bool)
    ensures env == (site@ == "plan.repository"@ || site@ == "plan.event_path"@
        || site@ == "plan.event_name"@ || site@ == "plan.workflow_sha"@
        || site@ == "plan.output_variable"@ || site@ == "publish.repository"@
        || site@ == "request.token"@ || site@ == "main.input_generator"@
        || site@ == "main.dist"@ || site@ == "main.preview"@),
{
    site == "plan.repository" || site == "plan.event_path" || site == "plan.event_name"
        || site == "plan.workflow_sha" || site == "plan.output_variable"
        || site == "publish.repository" || site == "request.token"
        || site == "main.input_generator" || site == "main.dist" || site == "main.preview"
}

pub enum Trace { Environment, Json, Unicode, ReadEvent, Child, Http, Plain }

pub fn trace(class: &str, env: bool, json: bool, bytes: bool, event: bool) -> (kind: Trace)
    ensures
        (kind is Environment) == (env && class@ == "KeyError"@),
        (kind is Json) == (json && class@ == "json.decoder.JSONDecodeError"@),
        (kind is Unicode) == (bytes && class@ == "UnicodeDecodeError"@),
        (kind is ReadEvent) == (event && (class@ == "FileNotFoundError"@ || class@ == "IsADirectoryError"@
            || class@ == "PermissionError"@ || class@ == "NotADirectoryError"@)),
        (kind is Child) == (class@ == "subprocess.CalledProcessError"@),
        (kind is Http) == (class@ == "urllib.error.HTTPError"@),
{
    if env && class == "KeyError" { Trace::Environment }
    else if json && class == "json.decoder.JSONDecodeError" { Trace::Json }
    else if bytes && class == "UnicodeDecodeError" { Trace::Unicode }
    else if event && (class == "FileNotFoundError" || class == "IsADirectoryError"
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

pub fn source_columns(supported: bool, multiline: bool, left: usize, right: usize) -> (columns: Option<(usize, usize)>)
    ensures
        columns == if supported && (multiline || left <= right) { Some((left, right)) } else { None },
{
    if supported && (multiline || left <= right) { Some((left, right)) } else { None }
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
