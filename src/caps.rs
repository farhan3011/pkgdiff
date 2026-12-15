//! Static capability extraction from a package's files. Code is only parsed, never executed.

use crate::source::Files;
use crate::{Finding, Kind};
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Extract every capability finding from a package.
pub fn extract(files: &Files) -> Vec<Finding> {
    let mut out = Vec::new();
    // wheels and sdists legitimately ship .so/.pyd: native binaries are only a signal in npm
    let npm = files.iter().any(|(p, _)| p == "package.json");
    for (path, bytes) in files {
        let text = String::from_utf8_lossy(bytes);
        package_level(path, bytes, npm, &mut out);
        if path == "package.json" {
            install_scripts(&text, &mut out);
        } else if path == "PKG-INFO"
            || (path.ends_with(".dist-info/METADATA") && path.matches('/').count() == 1)
        {
            out.extend(crate::py::metadata_deps(path, &text));
        } else if path.ends_with(".egg-info/requires.txt") && path.matches('/').count() == 1 {
            out.extend(crate::py::requires_txt_deps(path, &text));
        } else if path == "pyproject.toml" {
            out.extend(crate::py::pyproject_deps(path, &text));
            out.extend(crate::py::pyproject_entries(path, &text));
        } else if path == "setup.cfg" || path.ends_with("/entry_points.txt") {
            out.extend(crate::py::ini_entries(path, &text));
        } else if path.ends_with(".pth") {
            out.push(Finding {
                kind: Kind::InstallScript,
                detail: format!("pth: {path}"),
                file: path.clone(),
                line: 1,
            });
        } else if matches!(path.rsplit('.').next(), Some("js" | "cjs" | "mjs" | "py")) {
            let is_py = path.ends_with(".py");
            let r = catch_unwind(AssertUnwindSafe(|| {
                if is_py {
                    crate::py::extract(path, &text)
                } else {
                    js(path, &text)
                }
            }));
            match r {
                Ok(Some(f)) => out.extend(f),
                _ => {
                    eprintln!("warning: cannot parse {path}");
                    out.push(Finding {
                        kind: Kind::Unparseable,
                        detail: path.clone(),
                        file: path.clone(),
                        line: 1,
                    });
                }
            }
        }
    }
    out
}

fn install_scripts(text: &str, out: &mut Vec<Finding>) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    for section in ["dependencies", "optionalDependencies"] {
        for name in v[section].as_object().into_iter().flat_map(|m| m.keys()) {
            let line = text
                .lines()
                .position(|l| l.contains(&format!("\"{name}\"")));
            out.push(Finding {
                kind: Kind::NewDependency,
                detail: name.clone(),
                file: "package.json".into(),
                line: line.unwrap_or(0) as u32 + 1,
            });
        }
    }
    for section in ["dependencies", "optionalDependencies"] {
        for (name, spec) in v[section].as_object().into_iter().flatten() {
            if spec.as_str().is_some_and(url_spec) {
                let line = text
                    .lines()
                    .position(|l| l.contains(&format!("\"{name}\"")));
                out.push(Finding {
                    kind: Kind::UrlDependency,
                    detail: format!("{name}: {}", spec.as_str().unwrap_or("")),
                    file: "package.json".into(),
                    line: line.unwrap_or(0) as u32 + 1,
                });
            }
        }
    }
    // prepare/prepack run on git installs and local `npm install`
    for name in [
        "preinstall",
        "install",
        "postinstall",
        "prepare",
        "prepack",
        "preprepare",
        "postprepare",
    ] {
        if let Some(cmd) = v["scripts"][name].as_str() {
            let line = text
                .lines()
                .position(|l| l.contains(&format!("\"{name}\"")))
                .unwrap_or(0);
            out.push(Finding {
                kind: Kind::InstallScript,
                detail: format!("{name}: {cmd}"),
                file: "package.json".into(),
                line: line as u32 + 1,
            });
        }
    }
}

