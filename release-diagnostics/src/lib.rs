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

// verus-boundary 76a7a8a226291d457fc000f2611418fd0ffa5aea2e21babae334588228d61357 Supply the interpreter module, dotted name segments and PyO3 getattr to attributes.
fn function<'py>(py: Python<'py>, module: &str, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let imported = py.import(module).map(Bound::into_any);
    let parts: Vec<_> = if imported.is_ok() {
        name.split('.').collect()
    } else {
        Vec::new()
    };
    policy::attributes(imported, &parts, |object, key| object.getattr(key))
}

struct Formatter<'py> {
    py: Python<'py>,
    traceback: Bound<'py, PyModule>,
    stack: Bound<'py, PyList>,
    positions: bool,
}

impl Formatter<'_> {
    // verus-boundary 87d70e455f1ae3043b4d0a81351cd42d6d57ea5cb883154e1db6a0f174495fca Populate CPython FrameSummary with presentation's coordinates and append to its stack.
    fn append(
        &self,
        path: &str,
        name: &str,
        start: usize,
        end: usize,
        columns: Option<(usize, usize)>,
    ) -> PyResult<()> {
        let kwargs = PyDict::new(self.py);
        policy::presentation(self.positions, end, columns, |key, value| {
            kwargs.set_item(key, value)
        })?;
        self.stack.append(
            self.traceback
                .getattr("FrameSummary")?
                .call((path, start, name), Some(&kwargs))?,
        )
    }

    // verus-boundary e8d40659c80fb67b8d3bd1b1e3020d93613ea6182b1974daa151b365f166f57e Supply PyO3 source lines and iterate CPython instructions with find_map until instruction_range reports a match or an error.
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
        let range = if self.positions {
            // The executing interpreter determines the standard library's spans.
            let raise = starts.starts_with("raise ");
            self.py
                .import("dis")?
                .call_method1("get_instructions", (&func,))?
                .try_iter()?
                .find_map(|item| {
                    let instruction = item.and_then(|item| {
                        let op = item.getattr("opname")?.extract::<String>()?;
                        Ok((item, op == "RAISE_VARARGS", op.starts_with("CALL")))
                    });
                    policy::instruction_range(
                        line,
                        raise,
                        instruction,
                        |item| {
                            let pos = item.getattr("positions")?;
                            let at = pos.getattr("lineno")?.extract()?;
                            Ok((pos, at))
                        },
                        |pos| {
                            Ok(policy::frame_range(
                                line,
                                pos.getattr("end_lineno")?.extract()?,
                                pos.getattr("col_offset")?.extract()?,
                                pos.getattr("end_col_offset")?.extract()?,
                            ))
                        },
                    )
                })
                .transpose()?
        } else {
            None
        };
        let (end, columns) = range.unwrap_or((line, None));
        self.append(
            &path,
            &code.getattr("co_name")?.extract::<String>()?,
            line,
            end,
            columns,
        )
    }

    // verus-boundary b6d2f7bc73bb70e921721da5d53934cad246969c11bceff2146e475d94dc35ed Install CPython linecache entries from the host map or the one-based source text checked by excerpt_lines.
    fn install_source(&self, path: &str, script: &str, host: Option<&HostSources>) -> PyResult<()> {
        let text = policy::frame_source(
            host,
            |map| {
                map.lines
                    .get(script)
                    .map(|lines| lines.iter().map(|line| format!("{line}\n")).collect())
            },
            || policy::excerpt_lines(frames::excerpts(script)),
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
    // verus-boundary fe765020381b8f9e59f3adf5a2a59e3cdb9038d4de9b5b8057b6cbc9264cdc79 Supply CPython lookups, decoder results, subprocess rendering and traceback frames to the verified source, message and first-error policies.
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

        let install_stack = |report: &Bound<'_, PyAny>| -> PyResult<()> {
            let stack = formatter
                .traceback
                .getattr("StackSummary")?
                .call_method1("from_list", (&formatter.stack,))?;
            report.setattr("stack", stack)
        };
        if let policy::Origin::Caught(exception) = origin {
            let report = formatter
                .traceback
                .getattr("TracebackException")?
                .call_method1("from_exception", (exception.value(py),))?;
            formatter
                .stack
                .call_method1("extend", (report.getattr("stack")?,))?;
            install_stack(&report)?;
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
        let path_trace = |decoding| {
            policy::path_frames(version, decoding)
                .into_iter()
                .flatten()
                .try_for_each(|(module, name, source)| formatter.library(module, name, source))
        };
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
                path_trace(true)?;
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
            Trace::ReadEvent => path_trace(false)?,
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
        install_stack(&report)?;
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

// verus-boundary 0c735ee898604d2d3dfd06b95264bc86b736dbefed9d0d3f9474655e0cdef04b Supply Python color detection and stderr formatting to write_traceback.
fn write_report(py: Python<'_>, report: &Bound<'_, PyAny>, version: usize) -> PyResult<()> {
    let kwargs = PyDict::new(py);
    let stderr = py.import("sys")?.getattr("stderr")?;
    policy::write_traceback(
        version,
        || {
            let args = PyDict::new(py);
            args.set_item("file", &stderr)?;
            let color = py
                .import("_colorize")?
                .getattr("can_colorize")?
                .call((), Some(&args))?;
            kwargs.set_item("colorize", color)
        },
        || {
            stderr.call_method1(
                "writelines",
                (report.call_method("format", (), Some(&kwargs))?,),
            )?;
            Ok(())
        },
    )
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
