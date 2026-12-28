use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

mod frames;
mod policy;
use policy::Trace;

#[derive(Deserialize)]
struct Diagnostic {
    class: String,
    message: String,
    frames: Vec<String>,
    json_source: Option<String>,
    child: Option<(i32, Vec<String>)>,
    undecodable: Option<Vec<u8>>,
}

/// A host can retain just its historical diagnostic lines and expression spans.
#[derive(Deserialize)]
struct HostSources {
    lines: BTreeMap<String, Vec<String>>,
    sites: BTreeMap<String, policy::HostSite>,
}

// verus-boundary e0c696cb90eb12c4f1542f5133b396eba8d33c72943573f2a0f2a483607f0009 Import and traverse Python attributes in the active interpreter.
fn function<'py>(py: Python<'py>, module: &str, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let mut object = py.import(module)?.into_any();
    for part in name.split('.') {
        object = object.getattr(part)?;
    }
    Ok(object)
}

struct Formatter<'py> {
    py: Python<'py>,
    traceback: Bound<'py, PyModule>,
    stack: Bound<'py, PyList>,
    positions: bool,
}

impl Formatter<'_> {
    // verus-boundary f265a7250981745d0f971f374a21149a4a0b3c3f8f89614ed972ec2a3bd7ae9d Populate CPython FrameSummary with presentation's coordinates and append to its stack.
    fn append(
        &self,
        path: &str,
        name: &str,
        start: usize,
        end: usize,
        columns: Option<(usize, usize)>,
    ) -> PyResult<()> {
        let kwargs = PyDict::new(self.py);
        if let Some((end, columns)) = policy::presentation(self.positions, end, columns) {
            kwargs.set_item("end_lineno", end)?;
            if let Some((left, right)) = columns {
                kwargs.set_item("colno", left)?;
                kwargs.set_item("end_colno", right)?;
            }
        }
        self.stack.append(
            self.traceback
                .getattr("FrameSummary")?
                .call((path, start, name), Some(&kwargs))?,
        )
    }

    // verus-boundary 58cd8fe1fd2108b72896b47129ce75b82f67cdfd3be2d2efe4ac69cb70c703fe Supply trimmed prefix observations to first_source and CPython instruction fields to the line and range checks.
    fn library(&self, module: &str, name: &str, starts: &str) -> PyResult<()> {
        let func = function(self.py, module, name)?;
        let code = func.getattr("__code__")?;
        let path = code.getattr("co_filename")?.extract::<String>()?;
        let (lines, first): (Vec<String>, usize) = self
            .py
            .import("inspect")?
            .call_method1("getsourcelines", (&func,))?
            .extract()?;
        let offset = policy::first_source(lines.len(), |i| lines[i].trim_start().starts_with(starts));
        let line = policy::source_line(first, offset).ok_or_else(|| {
            PyValueError::new_err(format!("unknown {module}.{name} source location"))
        })?;
        let mut end = line;
        let mut columns = None;
        if self.positions {
            // The call/raise opcode in the executing interpreter supplies multiline
            // ranges, including each release's changes to the standard library.
            for instruction in self
                .py
                .import("dis")?
                .call_method1("get_instructions", (&func,))?
                .try_iter()?
            {
                let instruction = instruction?;
                let opname = instruction.getattr("opname")?.extract::<String>()?;
                if !policy::opcode(
                    starts.starts_with("raise "),
                    opname == "RAISE_VARARGS",
                    opname.starts_with("CALL"),
                ) {
                    continue;
                }
                let pos = instruction.getattr("positions")?;
                if !policy::at_source_line(line, pos.getattr("lineno")?.extract()?) {
                    continue;
                }
                (end, columns) = policy::frame_range(
                    line,
                    pos.getattr("end_lineno")?.extract()?,
                    pos.getattr("col_offset")?.extract()?,
                    pos.getattr("end_col_offset")?.extract()?,
                );
                break;
            }
        }
        self.append(
            &path,
            &code.getattr("co_name")?.extract::<String>()?,
            line,
            end,
            columns,
        )
    }

    // verus-boundary 0e5be18f52411ca92369136ea18f094d59712f01850c0a7aabcbc4239252f736 Populate CPython linecache using frame_source for script selection and put_excerpt for retained one-based positions.
    fn install_source(&self, path: &str, script: &str, host: Option<&HostSources>) -> PyResult<()> {
        let text = policy::frame_source(
            host,
            |map| {
                map.lines
                    .get(script)
                    .map(|lines| lines.iter().map(|line| format!("{line}\n")).collect())
            },
            || {
                let rows = frames::excerpts(script);
                let count = rows.last().map_or(0, |r| r.0);
                let mut text = vec!["\n".to_owned(); count];
                for (line, source) in rows {
                    if !policy::put_excerpt(&mut text, *line, format!("{source}\n")) {
                        return None;
                    }
                }
                Some(text)
            },
        )
        .ok_or_else(|| PyValueError::new_err(format!("missing diagnostic source {script}")))?;
        self.py
            .import("linecache")?
            .getattr("cache")?
            .set_item(path, (0, self.py.None(), text, path))?;
        Ok(())
    }
}