/// A dependency spec that is not a registry version: git, URL, file or `user/repo` shorthand.
fn url_spec(s: &str) -> bool {
    let s = s.trim();
    [
        "git+",
        "git:",
        "git@",
        "github:",
        "gitlab:",
        "bitbucket:",
        "gist:",
        "http:",
        "https:",
        "file:",
        "link:",
    ]
    .iter()
    .any(|p| s.starts_with(p))
        || (s.split('#').next().is_some_and(|r| {
            r.split_once('/').is_some_and(|(a, b)| {
                !a.is_empty()
                    && !b.is_empty()
                    && !r.starts_with(['@', '.', '/', '~'])
                    && r.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))
            })
        }))
}

/// Findings that depend only on a file's path or bytes.
fn package_level(path: &str, bytes: &[u8], npm: bool, out: &mut Vec<Finding>) {
    let mut add = |kind, detail: String| {
        out.push(Finding {
            kind,
            detail,
            file: path.into(),
            line: 1,
        })
    };
    let base = path.rsplit('/').next().unwrap_or(path);
    if path == "binding.gyp" && String::from_utf8_lossy(bytes).contains("actions") {
        add(Kind::InstallScript, "binding.gyp actions".into());
    }
    if path == ".npmrc" {
        add(Kind::InstallScript, "npmrc: .npmrc".into());
    }
    if matches!(path, "sitecustomize.py" | "usercustomize.py") {
        add(Kind::InstallScript, format!("{base}: {path}"));
    }
    let ext = base.rsplit_once('.').map_or("", |e| e.1);
    let magic = bytes.starts_with(b"\x7fELF")
        || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xce, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xfe, 0xed, 0xfa, 0xce])
        || bytes.starts_with(&[0xfe, 0xed, 0xfa, 0xcf])
        || (bytes.starts_with(b"MZ") && matches!(ext, "exe" | "dll" | "node"));
    if npm && (ext == "node" || magic) {
        // version digits masked: prebuilt `x-1.2.3.node` renamed per release is not new
        add(
            Kind::NativeBinary,
            path.replace(|c: char| c.is_ascii_digit(), "#"),
        );
    }
}

/// Parse one JS file; `None` if it has syntax errors.
fn js(path: &str, text: &str) -> Option<Vec<Finding>> {
    js_at(path, text, 0, None)
}

/// Max nesting of literal code strings that are analysed (`eval("eval('...')")`).
const MAX_DEPTH: u8 = 3;

/// `js` for a code string found at `depth` inside a call; its findings are reported at line `pin`.
fn js_at(path: &str, text: &str, depth: u8, pin: Option<u32>) -> Option<Vec<Finding>> {
    let alloc = Allocator::default();
    // eval'd code is a script; `cjs` also allows a top-level `return` (a Function body)
    let st = if depth > 0 {
        SourceType::cjs()
    } else {
        SourceType::from_path(path).unwrap_or_default()
    };
    let ret = Parser::new(&alloc, text, st).parse();
    if ret.fatal_error || ret.diagnostics.has_errors() {
        return None;
    }
    let mut pre = Pre::default();
    pre.visit_program(&ret.program);
    let cx = pre.finish();
    let mut v = V {
        path,
        text,
        depth,
        pin,
        cx,
        out: Vec::new(),
    };
    v.visit_program(&ret.program);
    Some(v.out)
}

const GLOBALS: [&str; 4] = ["globalThis", "global", "window", "self"];

/// File-level facts: names bound exactly once to a constant string, to `require`, or to a function.
#[derive(Default)]
struct Cx {
    consts: HashMap<String, String>,
    reqs: HashSet<String>,
    funcs: HashSet<String>,
}

fn strip<'e, 'a>(mut e: &'e Expression<'a>) -> &'e Expression<'a> {
    loop {
        match e {
            Expression::ParenthesizedExpression(p) => e = &p.expression,
            Expression::SequenceExpression(s) if !s.expressions.is_empty() => {
                e = s.expressions.last().unwrap()
            }
            _ => return e,
        }
    }
}

impl Cx {
    /// String value of literals, expression-free (or foldable) templates, `+` concatenations and
    /// identifiers bound once to a const string.
    fn fold(&self, e: &Expression) -> Option<String> {
        match strip(e) {
            Expression::StringLiteral(s) => s.value.as_str().map(String::from),
            Expression::Identifier(i) => self.consts.get(i.name.as_str()).cloned(),
            Expression::TemplateLiteral(t) => {
                let mut out = String::new();
                for (i, q) in t.quasis.iter().enumerate() {
                    out += q.value.cooked.as_ref()?.as_str()?;
                    if let Some(x) = t.expressions.get(i) {
                        out += &self.fold(x)?;
                    }
                }
                Some(out)
            }
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => {
                Some(self.fold(&b.left)? + &self.fold(&b.right)?)
            }
            _ => None,
        }
    }

