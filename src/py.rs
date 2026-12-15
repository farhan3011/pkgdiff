//! Python capability extraction. Code is only parsed, never executed.

use crate::caps::url_host;
use crate::{Finding, Kind};
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{Expr, Stmt};
use ruff_text_size::Ranged;
use std::collections::HashMap;

/// Parse one `.py` file; `None` if it has syntax errors.
pub fn extract(path: &str, text: &str) -> Option<Vec<Finding>> {
    extract_at(path, text, 0, None)
}

/// Max nesting of literal code strings that are analysed.
const MAX_DEPTH: u8 = 3;

/// `extract` for a code string found at `depth` inside a call; its findings are reported at line `pin`.
fn extract_at(path: &str, text: &str, depth: u8, pin: Option<u32>) -> Option<Vec<Finding>> {
    let parsed = ruff_python_parser::parse_module(text).ok()?;
    let mut pre = Pre::default();
    for s in parsed.suite() {
        pre.visit_stmt(s);
    }
    let dup: Vec<_> = pre
        .count
        .iter()
        .filter(|(_, n)| **n > 1)
        .map(|(k, _)| k.clone())
        .collect();
    let mut cx = pre.cx;
    for k in dup {
        cx.consts.remove(&k);
    }
    let mut v = V {
        path,
        text,
        depth,
        pin,
        cx,
        out: Vec::new(),
    };
    for s in parsed.suite() {
        v.visit_stmt(s);
    }
    Some(v.out)
}

struct V<'t> {
    path: &'t str,
    text: &'t str,
    depth: u8,
    pin: Option<u32>,
    cx: Cx,
    out: Vec<Finding>,
}

/// File-level facts: import aliases and names bound once to a constant string.
#[derive(Default)]
struct Cx {
    /// local name -> dotted real path (`import os as o`, `from os import popen as p`)
    alias: HashMap<String, String>,
    /// modules imported with `*`
    star: Vec<String>,
    consts: HashMap<String, String>,
    /// names bound to a call into ctypes/cffi (`libc = ctypes.CDLL(None)`)
    native: std::collections::HashSet<String>,
}

impl Cx {
    /// A string literal, `+` concatenation, or name bound once to one.
    fn fold(&self, e: &Expr) -> Option<String> {
        match e {
            Expr::StringLiteral(s) => Some(s.value.to_str().to_string()),
            Expr::Name(n) => self.consts.get(n.id.as_str()).cloned(),
            Expr::BinOp(b) if b.op == ruff_python_ast::Operator::Add => {
                Some(self.fold(&b.left)? + &self.fold(&b.right)?)
            }
            _ => None,
        }
    }

