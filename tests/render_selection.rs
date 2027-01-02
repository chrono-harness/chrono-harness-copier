use super::*;

verus! {
pub(super) fn number_expectations() {
    use crate::release_diagnostic_policy::signed_suffix;
    // The caller already checked the closing parenthesis. A sign alone is not a number.
    assert(signed_suffix(seq![b')'], 0) == None) by(compute);
    assert(signed_suffix(seq![b'+', b')'], 0) == None) by(compute);
    assert(signed_suffix(seq![b'-', b')'], 0) == None) by(compute);
    assert(signed_suffix(seq![b'2', b' ', b')'], 0) == None) by(compute);
    assert(signed_suffix(seq![b'2', b'x', b')'], 0) == None) by(compute);
    assert(signed_suffix(seq![b'+', b'0', b'2', b')'], 0) == Some(2i32)) by(compute);
    assert(signed_suffix(seq![b'2', b'1', b'4', b'7', b'4', b'8', b'3', b'6', b'4', b'7', b')'], 0)
        == Some(i32::MAX)) by(compute);
    assert(signed_suffix(seq![b'2', b'1', b'4', b'7', b'4', b'8', b'3', b'6', b'4', b'8', b')'], 0)
        == None) by(compute);
    assert(signed_suffix(seq![b'-', b'2', b'1', b'4', b'7', b'4', b'8', b'3', b'6', b'4', b'8', b')'], 0)
        == Some(i32::MIN)) by(compute);
    assert(signed_suffix(seq![b'-', b'2', b'1', b'4', b'7', b'4', b'8', b'3', b'6', b'4', b'9', b')'], 0)
        == None) by(compute);
}

pub(super) fn errno_expectations() {
    use crate::release_diagnostic_policy::{diagnostic_route, publication_errno, Origin};
    let recorded = vec!["publish.call".to_string(), "main.config".to_string()];
    // E_RELEASE_PUBLICATION: fail (os error 2), with a second case missing only the final byte.
    let good = [
        b'E', b'_', b'R', b'E', b'L', b'E', b'A', b'S', b'E', b'_', b'P', b'U',
        b'B', b'L', b'I', b'C', b'A', b'T', b'I', b'O', b'N', b':', b' ', b'f',
        b'a', b'i', b'l', b' ', b'(', b'o', b's', b' ', b'e', b'r', b'r', b'o',
        b'r', b' ', b'2', b')',
    ];
    let (bad, _) = good.as_slice().split_at(39);
    proof {
        use crate::release_diagnostic_policy::{marker_end, PREFIX, MARKER};
        reveal_with_fuel(marker_end, 4);
        reveal_with_fuel(crate::release_diagnostic_policy::decimal, 2);
        assert(good@.subrange(0, 23) =~= PREFIX@);
        assert(good@.subrange(27, 38) =~= MARKER@);
        assert(good@.subrange(29, 40)[10] != MARKER@[10]);
        assert(good@.subrange(28, 39)[10] != MARKER@[10]);
        assert(marker_end(good@, 40) == Some(38int));
        assert(publication_errno(good@) == Some(2i32));
        assert(publication_errno(bad@) == None);
    }
    let (_, frames, error) = diagnostic_route::<u8>(&recorded, "ValueError", &good, None);
    assert(error == Origin::<u8>::Spawn(2i32));
    assert(frames.len() == 4 && frames[0]@ == "publish.call"@ && frames[1]@ == "main.config"@
        && frames[2]@ == "config.api"@ && frames[3]@ == "api.check_output"@);
    let (_, plain, malformed) = diagnostic_route::<u8>(&recorded, "ValueError", bad, None);
    assert(malformed is Recorded && plain.len() == 2);
    let (_, no_extra, other) = diagnostic_route::<u8>(&recorded, "RuntimeError", &good, None);
    assert(other is Recorded && no_extra.len() == 2);
    let deeper = vec!["main.config".to_string(), "config.require".to_string()];
    let (last, _, nested) = diagnostic_route::<u8>(&deeper, "ValueError", &good, None);
    assert(last@ == "config.require"@ && nested is Recorded);
    let caught = ["original"];
    let (_, replaced, first) = diagnostic_route(&recorded, "ValueError", &good, Some((7u8, &caught)));
    assert(first == Origin::Caught(7u8) && replaced.len() == 1 && replaced[0]@ == "original"@);
    let empty: Vec<String> = Vec::new();
    let (none, sites, absent) = diagnostic_route::<u8>(&empty, "ValueError", &good, None);
    assert(none@ == ""@ && sites.len() == 0 && absent is Recorded);
}

pub(super) fn path_trace_expectations() {
    use crate::release_diagnostic_policy::path_frames;
    let legacy = path_frames(9, false);
    let decoded = path_frames(9, true);
    let current = path_frames(10, false);
    let split = path_frames(13, false);
    let split_decode = path_frames(13, true);
    let unified = path_frames(14, true);
    assert(legacy[0].is_none() && legacy[1] == Some(("pathlib", "Path.read_text", "with self.open(")));
    assert(legacy[2] == Some(("pathlib", "Path.open", "return io.open(")));
    assert(legacy[3] == Some(("pathlib", "Path._opener", "return self._accessor.open(")));
    assert(decoded[1] == Some(("pathlib", "Path.read_text", "return f.read(")));
    assert(decoded[2].is_none() && decoded[3].is_none());
    assert(current[2] == legacy[2] && current[3].is_none());
    assert(split[0] == Some(("pathlib", "Path.read_text", "return PathBase.read_text(")));
    assert(split[1] == Some(("pathlib._abc", "PathBase.read_text", "with self.open(")));
    assert(split[2] == legacy[2] && split[3].is_none());
    assert(split_decode[0] == split[0] && split_decode[2].is_none() && split_decode[3].is_none());
    assert(split_decode[1] == Some(("pathlib._abc", "PathBase.read_text", "return f.read(")));
    assert(unified[0].is_none() && unified[1] == decoded[1]);
}

fn host_frame_expectations() {
    use crate::release_diagnostic_policy::{frame_source, host_frame, HostSite};
    let site: HostSite = ("publish".to_string(), "launch".to_string(), 3, 4, 8, 2);
    let rows = |script: &String| -> (n: Option<usize>)
        requires script@ == "publish"@
        ensures n == Some(4usize)
    { Some(4) };
    let frame = host_frame(Some(&site), rows);
    assert(frame matches Some(f) && f.0@ == "publish"@ && f.1@ == "launch"@
        && (f.2, f.3, f.4, f.5) == (3usize, 4usize, 8usize, 2usize));
    let unknown = host_frame(None, rows);
    let shorter = host_frame(Some(&site), |_: &String| -> (n: Option<usize>)
        ensures n == Some(3usize)
    { Some(3) });
    let absent = host_frame(Some(&site), |_: &String| -> (n: Option<usize>)
        ensures n.is_none()
    { None });
    assert(unknown.is_none() && shorter.is_none() && absent.is_none());
    let missing = |_: u8| -> (n: Option<u8>) ensures n.is_none() { None };
    let builtin = || -> (n: Option<u8>) ensures n == Some(7u8) { Some(7) };
    let explicit = frame_source(Some(1u8), missing, builtin);
    let default = frame_source(None, missing, builtin);
    assert(explicit.is_none() && default == Some(7u8));
}

fn receipt_expectations() {
    use crate::release_diagnostic_policy::prepare_diagnostic;
    let open = |p: u8| -> (r: Result<u8, u8>)
        requires p == 4u8
        ensures r == Ok(6u8)
    { Ok(6) };
    let decode = |b: u8| -> (r: Result<u8, u8>)
        requires b == 6u8
        ensures r == Ok(8u8)
    { Ok(8) };
    // A bad receipt must not require a usable path.
    let first = prepare_diagnostic(Err::<u8, u8>(1), Some(3), open, decode);
    let default = prepare_diagnostic(Ok(5u8), None, open, decode);
    let loaded = prepare_diagnostic(Ok(5u8), Some(4), open, decode);
    assert(first == Err(1u8) && default == Ok((5u8, None)));
    assert(loaded == Ok((5u8, Some(8u8))));
    let bad_path = |_: u8| -> (r: Result<u8, u8>) ensures r == Err(2u8) { Err(2) };
    let bad_map = |_: u8| -> (r: Result<u8, u8>) ensures r == Err(3u8) { Err(3) };
    let failed_open = prepare_diagnostic(Ok(5u8), Some(4), bad_path, decode);
    let failed_decode = prepare_diagnostic(Ok(5u8), Some(4), open, bad_map);
    assert(failed_open == Err(2u8) && failed_decode == Err(3u8));
}

fn translation_expectations() {
    use crate::release_diagnostic_policy::{child_message, library_trace, replay_decode, LibraryFrame};
    let render = |value: u8| -> (r: Result<u8, u8>)
        ensures r == Ok(value)
    { Ok(value) };
    let disagree = |s: &'static str| -> (r: &'static str) ensures r == s { s };
    let disagreement = |_: &'static str| -> (r: u8) ensures r == 9 { 9 };
    let decoded = replay_decode(false, Err::<u8, u8>(3), render, disagreement);
    let failed = replay_decode(true, Err::<u8, u8>(7),
        |e: u8| -> (r: Result<u8, u8>) ensures r == Err(e) { Err(e) }, disagreement);
    assert(decoded == Ok(3) && failed == Err(7));
    let never = |_: u8| -> (r: Result<u8, &'static str>) requires false, { Ok(0) };
    let json = replay_decode(true, Ok(4u8), never, disagree);
    let utf8 = replay_decode(false, Ok(4u8), never, disagree);
    assert(json == Err("the original and current JSON decoders disagree"));
    assert(utf8 == Err("the original and current UTF-8 decoders disagree"));
    let keep = child_message(5u8, None::<&(i32, [u8; 1])>, |_, _| -> (r: Result<u8, u8>)
        requires false,
    { Ok(6) });
    assert(keep == Ok(5));
    let child = (23i32, [42u8]);
    let replaced = child_message(5u8, Some(&child),
        |status: i32, argv: &[u8; 1]| -> (r: Result<u8, u8>)
            requires status == 23 && argv[0] == 42
            ensures r == Ok(7)
        { Ok(7) });
    let failed = child_message(5u8, Some(&child),
        |_, _| -> (r: Result<u8, u8>) ensures r == Err(8) { Err(8) });
    assert(replaced == Ok(7) && failed == Err(8));
    let frames: [LibraryFrame; 3] = [("a", "b", "c"), ("d", "e", "f"), ("g", "h", "i")];
    let walked = library_trace(&frames, |_: LibraryFrame| -> (r: Option<u8>)
        ensures r.is_none()
    { None });
    assert(walked.is_ok());
    let first = library_trace(&frames, |f: LibraryFrame| -> (r: Option<u8>)
        ensures r == if f.0@ == "a"@ { None } else if f.0@ == "d"@ { Some(1u8) } else { Some(2u8) }
    { if f.0 == "a" { None } else if f.0 == "d" { Some(1) } else { Some(2) } });
    assert(first == Err(1u8));
}

fn attribute_expectations() {
    use vstd::string::StringSliceAdditionalSpecFns;
    use crate::release_diagnostic_policy::{attributes, class_parts, lookup_prefix};
    let (module, name) = class_parts("a.b.C");
    let (default, plain) = class_parts("ValueError");
    let (empty_module, empty_name) = class_parts(".");
    proof {
        reveal_strlit("a.b.C");
        reveal_strlit("ValueError");
        reveal_strlit(".");
        vstd::string::is_ascii_spec_bytes("a.b.C");
        vstd::string::is_ascii_spec_bytes("ValueError");
        vstd::string::is_ascii_spec_bytes(".");
        assert("a.b.C".spec_bytes() =~= seq![b'a', b'.', b'b', b'.', b'C']);
        assert("ValueError".spec_bytes().len() == 10);
        assert(".".spec_bytes() =~= seq![b'.']);
        assert(".".len() == 1);
        assert(".".spec_bytes()[0] == b'.');
        assert(module.spec_bytes() =~= seq![b'a', b'.', b'b']);
        assert(name.spec_bytes() =~= seq![b'C']);
        assert(default@ == "builtins"@ && plain@ == "ValueError"@);
        assert(empty_module.spec_bytes().len() == 0 && empty_name.spec_bytes().len() == 0);
    }
    proof { reveal_with_fuel(lookup_prefix, 4); }
    let path = ["Path", "read_text"];
    let import = attributes(Err::<u8, u8>(7), &path,
        |_: u8, _: &str| -> (r: Result<u8, u8>) requires false, { Ok(0) });
    assert(import == Err(7u8));
    let missing_class = attributes(Ok(1u8), &path,
        |obj: u8, key: &str| -> (r: Result<u8, u8>)
            requires obj == 1 && key@ == "Path"@
            ensures r == Err(8)
        { Err(8) });
    assert(missing_class == Err(8u8));
    let missing_method = attributes(Ok(1u8), &path,
        |obj: u8, key: &str| -> (r: Result<u8, u8>)
            requires (obj == 1 && key@ == "Path"@) || (obj == 2 && key@ == "read_text"@)
            ensures r == if obj == 1 { Ok(2u8) } else { Err(9u8) }
        { if obj == 1 { Ok(2) } else { Err(9) } });
    assert(missing_method == Err(9u8));
    let longer = ["Path", "read_text", "unused"];
    let middle = attributes(Ok(1u8), &longer,
        |obj: u8, key: &str| -> (r: Result<u8, u8>)
            requires (obj == 1 && key@ == "Path"@) || (obj == 2 && key@ == "read_text"@)
            ensures r == if obj == 1 { Ok(2u8) } else { Err(10u8) }
        { if obj == 1 { Ok(2) } else { Err(10) } });
    assert(middle == Err(10u8));
    let found = attributes(Ok(1u8), &path,
        |obj: u8, key: &str| -> (r: Result<u8, u8>)
            requires (obj == 1 && key@ == "Path"@) || (obj == 2 && key@ == "read_text"@)
            ensures r == if obj == 1 { Ok(2u8) } else { Ok(3u8) }
        { if obj == 1 { Ok(2) } else { Ok(3) } });
    assert(found == Ok(3u8));
}

pub(super) fn traceback_expectations() {
    use crate::release_diagnostic_policy::{presentation, read_positions, source_columns, write_traceback};
    let old = read_positions(10);
    let new = read_positions(11);
    let none = source_columns(new, false, 22, 6);
    let range = source_columns(new, true, 22, 6);
    assert(!old && new && none is None && range == Some((22usize,6usize)));

    let hidden = presentation(old,260,range,
        |_: &'static str, _: usize| -> Result<(),u8> requires false, { Err(1) });
    assert(hidden == Ok(()));
    let only_line = presentation(new,260,none,
        |key: &'static str, value: usize| -> (r: Result<(),u8>)
            requires key@ == "end_lineno"@ && value == 260
            ensures r == Ok(())
        { Ok(()) });
    assert(only_line == Ok(()));
    let accepted = presentation(true,260,range,
        |key: &'static str, value: usize| -> (r: Result<(),u8>)
            requires (key@ == "end_lineno"@ && value == 260)
                || (key@ == "colno"@ && value == 22) || (key@ == "end_colno"@ && value == 6)
            ensures r == Ok(())
        { Ok(()) });
    assert(accepted == Ok(()));
    let line_error = presentation(true,260,range,
        |_: &'static str, n: usize| -> (r: Result<(),u8>)
            requires n == 260
            ensures r == Err(1u8)
        { Err(1) });
    let left_error = presentation(true,260,range,
        |_: &'static str, n: usize| -> (r: Result<(),u8>)
            requires n == 260 || n == 22
            ensures r == if n == 260 { Ok(()) } else { Err(2u8) }
        { if n == 260 { Ok(()) } else { Err(2) } });
    let right_error = presentation(true,260,range,
        |_: &'static str, n: usize| -> (r: Result<(),u8>)
            ensures r == if n == 6 { Err(3u8) } else { Ok(()) }
        { if n == 6 { Err(3) } else { Ok(()) } });
    assert(line_error == Err(1u8) && left_error == Err(2u8) && right_error == Err(3u8));

    let forbidden = || -> Result<(),u8> requires false, { Ok(()) };
    let ok = || -> (r: Result<(),u8>) ensures r == Ok(()) { Ok(()) };
    let fail = || -> (r: Result<(),u8>) ensures r == Err(7u8) { Err(7) };
    let legacy = write_traceback(12,forbidden,fail);
    let color = write_traceback(13,fail,forbidden);
    let stderr = write_traceback(13,ok,fail);
    let complete = write_traceback(14,ok,ok);
    assert(legacy == Err(7u8) && color == Err(7u8) && stderr == Err(7u8) && complete == Ok(()));
}

pub(super) fn instruction_expectations() {
    use crate::release_diagnostic_policy::{FrameRange, instruction_range};
    let skip = |_: u8| -> Result<(u8, Option<usize>), u8> requires false, { Err(8) };
    let no_read = |_: u8| -> Result<FrameRange, u8> requires false, { Err(9) };
    let unavailable = instruction_range(21, false, Err(7u8), skip, no_read);
    let call = Ok((1u8, false, true));
    let ignored = instruction_range(21, true, call, skip, no_read);
    assert(unavailable == Some(Err(7u8)) && ignored.is_none());

    let bad = |_: u8| -> (r: Result<(u8, Option<usize>), u8>) ensures r == Err(8u8) { Err(8) };
    let missing = |_: u8| -> (r: Result<(u8, Option<usize>), u8>)
        ensures r == Ok((2u8, None)) { Ok((2, None)) };
    let position = |i: u8| -> (r: Result<(u8, Option<usize>), u8>)
        ensures r == Ok((i, Some(21usize))) { Ok((i, Some(21))) };
    let error = instruction_range(21, false, call, bad, no_read);
    let unknown = instruction_range(21, false, call, missing, no_read);
    let other = instruction_range(20, false, call, position, no_read);
    assert(error == Some(Err(8u8)) && unknown.is_none() && other.is_none());

    let failed = |_: u8| -> (r: Result<FrameRange, u8>) ensures r == Err(9u8) { Err(9) };
    let read = |i: u8| -> (r: Result<FrameRange, u8>)
        ensures r == if i == 1 { Ok((21usize, None)) } else { Ok((24usize, Some((7usize, 3usize)))) }
    { if i == 1 { Ok((21, None)) } else { Ok((24, Some((7, 3)))) } };
    let tail = instruction_range(21, false, call, position, failed);
    let first = instruction_range(21, false, call, position, read);
    let second = instruction_range(21, false, Ok((2u8, false, true)), position, read);
    let raised = instruction_range(21, true, Ok((2u8, true, false)), position, read);
    assert(tail == Some(Err(9u8)));
    assert(first == Some(Ok((21usize, None))));
    assert(second == Some(Ok((24usize, Some((7usize, 3usize))))) && raised == second);
}

pub(super) fn boundary_expectations() {
    instruction_expectations();
    attribute_expectations();
    traceback_expectations();
    host_frame_expectations();
    receipt_expectations();
    translation_expectations();
    number_expectations();
    errno_expectations();
    use crate::release_diagnostic_policy::{
        at_source_line, first_source, frame_range, has_receipt, install_sources,
        put_excerpt, source_line, trace, trace_sites, Trace,
    };
    let matches = |i: usize| -> (b: bool)
        ensures b == (i == 1 || i == 2)
    { i == 1 || i == 2 };
    let hit = first_source(3, matches);
    assert(!matches.ensures((1usize,), false));
    let none = first_source(2, |i: usize| -> (b: bool)
        ensures b == (i == 2)
    { i == 2 });
    assert(hit == Some(1usize) && none.is_none());
    let ok = || -> (r: Result<(), u8>) ensures r.is_ok() { Ok(()) };
    let err1 = || -> (r: Result<(), u8>) ensures r == Err(1u8) { Err(1u8) };
    let err2 = || -> (r: Result<(), u8>) ensures r == Err(2u8) { Err(2u8) };
    let plan_only = install_sources(false, ok, err2);
    let first_failure = install_sources(true, err1, err2);
    let second_failure = install_sources(true, ok, err2);
    assert(plan_only.is_ok() && first_failure == Err(1u8) && second_failure == Err(2u8));
    let mut lines = vec![0u8, 0u8, 0u8];
    let first_row = put_excerpt(&mut lines, 1, 11);
    let last_row = put_excerpt(&mut lines, 3, 33);
    let zero = put_excerpt(&mut lines, 0, 44);
    let beyond = put_excerpt(&mut lines, 4, 55);
    assert(first_row && last_row && !zero && !beyond);
    assert(lines@ =~= seq![11u8, 0u8, 33u8]);
    let excerpts = [(3usize, "old"), (1usize, "first"), (3usize, "last")];
    let ordered = crate::release_diagnostic_policy::excerpt_lines(&excerpts);
    assert(ordered is Some);
    let shown = ordered.unwrap();
    assert(shown.len() == 3);
    proof {
        reveal_with_fuel(crate::release_diagnostic_policy::excerpt_at,4);
        reveal_strlit("first");
        reveal_strlit("last");
        reveal_strlit("\n");
        reveal_strlit("first\n");
        reveal_strlit("last\n");
        assert("first"@ + "\n"@ =~= "first\n"@);
        assert("last"@ + "\n"@ =~= "last\n"@);
        assert(shown@[0]@ == "first\n"@);
        assert(shown@[1]@ == "\n"@);
        assert(shown@[2]@ == "last\n"@);
    }
    let empty = crate::release_diagnostic_policy::excerpt_lines(&[]);
    assert(empty matches Some(v) && v.len() == 0);
    let past = [(2usize, "too far"), (1usize, "last")];
    let reversed = crate::release_diagnostic_policy::excerpt_lines(&past);
    assert(past@[0].0 == 2 && past@[1].0 == 1);
    assert(reversed is None);
    let invalid = [(0usize, "zero")];
    let zero_row = crate::release_diagnostic_policy::excerpt_lines(&invalid);
    assert(invalid@[0].0 == 0);
    assert(zero_row is None);
    let missing = source_line(1, None);
    let input = [255u8];
    let data = Some(input.as_slice());
    let text = Some("{");
    let bad_json = trace("json.decoder.JSONDecodeError", "", text, data);
    let bad_bytes = trace("UnicodeDecodeError", "", text, data);
    let absent_json = trace("json.decoder.JSONDecodeError", "", None, data);
    let absent_bytes = trace("UnicodeDecodeError", "", text, None);
    let read = trace("PermissionError", "plan.read_event", None, None);
    let other = trace("PermissionError", "main.config", None, None);
    let key = trace("KeyError", "request.token", None, None);
    assert(bad_json matches Trace::Json(s) && s@ == "{"@);
    assert(bad_bytes matches Trace::Unicode(b) && b@ == seq![255u8]);
    assert(absent_json is Plain && absent_bytes is Plain);
    assert(read is ReadEvent && other is Plain && key is Environment);
    let first = source_line(21, Some(0));
    let last = source_line(usize::MAX - 2, Some(2));
    let overflow = source_line(usize::MAX, Some(1));
    assert(missing.is_none() && first == Some(21usize));
    assert(last == Some(usize::MAX) && overflow.is_none());
    let accepted = at_source_line(21, first);
    let wrong = at_source_line(22, first);
    let unknown = at_source_line(21, None);
    assert(accepted && !wrong && !unknown);
    let span = frame_range(21, Some(24), Some(7), Some(3));
    let partial = frame_range(21, None, Some(0), None);
    let right_only = frame_range(21, Some(22), None, Some(7));
    assert(span == (24usize, Some((7usize, 3usize))));
    assert(partial == (21usize, None) && right_only == (22usize, None));
    let empty = has_receipt(0);
    let single = has_receipt(1);
    assert(!empty && single);
    use crate::release_diagnostic_policy::complete_child;
    let skipped = complete_child(Some(7), None, 0,
        || -> (r: Result<(), u8>) requires false, { Err(1) });
    let signaled = complete_child(None, Some(15), 1, ok);
    let missing = complete_child(None, None, 1, ok);
    let overridden = complete_child(Some(0), None, 9, err2);
    assert(skipped == Ok(7i32) && signaled == Ok(143i32));
    assert(missing == Ok(1i32) && overridden == Err(2u8));
    let frames = ["caught"];
    let original = vec!["outer".to_string()];
    let normal = trace_sites(&original, None, false);
    let spawned = trace_sites(&original, None, true);
    let replaced = trace_sites(&original, Some(&frames), true);
    assert(normal.len() == 1 && normal[0]@ == "outer"@);
    assert(spawned.len() == 3 && spawned[0]@ == "outer"@
        && spawned[1]@ == "config.api"@ && spawned[2]@ == "api.check_output"@);
    assert(replaced.len() == 1 && replaced[0]@ == "caught"@);
    let both = retention(true, true);
    let native = retention(false, true);
    assert(both is Both && native is Native);
    let observed = include_setup(false, false, false, false);
    assert(!observed);
    let observed = include_setup(false, true, false, false);
    assert(observed);
    let observed = include_setup(false, false, true, false);
    assert(observed);
    let observed = include_setup(false, false, false, true);
    assert(observed);
    let observed = include_tool(true, true, false);
    assert(observed);
    let observed = include_tool(false, false, true);
    assert(observed);
    let observed = include_tool(false, false, false);
    assert(!observed);
    let fresh = default_contracts(true, false);
    let old = default_contracts(false, false);
    let saved_off = default_contracts(true, true);
    assert(fresh && !old && !saved_off);
    let valid = accepts_contracts(true, fresh);
    let blocked = accepts_contracts(true, saved_off);
    let unchanged = accepts_contracts(false, old);
    let manual = accepts_contracts(false, true);
    assert(valid && !blocked && unchanged && manual);
    let all = native_features(true, false);
    let excluded = native_features(false, true);
    let incomplete = native_features(false, false);
    assert(all && excluded && !incomplete);
    let full_native = select_check(true, true, true);
    let partial_native = select_check(true, false, true);
    let partial_custom = select_check(true, false, false);
    let disabled_native = select_check(false, false, true);
    assert(full_native is Registered && partial_native is MissingFeatures);
    assert(!(partial_custom is Registered) && !(partial_custom is MissingFeatures));
    assert(!(disabled_native is Registered) && !(disabled_native is MissingFeatures));
    let observed = accepts_repository(false, false, false);
    assert(observed);
    let observed = accepts_repository(true, false, false);
    assert(!observed);
    let observed = accepts_repository(false, true, false);
    assert(!observed);
    let observed = accepts_repository(true, true, true);
    assert(observed);
    let observed = accepts_channel(true, true, false, false);
    assert(observed);
    let observed = accepts_channel(false, true, false, false);
    assert(!observed);
    let observed = accepts_channel(false, false, true, false);
    assert(observed);
    let observed = accepts_channel(false, false, false, true);
    assert(observed);
    let observed = accepts_channel(true, false, false, false);
    assert(!observed);
    let observed = accepts_override(false, true, true);
    assert(!observed);
    let observed = accepts_override(true, false, true);
    assert(!observed);
    let observed = accepts_override(true, true, false);
    assert(!observed);
    let observed = accepts_override(true, true, true);
    assert(observed);
    let inherited = effective_channel(false);
    let overridden = effective_channel(true);
    assert(!inherited && overridden);
}
}

#[verifier::external]
pub(super) fn check_installed_release_action() {
    let producer_template = include_str!("../scaffold/.github/workflows/{%if(release_plan)%}release.yml{%endif%}.jinja");
    let installation_step = "{% include 'release-tool-step.jinja' %}";
    let (source, rest) = producer_template.split_once("  build:\n").expect("binary build job");
    let (build, publish) = rest.split_once("  publish:\n").expect("publish job");
    for job in [source, build, publish] {
        assert_eq!(job.matches(installation_step).count(), 1,
                   "each template release job must install the selected publisher");
    }
    let (bootstrap, _) = build.split_once("run: chrono-host-release bind-template-source")
        .expect("binary source binding");
    assert!(bootstrap.contains(installation_step), "install the publisher before binding the source");
    let workflows = [
        include_str!("../.github/workflows/issue-roadmap.yml"),
        include_str!("../.github/workflows/release.yml"),
        include_str!("../.github/workflows/publish-component-action.yml"),
    ];
    let prefix = "uses: chrono-harness/chrono-harness-host-release@";
    let mut selected = None;
    for workflow in workflows {
        let mut refs = workflow.lines().filter_map(|line| line.trim().strip_prefix(prefix)).peekable();
        assert!(refs.peek().is_some(), "missing host-release installation Action");
        for action in refs {
            assert!(fixed_action_oid(action.as_bytes()), "expected a full lowercase Git object name");
            assert_eq!(*selected.get_or_insert(action), action, "deployed host-release versions differ");
        }
    }
}

#[verifier::external]
pub(super) fn check_roadmap_locale() {
    let adapter = include_str!("../scaffold/.chrono-harness/{%include'render-adapter-directory.jinja'%}/host_adapters.rs.jinja");
    assert_eq!(adapter.matches("{% include 'verification/roadmap_lock.rs' %}").count(), 1);
    let workflow = include_str!("../scaffold/.github/workflows/{%if(manage_roadmap)%}issue-roadmap.yml{%endif%}.jinja");
    assert!(workflow.contains("{% if language == 'en' -%}\nenv:\n  CHRONO_ROADMAP_LANGUAGE: en\n{% endif -%}"));
}

#[verifier::external]
pub(super) fn check_repository_validator() {
    // The product check compares the entire shipped projection and runs Copier's validator.
    let projection = include_str!("../render-selection.jinja");
    assert!(projection.starts_with("{# Generated by verification/render_selection.rs. #}"));
    let source = include_str!("../copier.yml");
    let (_, question) = source.split_once("\nrepository:\n").expect("missing Copier repository question");
    let (question, _) = question.split_once("\ndev_branch:").expect("missing next Copier question");
    let (_, validator) = question.split_once("  validator: >-\n").expect("missing Copier repository validator");
    assert_eq!(validator, r#"    {%- import 'render-selection.jinja' as policy -%}
    {%- if not policy.repository['pr' in features, not not repository, not not (repository | regex_search(policy.repository_pattern))] -%}
    {{ messages.repo_name }}
    {%- endif -%}"#);
    let loader = include_str!("../tests/check.sh");
    assert!(loader.contains("sh tests/checks.sh checks"));
    assert!(loader.contains("sh tests/test-fetch.sh"));
    assert!(include_str!("../tests/checks.sh").contains("cargo build --locked"));
    let samples = include_str!("../tests/check_render.py");
    let update = include_str!("../tests/check_update.py");
    assert!(update.contains("from check_render import run"));
    assert!(update.contains("run(__file__)"));
    assert!(samples.contains("os.execv"));
    let cases = include_str!("../tests/checks/src/cases.rs");
    assert!(cases.contains("repository=sample/.github"));
    assert!(cases.contains("repository=sample/.github-extra"));
    assert!(cases.contains("请输入 owner/name"));
    let staging = include_str!("../tests/checks/src/checkout.rs");
    assert!(staging.contains("policy::acquire_lease("));
}

#[verifier::external]
pub(super) fn check_landing_reader() {
    let workflow = include_str!("../scaffold/.github/workflows/{%if(check_landed_dependencies)%}check-landed-dependency.yml{%endif%}");
    let mut selector = None;
    for source in [
        workflow,
        include_str!("../.github/workflows/copier.yml"),
        include_str!("../.github/workflows/dependency-landing.yml"),
    ] {
        let actions = source.lines().filter_map(|line|
            line.trim().strip_prefix("uses: chrono-harness/chrono-harness-host-release@"));
        assert_eq!(actions.clone().count(), 2);
        for action in actions {
            assert!(fixed_action_oid(action.as_bytes()));
            assert_eq!(*selector.get_or_insert(action), action, "landing tools differ");
        }
    }
    let (checkout, choice) = workflow.split_once("id: report-reader\n        uses: chrono-harness/chrono-harness-ci@")
        .expect("missing pinned landing reader");
    let (revision, steps) = choice.split_once('\n').expect("missing landing check steps");
    assert!(fixed_action_oid(revision.as_bytes()), "landing reader needs a fixed action revision");
    assert!(checkout.contains("ref: ${{ github.workflow_sha }}\n          path: workflow\n          sparse-checkout: .github/landed_report.py\n          sparse-checkout-cone-mode: false"));
    let (_, reader) = steps.split_once("id: check\n").expect("missing landed check");
    let (_, output) = reader.split_once(r#"python3 ../workflow/.github/landed_report.py "$BASE" "$CANDIDATE""#)
        .expect("landing reader must use the selected host and its runner");
    assert!(reader.contains("REPORT_READER: ${{ steps.report-reader.outputs.executable }}"));
    let launcher = include_str!("../scaffold/.github/{%if(check_landed_dependencies)%}landed_report.py{%endif%}.jinja");
    assert!(launcher.contains(r#"reader = os.environ.get("REPORT_READER", "chrono-ci")"#));
    assert!(launcher.contains(r#"reader, "landed-report-python-trace", "{{ landed_report_origin }}", __file__"#));
    let integration = include_str!("../tests/test_landed_dependency.py");
    assert!(integration.contains(r#"runpy.run_path(str(script), run_name="__main__")"#));
    assert!(output.contains("if: always()"));
    assert!(output.contains("steps.landing.outputs.paths ||"));
    assert!(output.contains("'host/.chrono-harness/state/collection/' }}"));
    assert!(output.contains("${{ steps.prepare.outputs.originals }}"));
}

#[verifier::external]
pub(super) fn check_sample_inputs() {
    macro_rules! check_file {
        ($path:literal) => {{
            let bytes = std::fs::read($path).expect(concat!("read sample input ", $path));
            assert!(
                bytes.as_slice() == include_bytes!(concat!("../", $path)).as_slice(),
                "sample input differs from the compiled source: {}", $path
            );
        }};
    }

    check_file!(".github/workflows/dependabot-auto-merge.yml");
    check_file!(".github/checkout_landed.py");
    check_file!(".github/recover_landing.py");
    check_file!("scaffold/.github/{%include'render-landing-filename.jinja'%}");
    check_file!(".github/roadmap.cjs");
    check_file!("render-auto-merge-filename.jinja");
    check_file!("registered-judges.jinja");
    check_file!("render-ci-directory.jinja");
    check_file!("render-fetch-directory.jinja");
    check_file!("render-landing-filename.jinja");
    check_file!("render-maintenance-filename.jinja");
    check_file!("render-retention-directory.jinja");
    check_file!("render-selection-filename.jinja");
    check_file!("render-setup-sequence-filename.jinja");
    check_file!("render-tools-only-filename.jinja");
    check_file!("scaffold/.chrono-harness/{%include'render-ci-directory.jinja'%}/launch-hosted.sh.jinja");
    check_file!("scaffold/.chrono-harness/{%include'render-retention-directory.jinja'%}/mise.toml.jinja");
    check_file!("scaffold/.chrono-harness/{%include'render-installer-directory.jinja'%}/{%include'render-tools-only-filename.jinja'%}.jinja");
    check_file!("tests/test-maintenance.sh");
    check_file!(".chrono-harness/maintain-linked.sh");
    check_file!("tests/test-linked-maintenance.sh");
    check_file!("setup-sequence.jinja");
    check_file!("scaffold/.chrono-harness/{%include'render-maintenance-filename.jinja'%}.jinja");
    check_file!("scaffold/.config/mise/conf.d/{%include'render-selection-filename.jinja'%}.jinja");
    check_file!("scaffold/.chrono-harness/{%include'render-adapter-directory.jinja'%}/{%include'render-setup-sequence-filename.jinja'%}.jinja");
    check_file!("verification/compatible_update.py");
    check_file!("tests/fixtures/compatible-update.json");
    check_file!("tests/checks/src/compatible.rs");
    check_file!("tests/checks/src/diagnostics.rs");
    check_file!("tests/fixtures/host-diagnostics.py");
    check_file!("scaffold/.github/{%if(manage_roadmap)%}roadmap.cjs{%endif%}");
    check_file!("scaffold/.github/workflows/{%include'render-auto-merge-filename.jinja'%}.jinja");
    check_file!("scaffold/.chrono-harness/{%if(release_plan)%}release.json{%endif%}.jinja");
    check_file!("scaffold/.github/{%if(release_plan)%}release{%endif%}/plan.py");
    check_file!("scaffold/.github/{%if(release_plan)%}release{%endif%}/publish.py");
    check_file!("release-diagnostics/build.rs");
    check_file!("release-diagnostics/src/frames.rs");
    check_file!("release-diagnostics/src/lib.rs");
    check_file!("scaffold/.github/{%if(release_plan)%}release{%endif%}/diagnostics.sh");
    check_file!(".chrono-harness/installer/fetch.sh");
    check_file!("scaffold/.chrono-harness/{%include'render-fetch-directory.jinja'%}/fetch.sh.jinja");
    check_file!("tests/test-fetch.sh");
    check_file!("tests/test-landing.sh");
    check_file!("tests/roadmap/src/main.rs");
    check_file!("tests/roadmap/Cargo.lock");
    check_file!("tests/roadmap.test.cjs");
    check_file!("tests/test_release.py");
    check_file!("tests/checks/src/release_tests.rs");
    check_file!("tests/checks/src/release_tests/landings.rs");
    check_file!("tests/checks/src/release_tests/binaries.rs");
}