    /// `obj.prop` or `obj["prop"]` (the key folded), as (object, prop).
    fn member<'e, 'a>(&self, e: &'e Expression<'a>) -> Option<(&'e Expression<'a>, String)> {
        match strip(e) {
            Expression::StaticMemberExpression(m) => {
                Some((&m.object, m.property.name.as_str().to_string()))
            }
            Expression::ComputedMemberExpression(m) => Some((&m.object, self.fold(&m.expression)?)),
            _ => None,
        }
    }

    fn is_name(&self, e: &Expression, names: &[&str]) -> bool {
        matches!(strip(e), Expression::Identifier(i) if names.contains(&i.name.as_str()))
    }

    /// `process.mainModule`, `require.main`
    fn is_main_module(&self, e: &Expression) -> bool {
        self.member(e).is_some_and(|(o, p)| {
            (p == "mainModule" && self.is_name(o, &["process"]))
                || (p == "main" && self.is_name(o, &["require"]))
        })
    }

    /// An expression that is `require` itself (alias, `module.require`, `createRequire(..)`, ...).
    fn is_require(&self, e: &Expression) -> bool {
        let e = strip(e);
        match e {
            Expression::Identifier(i) => i.name == "require" || self.reqs.contains(i.name.as_str()),
            Expression::CallExpression(c) => {
                matches!(strip(&c.callee), Expression::Identifier(i) if i.name == "createRequire")
                    || self
                        .member(&c.callee)
                        .is_some_and(|(_, p)| p == "createRequire")
            }
            _ => self.member(e).is_some_and(|(o, p)| match p.as_str() {
                "require" => {
                    self.is_name(o, &["module"])
                        || self.is_name(o, &GLOBALS)
                        || self.is_main_module(o)
                }
                "_load" => {
                    self.is_name(o, &["Module"])
                        || self.member(o).is_some_and(|(o2, p2)| {
                            p2 == "constructor" && self.is_name(o2, &["module"])
                        })
                }
                _ => false,
            }),
        }
    }

    /// `eval`/`Function` itself, however it is reached.
    fn eval_like(&self, e: &Expression) -> Option<&'static str> {
        let e = strip(e);
        if let Expression::Identifier(i) = e {
            return match i.name.as_str() {
                "eval" => Some("eval"),
                "Function" => Some("Function"),
                _ => None,
            };
        }
        let (o, p) = self.member(e)?;
        match p.as_str() {
            "eval" if self.is_name(o, &GLOBALS) => Some("eval"),
            "Function" if self.is_name(o, &GLOBALS) => Some("Function"),
            "constructor" => {
                let (o2, p2) = self.member(o)?;
                (p2 == "constructor" || (p2 == "prototype" && self.is_name(o2, &["Function"])))
                    .then_some("Function")
            }
            _ => None,
        }
    }

    /// Likely a callable (so `setTimeout(f)` is not string-eval).
    fn function_ish(&self, e: &Expression) -> bool {
        match strip(e) {
            Expression::Identifier(i) => {
                let n = i.name.to_lowercase();
                self.funcs.contains(i.name.as_str())
                    || [
                        "cb", "fn", "func", "callback", "handler", "listener", "task", "done",
                        "tick", "timer", "resolve", "reject", "next", "f",
                    ]
                    .iter()
                    .any(|k| n == *k || n.ends_with(k) && n.len() > k.len() + 2)
            }
            Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::CallExpression(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::ThisExpression(_) => true,
            _ => false,
        }
    }
}

/// Pre-pass collecting `Cx`, in source order. ponytail: scope-blind; a name declared twice
/// anywhere is dropped; upgrade to scope analysis if shadowing evasions appear.
#[derive(Default)]
struct Pre {
    cx: Cx,
    count: HashMap<String, u32>,
}

