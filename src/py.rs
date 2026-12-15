//! Python capability extraction. Code is only parsed, never executed.

use crate::caps::url_host;
use crate::{Finding, Kind};
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{Expr, Stmt};
use ruff_text_size::Ranged;

/// Parse one `.py` file; `None` if it has syntax errors.
pub fn extract(path: &str, text: &str) -> Option<Vec<Finding>> {
    let parsed = ruff_python_parser::parse_module(text).ok()?;
    let mut v = V {
        path,
        text,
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
    out: Vec<Finding>,
}

/// `a.b.c` as a dotted string, if the expression is a pure name/attribute chain.
fn dotted(e: &Expr) -> Option<String> {
    match e {
        Expr::Name(n) => Some(n.id.as_str().to_string()),
        Expr::Attribute(a) => Some(format!("{}.{}", dotted(&a.value)?, a.attr.as_str())),
        _ => None,
    }
}

fn str_lit(e: &Expr) -> Option<&str> {
    match e {
        Expr::StringLiteral(s) => Some(s.value.to_str()),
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
    fn add(&mut self, kind: Kind, detail: &str, offset: usize) {
        let line = self.text.as_bytes()[..offset]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        self.out.push(Finding {
            kind,
            detail: detail.into(),
            file: self.path.into(),
            line: line as u32 + 1,
        });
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
        let name = dotted(&c.func);
        let first = c.arguments.args.first();
        let n = name.as_deref().unwrap_or("");
        match n {
            "exec" | "eval" | "compile" => self.add(Kind::DynamicCode, n, at),
            "marshal.loads" => self.add(Kind::DynamicCode, "marshal", at),
            "__import__" if first.is_none_or(|a| str_lit(a).is_none()) => {
                self.add(Kind::DynamicCode, "__import__(dynamic)", at)
            }
            "importlib.import_module" | "import_module"
                if first.is_none_or(|a| str_lit(a).is_none()) =>
            {
                self.add(Kind::DynamicCode, "import_module(dynamic)", at)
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
                if kw.arg.as_ref().is_some_and(|a| a.as_str() == "cmdclass")
                    && let Expr::Dict(d) = &kw.value
                {
                    for k in d.items.iter().filter_map(|i| i.key.as_ref()) {
                        if let Some(s) = str_lit(k) {
                            let d = format!("setup.py cmdclass: {s}");
                            self.add(Kind::InstallScript, &d, k.range().start().to_usize());
                        }
                    }
                }
            }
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
                let f = dotted(&c.func);
                if matches!(f.as_deref(), Some("os.environ.get" | "os.getenv")) {
                    let key = c.arguments.args.first().and_then(str_lit).unwrap_or("*");
                    self.add(Kind::EnvAccess, key, at);
                    for a in c.arguments.args.iter() {
                        self.visit_expr(a);
                    }
                    for k in c.arguments.keywords.iter() {
                        self.visit_expr(&k.value);
                    }
                    return;
                }
            }
            Expr::Subscript(s) if dotted(&s.value).as_deref() == Some("os.environ") => {
                self.add(Kind::EnvAccess, str_lit(&s.slice).unwrap_or("*"), at);
                self.visit_expr(&s.slice);
                return;
            }
            Expr::Attribute(_) if dotted(e).as_deref() == Some("os.environ") => {
                self.add(Kind::EnvAccess, "*", at);
                return;
            }
            _ => {}
        }
        walk_expr(self, e);
    }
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