impl Diagnostic {
    // verus-boundary 5ba602789371a614b4b7aa288ecc67921ddbc6dd7bb0848cc7de4c585005eea4 Supply CPython lookups, decoder results, subprocess rendering and traceback frames to the verified source, message and first-error policies.
    fn display(
        &self,
        py: Python<'_>,
        entry: &Path,
        host: Option<&HostSources>,
        caught: Option<(&PyErr, &[&str])>,
    ) -> PyResult<()> {
        let sys = py.import("sys")?;
        let traceback = py.import("traceback")?;
        let version = sys
            .getattr("version_info")?
            .getattr("minor")?
            .extract::<usize>()?;
        let code = py.import("builtins")?.getattr("compile")?.call1((
            "x[0]",
            "<release position>",
            "eval",
        ))?;
        let mut positions = false;
        if policy::read_positions(version) {
            for value in code.call_method0("co_positions")?.try_iter()? {
                if !value?.get_item(2)?.is_none() {
                    positions = true;
                    break;
                }
            }
        }
        let formatter = Formatter {
            py,
            traceback,
            stack: PyList::empty(py),
            positions,
        };
        let os = py.import("os")?;
        let path = os.call_method1("fsdecode", (entry,))?.extract::<String>()?;
        let publish = entry.file_name().is_some_and(|f| f == "publish.py");
        let plan = if publish {
            let physical = entry.canonicalize()?.with_file_name("plan.py");
            os.call_method1("fsdecode", (physical,))?
                .extract::<String>()?
        } else {
            path.clone()
        };
        policy::install_sources(
            publish,
            || formatter.install_source(&plan, "plan", host),
            || formatter.install_source(&path, "publish", host),
        )?;
        // The fixed config reader's only operation with this publication error
        // at these sites is spawning gh. The publisher preserved its OS errno.
        let (site, sites, origin) = policy::diagnostic_route(
            &self.frames,
            &self.class,
            self.message.as_bytes(),
            caught,
        );
        for site in sites {
            let (script, name, start, end, left, right) = policy::frame_source(
                host,
                |map| {
                    policy::host_frame(map.sites.get(site), |script| {
                        map.lines.get(script).map(Vec::len)
                    })
                },
                || frames::original(site),
            )
            .ok_or_else(|| PyValueError::new_err(format!("unknown release frame {site}")))?;
            formatter.append(
                policy::frame_path(script, &plan, &path),
                name,
                start,
                end,
                policy::source_columns(positions, start < end, left, right),
            )?;
        }

        if let policy::Origin::Caught(exception) = origin {
            let report = formatter
                .traceback
                .getattr("TracebackException")?
                .call_method1("from_exception", (exception.value(py),))?;
            formatter
                .stack
                .call_method1("extend", (report.getattr("stack")?,))?;
            let stack = formatter
                .traceback
                .getattr("StackSummary")?
                .call_method1("from_list", (&formatter.stack,))?;
            report.setattr("stack", stack)?;
            return write_report(py, &report, version);
        }
        let mut class = self.class.clone();
        let mut message = self.message.clone();
        let show = |(module, name, source): policy::LibraryFrame| {
            formatter.library(module, name, source).err()
        };
        let extend = |error: &PyErr| -> PyResult<()> {
            if let Some(tb) = error.traceback(py) {
                formatter.stack.call_method1(
                    "extend",
                    (formatter.traceback.call_method1("extract_tb", (tb,))?,),
                )?;
            }
            Ok(())
        };
        let decoded = |error: PyErr| -> PyResult<String> {
            let text = error.value(py).str()?.extract()?;
            extend(&error)?;
            Ok(text)
        };
        if let policy::Origin::Spawn(errno) = origin {
            let description = os.call_method1("strerror", (errno,))?;
            let error = function(py, "builtins", "OSError")?.call1((errno, description, "gh"))?;
            class = error.get_type().getattr("__name__")?.extract()?;
            message = error.str()?.extract()?;
            policy::library_trace(
                &[
                    ("subprocess", "check_output", "return run("),
                    ("subprocess", "run", "with Popen("),
                    ("subprocess", "Popen.__init__", "self._execute_child("),
                    (
                        "subprocess",
                        "Popen._execute_child",
                        "raise child_exception_type(errno_num, err_msg, err_filename)",
                    ),
                ],
                show,
            )?;
        }
        match policy::trace(
            &class,
            site,
            self.json_source.as_deref(),
            self.undecodable.as_deref(),
        ) {
            Trace::Environment => {
                let mapping = os.getattr("environ")?;
                // The reported key was just observed missing. A private empty mapping
                // of the standard type gives its original traceback without rereading a mutable environment.
                let cls = mapping.get_type();
                let item = cls.getattr("__getitem__")?;
                let fake = py.import("types")?.getattr("SimpleNamespace")?.call0()?;
                fake.setattr("_data", PyDict::new(py))?;
                fake.setattr("encodekey", mapping.getattr("encodekey")?)?;
                let key = self
                    .message
                    .strip_prefix('\'')
                    .and_then(|v| v.strip_suffix('\''))
                    .unwrap_or(&self.message);
                let err = item
                    .call1((&fake, key))
                    .expect_err("empty environment cannot contain a key");
                extend(&err)?;
            }
            Trace::Json(text) => {
                let result = py.import("json")?.call_method1("loads", (text,));
                message = policy::replay_decode(true, result, decoded, PyValueError::new_err)?;
            }
            Trace::Unicode(bytes) => {
                for (module, name, source) in
                    policy::path_frames(version, true).into_iter().flatten()
                {
                    formatter.library(module, name, source)?;
                }
                let io = py.import("io")?;
                let source = io.call_method1("BytesIO", (pyo3::types::PyBytes::new(py, bytes),))?;
                let stream = io.call_method1("TextIOWrapper", (source, "utf-8"))?;
                message = policy::replay_decode(
                    false,
                    stream.call_method0("read"),
                    decoded,
                    PyValueError::new_err,
                )?;
            }
            Trace::ReadEvent => {
                for (module, name, source) in
                    policy::path_frames(version, false).into_iter().flatten()
                {
                    formatter.library(module, name, source)?;
                }
            }
            Trace::Child => {
                message = policy::child_message(message, self.child.as_ref(), |status, argv| {
                    function(py, "subprocess", "CalledProcessError")?
                        .call1((status, argv))?
                        .str()?
                        .extract()
                })?;
                policy::library_trace(
                    &[
                        ("subprocess", "check_output", "return run("),
                        ("subprocess", "run", "raise CalledProcessError("),
                    ],
                    show,
                )?;
            }
            Trace::Http => {
                policy::library_trace(
                    &[
                        ("urllib.request", "urlopen", "return opener.open("),
                        ("urllib.request", "OpenerDirector.open", "response = meth("),
                        (
                            "urllib.request",
                            "HTTPErrorProcessor.http_response",
                            "response = self.parent.error(",
                        ),
                        (
                            "urllib.request",
                            "OpenerDirector.error",
                            "return self._call_chain(",
                        ),
                        (
                            "urllib.request",
                            "OpenerDirector._call_chain",
                            "result = func(",
                        ),
                        (
                            "urllib.request",
                            "HTTPDefaultErrorHandler.http_error_default",
                            "raise HTTPError(",
                        ),
                    ],
                    show,
                )?;
            }
            Trace::Plain => {}
        }
        let cls = py.import("builtins")?.getattr("Exception")?;
        let error = cls.call1((&message,))?;
        let report =
            formatter
                .traceback
                .getattr("TracebackException")?
                .call1((&cls, error, py.None()))?;
        let stack = formatter
            .traceback
            .getattr("StackSummary")?
            .call_method1("from_list", (&formatter.stack,))?;
        report.setattr("stack", stack)?;
        let (module, name) = class
            .rsplit_once('.')
            .unwrap_or(("builtins", class.as_str()));
        let exception = function(py, module, name)?;
        if policy::modern_traceback(version) {
            report.setattr("exc_type_qualname", name)?;
            report.setattr("exc_type_module", module)?;
        } else {
            report.setattr("exc_type", exception)?;
        }
        write_report(py, &report, version)
    }
}