impl Pre {
    fn finish(mut self) -> Cx {
        let dup: Vec<_> = self
            .count
            .iter()
            .filter(|(_, n)| **n > 1)
            .map(|(k, _)| k.clone())
            .collect();
        for k in dup {
            self.cx.consts.remove(&k);
            self.cx.reqs.remove(&k);
            self.cx.funcs.remove(&k);
        }
        self.cx
    }
}

impl<'a> Visit<'a> for Pre {
    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &it.id {
            let name = id.name.as_str().to_string();
            *self.count.entry(name.clone()).or_default() += 1;
            if let Some(init) = &it.init {
                if let Some(s) = self.cx.fold(init) {
                    self.cx.consts.insert(name.clone(), s);
                } else if self.cx.is_require(init) {
                    self.cx.reqs.insert(name.clone());
                } else if matches!(
                    strip(init),
                    Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
                ) {
                    self.cx.funcs.insert(name);
                }
            }
        }
        walk::walk_variable_declarator(self, it);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        if let Some(id) = &it.id
            && it.is_declaration()
        {
            *self.count.entry(id.name.as_str().to_string()).or_default() += 1;
            self.cx.funcs.insert(id.name.as_str().to_string());
        }
        walk::walk_function(self, it, flags);
    }
}

struct V<'t> {
    path: &'t str,
    text: &'t str,
    depth: u8,
    pin: Option<u32>,
    cx: Cx,
    out: Vec<Finding>,
}

/// Concatenation of string literals (`"a" + "b"`, expression-free templates), else None.
/// No identifiers: `eval`'s argument must itself be written out to count as literal code.
fn lit_text(e: &Expression) -> Option<String> {
    match e {
        Expression::StringLiteral(s) => s.value.as_str().map(String::from),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
            .quasis
            .first()?
            .value
            .cooked
            .as_ref()?
            .as_str()
            .map(String::from),
        Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => {
            Some(lit_text(&b.left)? + &lit_text(&b.right)?)
        }
        _ => None,
    }
}

impl V<'_> {
    fn line(&self, offset: u32) -> u32 {
        self.pin.unwrap_or_else(|| {
            self.text.as_bytes()[..offset as usize]
                .iter()
                .filter(|&&b| b == b'\n')
                .count() as u32
                + 1
        })
    }

    fn add(&mut self, kind: Kind, detail: &str, offset: u32) {
        let line = self.line(offset);
        self.out.push(Finding {
            kind,
            detail: detail.into(),
            file: self.path.into(),
            line,
        });
    }

    /// `eval(..)` / `Function(..)`: all-literal arguments are analysed (informational); anything
    /// computed is a DynamicCode alert. `Function`'s body is its last argument, `eval`'s the first.
    /// `args` is None when an argument is a spread or the argument list is not visible.
    fn dyn_code(&mut self, name: &str, args: Option<Vec<&Expression>>, offset: u32) {
        let lits: Option<Vec<String>> =
            args.and_then(|a| a.into_iter().map(|e| lit_text(strip(e))).collect());
        let Some(lits) = lits else {
            return self.add(Kind::DynamicCode, name, offset);
        };
        self.add(Kind::DynamicCode, &format!("{name}(literal)"), offset);
        let code = if name == "Function" {
            lits.last()
        } else {
            lits.first()
        };
        if self.depth < MAX_DEPTH
            && let Some(code) = code
            && let Some(found) = js_at(self.path, code, self.depth + 1, Some(self.line(offset)))
        {
            self.out.extend(found);
        }
    }

    fn host(&mut self, host: Option<String>, offset: u32) {
        if let Some(h) = host {
            self.add(Kind::Network, &format!("host:{h}"), offset);
        }
    }

    /// Records a capability module import; false if `name` is not one.
    fn module(&mut self, name: &str, offset: u32) -> bool {
        let m = name.strip_prefix("node:").unwrap_or(name);
        let kind = match m {
            "http" | "https" | "net" | "dgram" | "dns" | "tls" | "http2" | "axios"
            | "node-fetch" | "got" | "request" | "undici" => Kind::Network,
            "child_process" | "worker_threads" => Kind::ProcessExec,
            "vm" => Kind::DynamicCode,
            _ => return false,
        };
        self.add(kind, m, offset);
        true
    }

    /// A `require`-like call whose first argument is `arg`.
    fn required(&mut self, arg: Option<&Expression>, offset: u32) {
        match arg.and_then(|a| {
            self.cx
                .fold(a)
                .map(|m| (m, matches!(strip(a), Expression::StringLiteral(_))))
        }) {
            Some((m, plain)) => {
                // a computed name that resolves to a capability is also reported as dynamic: the
                // hiding itself is a signal (tests/diff.rs `non_literal_require_is_dynamic_code`)
                if self.module(&m, offset) && !plain {
                    self.add(Kind::DynamicCode, "require(dynamic)", offset);
                }
            }
            None => self.add(Kind::DynamicCode, "require(dynamic)", offset),
        }
    }

    fn is_process_env(&self, e: &Expression) -> bool {
        self.cx
            .member(e)
            .is_some_and(|(o, p)| p == "env" && self.cx.is_name(o, &["process"]))
    }
}