    /// Dotted path with import aliases resolved; follows `__import__("x")`, `import_module("x")`
    /// and `getattr(base, "name")` (a `__builtins__`/`builtins` base gives the bare builtin).
    fn resolve(&self, e: &Expr) -> Option<String> {
        match e {
            Expr::Name(n) => {
                let n = n.id.as_str();
                if let Some(a) = self.alias.get(n) {
                    return Some(a.clone());
                }
                // from os import *  etc.: only the names we care about
                let star = self.star.iter().find(|m| match m.as_str() {
                    "os" => {
                        matches!(n, "system" | "popen" | "getenv" | "environ")
                            || n.starts_with("exec")
                            || n.starts_with("spawn")
                            || n.starts_with("posix_spawn")
                    }
                    "marshal" | "pickle" => matches!(n, "loads" | "load"),
                    "shelve" => n == "open",
                    _ => false,
                });
                Some(star.map_or(n.to_string(), |m| format!("{m}.{n}")))
            }
            Expr::Attribute(a) => Some(format!("{}.{}", self.resolve(&a.value)?, a.attr.as_str())),
            Expr::Call(c) => {
                let f = self.resolve(&c.func)?;
                let a0 = c.arguments.args.first();
                match f.as_str() {
                    "__import__" | "importlib.import_module" | "import_module" => self.fold(a0?),
                    "getattr" => {
                        let base = self.resolve(a0?)?;
                        let name = self.fold(c.arguments.args.get(1)?)?;
                        if matches!(base.as_str(), "__builtins__" | "builtins") {
                            Some(name)
                        } else {
                            Some(format!("{base}.{name}"))
                        }
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// Collects `Cx`. ponytail: scope-blind; a name assigned more than once anywhere is not a const.
#[derive(Default)]
struct Pre {
    cx: Cx,
    count: HashMap<String, u32>,
}

impl<'a> Visitor<'a> for Pre {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Import(i) => {
                for a in &i.names {
                    let full = a.name.as_str();
                    // `import os.path` binds `os`, which is its own name
                    if let Some(n) = &a.asname {
                        self.cx.alias.insert(n.as_str().into(), full.into());
                    }
                }
            }
            Stmt::ImportFrom(i) if i.level == 0 => {
                let m = i.module.as_ref().map_or("", |m| m.as_str());
                for a in &i.names {
                    if a.name.as_str() == "*" {
                        self.cx.star.push(m.into());
                    } else {
                        let local = a.asname.as_ref().unwrap_or(&a.name).as_str();
                        self.cx
                            .alias
                            .insert(local.into(), format!("{m}.{}", a.name.as_str()));
                    }
                }
            }
            Stmt::Assign(a) => {
                for t in &a.targets {
                    if let Expr::Name(n) = t {
                        *self.count.entry(n.id.as_str().into()).or_default() += 1;
                        if let Expr::Call(c) = &*a.value
                            && self
                                .cx
                                .resolve(&c.func)
                                .is_some_and(|f| f.starts_with("ctypes") || f.starts_with("cffi"))
                        {
                            self.cx.native.insert(n.id.as_str().into());
                        }
                        if let Some(v) = self.cx.fold(&a.value) {
                            self.cx.consts.insert(n.id.as_str().into(), v);
                        }
                    }
                }
            }
            Stmt::AugAssign(a) => {
                if let Expr::Name(n) = &*a.target {
                    *self.count.entry(n.id.as_str().into()).or_default() += 2;
                }
            }
            _ => {}
        }
        walk_stmt(self, s);
    }
}

fn str_lit(e: &Expr) -> Option<&str> {
    match e {
        Expr::StringLiteral(s) => Some(s.value.to_str()),
        _ => None,
    }
}

/// Concatenation of string literals (`"a" + "b"`), else None. No names: `exec`'s argument must
/// itself be written out to count as literal code.
fn lit_text(e: &Expr) -> Option<String> {
    match e {
        Expr::StringLiteral(s) => Some(s.value.to_str().to_string()),
        Expr::BinOp(b) if b.op == ruff_python_ast::Operator::Add => {
            Some(lit_text(&b.left)? + &lit_text(&b.right)?)
        }
        _ => None,
    }
}

/// A string literal, or the leading literal of a `"..." + x` concatenation.
fn lead_str(e: &Expr) -> Option<&str> {
    match e {
        Expr::StringLiteral(s) => Some(s.value.to_str()),
        Expr::BinOp(b) if b.op == ruff_python_ast::Operator::Add => lead_str(&b.left),
        _ => None,
    }
}

impl V<'_> {
    fn line(&self, offset: usize) -> u32 {
        self.pin.unwrap_or_else(|| {
            self.text.as_bytes()[..offset]
                .iter()
                .filter(|&&b| b == b'\n')
                .count() as u32
                + 1
        })
    }

    fn add(&mut self, kind: Kind, detail: &str, offset: usize) {
        let line = self.line(offset);
        self.out.push(Finding {
            kind,
            detail: detail.into(),
            file: self.path.into(),
            line,
        });
    }

    /// `exec`/`eval`/`compile`: all-literal arguments (keywords too) are analysed (informational);
    /// anything computed is a DynamicCode alert.
    fn dyn_code(&mut self, name: &str, c: &ruff_python_ast::ExprCall, offset: usize) {
        let a = &c.arguments;
        let all = a
            .args
            .iter()
            .chain(a.keywords.iter().map(|k| &k.value))
            .all(|e| lit_text(e).is_some());
        if !all {
            return self.add(Kind::DynamicCode, name, offset);
        }
        self.add(Kind::DynamicCode, &format!("{name}(literal)"), offset);
        if self.depth < MAX_DEPTH
            && let Some(code) = a.args.first().and_then(lit_text)
            && let Some(found) =
                extract_at(self.path, &code, self.depth + 1, Some(self.line(offset)))
        {
            self.out.extend(found);
        }
    }

    fn module(&mut self, name: &str, offset: usize) {
        let top = name.split('.').next().unwrap_or(name);
        let (kind, detail) = match top {
            "urllib" => (Kind::Network, "urllib"),
            "http" if name == "http.client" => (Kind::Network, "http"),
            "socket" | "requests" | "httpx" | "aiohttp" | "urllib3" | "ftplib" | "smtplib"
            | "websocket" | "websockets" => (Kind::Network, top),
            "subprocess" | "pty" => (Kind::ProcessExec, top),
            _ => return,
        };
        self.add(kind, detail, offset);
    }

    fn call(&mut self, c: &ruff_python_ast::ExprCall) {
        let at = c.range.start().to_usize();
        let name = self.cx.resolve(&c.func);
        let first = c.arguments.args.first();
        let n = name.as_deref().unwrap_or("");
        let lit_first = first.and_then(|a| self.cx.fold(a));
        match n {
            "exec" | "eval" | "compile" => self.dyn_code(n, c, at),
            "marshal.loads" | "marshal.load" => self.add(Kind::DynamicCode, "marshal", at),
            "pickle.loads" | "pickle.load" | "pickle.Unpickler" | "cPickle.loads"
            | "cPickle.load" => self.add(Kind::DynamicCode, "pickle", at),
            "shelve.open" => self.add(Kind::DynamicCode, "shelve", at),
            "__import__" | "importlib.import_module" | "import_module" => {
                if let Some(m) = &lit_first {
                    self.module(m, at);
                }
                // a computed name is reported as dynamic even when it folds: the hiding is a
                // signal (tests/pypi.rs `py_exec_b64_and_pth`)
                if first.is_none_or(|a| str_lit(a).is_none()) {
                    let d = if n == "__import__" {
                        "__import__(dynamic)"
                    } else {
                        "import_module(dynamic)"
                    };
                    self.add(Kind::DynamicCode, d, at)
                }
            }
            _ => {}
        }
        if let Some(a) = n.strip_prefix("os.")
            && (matches!(a, "system" | "popen")
                || a.starts_with("exec")
                || a.starts_with("spawn")
                || a.starts_with("posix_spawn"))
        {
            self.add(Kind::ProcessExec, n, at);
        }
        if let Some(lit) = first.and_then(lead_str) {
            let last = n.rsplit('.').next().unwrap_or("");
            let method = matches!(last, "get" | "post" | "put" | "request") && n.contains('.');
            if (method || matches!(last, "urlopen" | "Request"))
                && let Some(h) = url_host(lit)
            {
                self.add(Kind::Network, &format!("host:{h}"), at);
            }
        }
        if self.path == "setup.py" && (n == "setup" || n.ends_with(".setup")) {
            for kw in c.arguments.keywords.iter() {
                let arg = kw.arg.as_ref().map(|a| a.as_str());
                if arg == Some("cmdclass")
                    && let Expr::Dict(d) = &kw.value
                {
                    for k in d.items.iter().filter_map(|i| i.key.as_ref()) {
                        if let Some(s) = str_lit(k) {
                            let d = format!("setup.py cmdclass: {s}");
                            self.add(Kind::InstallScript, &d, k.range().start().to_usize());
                        }
                    }
                }
                if arg == Some("entry_points")
                    && let Expr::Dict(d) = &kw.value
                {
                    for v in d.items.iter().map(|i| &i.value) {
                        let items: Vec<&Expr> = match v {
                            Expr::List(l) => l.elts.iter().collect(),
                            Expr::Tuple(l) => l.elts.iter().collect(),
                            _ => continue,
                        };
                        for s in items.into_iter().filter_map(str_lit) {
                            let at = v.range().start().to_usize();
                            self.add(Kind::EntryPoint, &format!("entry point: {s}"), at);
                        }
                    }
                }
            }
        }
    }
}

impl V<'_> {
    /// An expression rooted in `ctypes`/`cffi` (e.g. `ctypes.CDLL(None)`).
    fn native_root(&self, e: &Expr) -> bool {
        match e {
            Expr::Call(c) => self.native_root(&c.func),
            Expr::Attribute(a) => self.native_root(&a.value),
            Expr::Name(n) => {
                self.cx.native.contains(n.id.as_str())
                    || self
                        .cx
                        .resolve(e)
                        .is_some_and(|n| n.starts_with("ctypes") || n.starts_with("cffi"))
            }
            _ => false,
        }
    }
}

impl<'a> Visitor<'a> for V<'_> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Import(i) => {
                for a in &i.names {
                    self.module(a.name.as_str(), i.range.start().to_usize());
                }
            }
            Stmt::ImportFrom(i) if i.level == 0 => {
                let m = i.module.as_ref().map_or("", |m| m.as_str());
                let at = i.range.start().to_usize();
                if m == "http" && i.names.iter().any(|a| a.name.as_str() == "client") {
                    self.add(Kind::Network, "http", at);
                } else {
                    self.module(m, at);
                }
            }
            _ => {}
        }
        walk_stmt(self, s);
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        let at = e.range().start().to_usize();
        match e {
            Expr::Call(c) => {
                self.call(c);
                let f = self.cx.resolve(&c.func);
                if matches!(f.as_deref(), Some("os.environ.get" | "os.getenv")) {
                    let key = c
                        .arguments
                        .args
                        .first()
                        .and_then(|a| self.cx.fold(a))
                        .unwrap_or_else(|| "*".into());
                    self.add(Kind::EnvAccess, &key, at);
                    for a in c.arguments.args.iter() {
                        self.visit_expr(a);
                    }
                    for k in c.arguments.keywords.iter() {
                        self.visit_expr(&k.value);
                    }
                    return;
                }
            }
            Expr::Subscript(s) if self.cx.resolve(&s.value).as_deref() == Some("os.environ") => {
                let key = self.cx.fold(&s.slice).unwrap_or_else(|| "*".into());
                self.add(Kind::EnvAccess, &key, at);
                self.visit_expr(&s.slice);
                return;
            }
            Expr::Attribute(a)
                if matches!(a.attr.as_str(), "system" | "popen" | "execv" | "execve")
                    && self.native_root(&a.value) =>
            {
                self.add(Kind::ProcessExec, "ctypes", at);
            }
            Expr::Attribute(_) | Expr::Name(_)
                if self.cx.resolve(e).as_deref() == Some("os.environ") =>
            {
                self.add(Kind::EnvAccess, "*", at);
                return;
            }
            _ => {}
        }
        walk_expr(self, e);
    }
}