// verus-boundary 983ddb0251484efbf2f11322dc0cd44eb7b09cb9137ef9e3210d82fc553f7705 Write interpreter-formatted lines to stderr using its available color API.
fn write_report(py: Python<'_>, report: &Bound<'_, PyAny>, version: usize) -> PyResult<()> {
    let kwargs = PyDict::new(py);
    let stderr = py.import("sys")?.getattr("stderr")?;
    if policy::modern_traceback(version) {
        let args = PyDict::new(py);
        args.set_item("file", &stderr)?;
        let color = py
            .import("_colorize")?
            .getattr("can_colorize")?
            .call((), Some(&args))?;
        kwargs.set_item("colorize", color)?;
    }
    stderr.call_method1(
        "writelines",
        (report.call_method("format", (), Some(&kwargs))?,),
    )?;
    Ok(())
}

// verus-boundary eef9dc9aa82ac8cbe7641f4cea57e35912bea34acbad0e159449b163408730b1 Supply the Unix status, receipt length and interpreter callback to complete_child.
#[pyfunction(signature=(command, entry, sources=None))]
fn run(py: Python<'_>, command: &str, entry: PathBuf, sources: Option<PathBuf>) -> PyResult<i32> {
    let file = tempfile::NamedTempFile::new()?;
    let status = Command::new("chrono-host-release")
        .args([command, "--copier-diagnostic"])
        .arg(file.path())
        .status()?;
    use std::os::unix::process::ExitStatusExt;
    policy::complete_child(
        status.code(),
        status.signal(),
        file.as_file().metadata()?.len(),
        || display_receipt(py, &entry, sources.as_deref(), file.as_file()),
    )
}