fn exprs<'e, 'a>(args: &'e [Argument<'a>]) -> Option<Vec<&'e Expression<'a>>> {
    args.iter().map(|a| a.as_expression()).collect()
}

fn ident<'e>(e: &'e Expression) -> Option<&'e str> {
    match e {
        Expression::Identifier(i) => Some(i.name.as_str()),
        _ => None,
    }
}

/// `fetch(...)`, or `.get`/`.request` on an identifier named http/https.
fn is_net_call(callee: &Expression) -> bool {
    match callee {
        Expression::Identifier(i) => i.name == "fetch",
        Expression::StaticMemberExpression(m) => {
            matches!(m.property.name.as_str(), "get" | "request")
                && matches!(ident(&m.object), Some("http" | "https"))
        }
        _ => false,
    }
}

/// Hostname of an absolute `scheme://host[:port]/...` URL.
pub(crate) fn url_host(u: &str) -> Option<String> {
    let rest = u.split_once("://")?.1;
    let auth = rest.split(['/', '?', '#']).next()?;
    let host = auth.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then(|| host.to_lowercase())
}

impl<'a> Visit<'a> for V<'_> {
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        if let Some(m) = it.source.value.as_str() {
            self.module(m, it.span.start);
        }
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        match self.cx.fold(&it.source) {
            Some(m) => {
                self.module(&m, it.span.start);
            }
            None => self.add(Kind::DynamicCode, "require(dynamic)", it.span.start),
        }
        walk::walk_import_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        let start = it.span.start;
        let first = it.arguments.first().and_then(|a| a.as_expression());
        let callee = strip(&it.callee);
        if self.cx.is_require(callee) {
            self.required(first, start)
        } else if let Some(n) = self.cx.eval_like(callee) {
            self.dyn_code(n, exprs(&it.arguments), start)
        } else if let Some((o, p)) = self.cx.member(callee) {
            match (p.as_str(), first) {
                ("apply", Some(t)) if self.cx.is_name(o, &["Reflect"]) => {
                    let arr = it.arguments.get(2).and_then(|a| a.as_expression());
                    let items: Option<Vec<&Expression>> = match arr.map(strip) {
                        Some(Expression::ArrayExpression(a)) => {
                            a.elements.iter().map(|x| x.as_expression()).collect()
                        }
                        _ => None,
                    };
                    if let Some(n) = self.cx.eval_like(t) {
                        self.dyn_code(n, items, start)
                    } else if self.cx.is_require(t) {
                        self.required(items.as_ref().and_then(|v| v.first().copied()), start)
                    }
                }
                ("instantiate" | "compile", _) if self.cx.is_name(o, &["WebAssembly"]) => {
                    self.add(Kind::DynamicCode, "WebAssembly", start)
                }
                ("setTimeout" | "setInterval", Some(f)) if self.cx.is_name(o, &GLOBALS) => {
                    self.timer(p.as_str(), f, start)
                }
                _ => {}
            }
        } else if let (Some(n @ ("setTimeout" | "setInterval")), Some(f)) = (ident(callee), first) {
            self.timer(n, f, start)
        }
        if is_net_call(&it.callee) {
            match it.arguments.first() {
                Some(Argument::StringLiteral(l)) => {
                    self.host(l.value.as_str().and_then(url_host), start)
                }
                Some(Argument::ObjectExpression(o)) => {
                    for p in &o.properties {
                        if let ObjectPropertyKind::ObjectProperty(p) = p
                            && matches!(&p.key, PropertyKey::StaticIdentifier(k) if k.name == "host" || k.name == "hostname")
                            && let Expression::StringLiteral(l) = &p.value
                        {
                            self.host(l.value.as_str().map(String::from), start);
                        }
                    }
                }
                _ => {}
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
        let callee = strip(&it.callee);
        if self.cx.eval_like(callee) == Some("Function") {
            self.dyn_code("Function", exprs(&it.arguments), it.span.start);
        }
        let name = ident(callee)
            .map(String::from)
            .or_else(|| self.cx.member(callee).map(|m| m.1));
        if name.as_deref() == Some("Worker")
            && let Some(Argument::ObjectExpression(o)) = it.arguments.get(1)
            && o.properties.iter().any(|p| {
                matches!(p, ObjectPropertyKind::ObjectProperty(p)
                    if matches!(&p.key, PropertyKey::StaticIdentifier(k) if k.name == "eval")
                    && matches!(&p.value, Expression::BooleanLiteral(b) if b.value))
            })
        {
            self.add(Kind::DynamicCode, "Worker(eval)", it.span.start);
        }
        if let Some((o, p)) = self.cx.member(callee)
            && p == "Module"
            && self.cx.is_name(o, &["WebAssembly"])
        {
            self.add(Kind::DynamicCode, "WebAssembly", it.span.start);
        }
        walk::walk_new_expression(self, it);
    }

    // Any reference to these globals counts (calls, `new`, prototype hooks), not `obj.fetch`.
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if let n @ ("fetch" | "XMLHttpRequest" | "WebSocket") = it.name.as_str() {
            self.add(Kind::Network, n, it.span.start);
        }
    }

    // Keyed accesses (`process.env.X`) skip walking their object, so a `process.env`
    // reaching this visitor is a bare use (dump, spread, destructuring) -> "*".
    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if self.is_process_env(&it.object) {
            self.add(Kind::EnvAccess, it.property.name.as_str(), it.span.start);
        } else if it.property.name == "env" && self.cx.is_name(&it.object, &["process"]) {
            self.add(Kind::EnvAccess, "*", it.span.start);
        } else {
            walk::walk_static_member_expression(self, it);
        }
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        if self.is_process_env(&it.object) {
            let key = self.cx.fold(&it.expression).unwrap_or_else(|| "*".into());
            self.add(Kind::EnvAccess, &key, it.span.start);
            self.visit_expression(&it.expression);
        } else if self.cx.is_name(&it.object, &["process"])
            && self.cx.fold(&it.expression).as_deref() == Some("env")
        {
            self.add(Kind::EnvAccess, "*", it.span.start);
        } else {
            walk::walk_computed_member_expression(self, it);
        }
    }
}