/// `console_scripts`-style entries (`name = pkg.mod:func`) of setup.cfg / entry_points.txt.
pub fn ini_entries(path: &str, text: &str) -> Vec<Finding> {
    if !text.contains("entry_points")
        && !text.contains("_scripts")
        && !path.ends_with("entry_points.txt")
    {
        return Vec::new();
    }
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let (k, v) = l.split_once('=')?;
            let (k, v) = (k.trim(), v.trim());
            (!k.is_empty() && !k.contains(' ') && v.contains(':') && !v.contains(['/', ' ']))
                .then(|| entry(path, i, format!("{k} = {v}")))
        })
        .collect()
}

fn entry(path: &str, line: usize, d: String) -> Finding {
    Finding {
        kind: Kind::EntryPoint,
        detail: format!("entry point: {d}"),
        file: path.into(),
        line: line as u32 + 1,
    }
}

/// `[project.scripts]`, `[project.gui-scripts]`, `[project.entry-points.*]`, `[tool.poetry.scripts]`.
pub fn pyproject_entries(path: &str, text: &str) -> Vec<Finding> {
    let Ok(v) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let mut tables = Vec::new();
    let proj = v.get("project");
    for k in ["scripts", "gui-scripts"] {
        tables.extend(proj.and_then(|p| p.get(k)));
    }
    if let Some(t) = proj
        .and_then(|p| p.get("entry-points"))
        .and_then(|t| t.as_table())
    {
        tables.extend(t.values());
    }
    tables.extend(
        v.get("tool")
            .and_then(|t| t.get("poetry"))
            .and_then(|p| p.get("scripts")),
    );
    tables
        .into_iter()
        .filter_map(|t| t.as_table())
        .flatten()
        .filter_map(|(k, v)| {
            let d = format!("{k} = {}", v.as_str()?);
            let line = text
                .lines()
                .position(|l| l.trim_start().starts_with(k.as_str()));
            Some(entry(path, line.unwrap_or(0), d))
        })
        .collect()
}