/// Format a receipt from a Host Release library call in the invoking Python interpreter.
// verus-boundary 8d7d62fd0321740e02ac9fe575831141c0bed61484d67066c8106beb6121d290 Forward an open receipt to the Python exception adapter.
pub fn display_receipt(
    py: Python<'_>,
    entry: &Path,
    sources: Option<&Path>,
    receipt: &std::fs::File,
) -> PyResult<()> {
    display_receipt_with_exception(py, entry, sources, receipt, None)
}

/// Add original source frames to an exception caught at the invoking interpreter's I/O boundary.
// verus-boundary e5e02c754f501ede79d017d60a2546c8f26771751444f4219d8bf1550254da8b Decode JSON from the producer file and translate decoder errors to PyErr.
pub fn display_receipt_with_exception(
    py: Python<'_>,
    entry: &Path,
    sources: Option<&Path>,
    receipt: &std::fs::File,
    exception: Option<(&PyErr, &[&str])>,
) -> PyResult<()> {
    let value =
        serde_json::from_reader(receipt).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
    display_value(py, entry, sources, value, exception)
}

/// Display an in-process producer's existing receipt without opening a temporary file.
// verus-boundary 9baf5d09c3fb896160d0c4779ed0ddb82e1428c0de2dc2b92688f8d9fa96542d Supply serde and file operations with Python error translation to prepare_diagnostic and display its returned pair in the interpreter.
pub fn display_value(
    py: Python<'_>,
    entry: &Path,
    sources: Option<&Path>,
    value: serde_json::Value,
    exception: Option<(&PyErr, &[&str])>,
) -> PyResult<()> {
    let (diagnostic, host) = policy::prepare_diagnostic(
        serde_json::from_value::<Diagnostic>(value)
            .map_err(|e| PyRuntimeError::new_err(e.to_string())),
        sources,
        |path| std::fs::File::open(path).map_err(PyErr::from),
        |file| {
            serde_json::from_reader::<_, HostSources>(file)
                .map_err(|e| PyValueError::new_err(e.to_string()))
        },
    )?;
    diagnostic.display(py, entry, host.as_ref(), exception)
}

// verus-boundary d8e7a1a05eeb35c6636be1b161bdc9c1d076a687aff3db77fac6d74f00390278 Register the native entry point with CPython.
#[pymodule]
fn release_diagnostics(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(run, module)?)?;
    Ok(())
}