impl V<'_> {
    /// `setTimeout(code-string, ..)` evals; a callable first argument does not.
    fn timer(&mut self, name: &str, first: &Expression, offset: u32) {
        if lit_text(strip(first)).is_some() {
            self.dyn_code(name, Some(vec![first]), offset);
        } else if !self.cx.function_ish(first) {
            self.add(Kind::DynamicCode, name, offset);
        }
    }
}

/// Byte spans of every string, template and regex literal in a JS or Python file; None on a parse error.
pub fn literal_spans(path: &str, text: &str) -> Option<Vec<(usize, usize)>> {
    if path.ends_with(".py") {
        return crate::py::literal_spans(text);
    }
    struct L(Vec<(usize, usize)>);
    impl<'a> Visit<'a> for L {
        fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
            self.0.push((it.span.start as usize, it.span.end as usize));
        }
        fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
            self.0.push((it.span.start as usize, it.span.end as usize));
            walk::walk_template_literal(self, it);
        }
        fn visit_reg_exp_literal(&mut self, it: &RegExpLiteral<'a>) {
            self.0.push((it.span.start as usize, it.span.end as usize));
        }
    }
    let alloc = Allocator::default();
    let st = SourceType::from_path(path).unwrap_or_default();
    let ret = Parser::new(&alloc, text, st).parse();
    if ret.fatal_error || ret.diagnostics.has_errors() {
        return None;
    }
    let mut l = L(Vec::new());
    l.visit_program(&ret.program);
    Some(l.0)
}