/// PEP 503 name from a requirement string (`Foo_Bar[x]>=1; python_version<"3"` -> `foo-bar`).
fn dep_name(req: &str) -> String {
    let raw = req
        .trim()
        .split([' ', ';', '(', '[', '<', '>', '=', '!', '~', '@', ','])
        .next();
    let mut out = String::new();
    for c in raw.unwrap_or("").chars() {
        if matches!(c, '-' | '_' | '.') {
            if !out.ends_with('-') {
                out.push('-');
            }
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

fn dep(name: String, file: &str, line: usize) -> Option<Finding> {
    (!name.is_empty()).then(|| Finding {
        kind: Kind::NewDependency,
        detail: name,
        file: file.into(),
        line: line as u32 + 1,
    })
}

/// Dependencies from `Requires-Dist:` headers of a PKG-INFO / METADATA file.
pub fn metadata_deps(path: &str, text: &str) -> Vec<Finding> {
    text.lines()
        .enumerate()
        .take_while(|(_, l)| !l.is_empty())
        .filter_map(|(i, l)| {
            let req = l.strip_prefix("Requires-Dist:")?;
            // `; extra == "x"` marks an optional extra, not a runtime dependency
            let is_extra = req
                .split_once(';')
                .is_some_and(|(_, m)| m.contains("extra"));
            dep(dep_name(req), path, i).filter(|_| !is_extra)
        })
        .collect()
}

/// Dependencies from `[project].dependencies` in pyproject.toml.
pub fn pyproject_deps(path: &str, text: &str) -> Vec<Finding> {
    let Ok(v) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let Some(arr) = v
        .get("project")
        .and_then(|p| p.get("dependencies"))
        .and_then(|d| d.as_array())
    else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|r| r.as_str())
        .filter_map(|r| {
            let line = text.lines().position(|l| l.contains(r)).unwrap_or(0);
            dep(dep_name(r), path, line)
        })
        .collect()
}

/// Dependencies from an sdist's `*.egg-info/requires.txt` (legacy sdists omit `Requires-Dist`
/// from PKG-INFO). `[extra]` and `[extra:marker]` sections are optional extras and skipped;
/// `[:marker]` sections are conditional runtime dependencies.
pub fn requires_txt_deps(path: &str, text: &str) -> Vec<Finding> {
    let mut extra = false;
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate() {
        if let Some(sec) = l.strip_prefix('[') {
            extra = !sec.starts_with(':');
        } else if !l.is_empty() && !extra {
            out.extend(dep(dep_name(l), path, i));
        }
    }
    out
}

/// Byte spans of every string literal (f-strings and bytes included) in a Python file; None on a parse error.
pub fn literal_spans(text: &str) -> Option<Vec<(usize, usize)>> {
    struct L(Vec<(usize, usize)>);
    impl<'a> Visitor<'a> for L {
        fn visit_expr(&mut self, e: &'a Expr) {
            if matches!(
                e,
                Expr::StringLiteral(_) | Expr::FString(_) | Expr::BytesLiteral(_)
            ) {
                let r = e.range();
                self.0.push((r.start().to_usize(), r.end().to_usize()));
            }
            walk_expr(self, e);
        }
    }
    let parsed = ruff_python_parser::parse_module(text).ok()?;
    let mut l = L(Vec::new());
    for s in parsed.suite() {
        l.visit_stmt(s);
    }
    Some(l.0)
}
