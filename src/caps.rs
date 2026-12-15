//! Static capability extraction from a package's files. Code is only parsed, never executed.

use crate::source::Files;
use crate::{Finding, Kind};
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Extract every capability finding from a package.
pub fn extract(files: &Files) -> Vec<Finding> {
    let mut out = Vec::new();
    for (path, bytes) in files {
        let text = String::from_utf8_lossy(bytes);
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
    for name in ["preinstall", "install", "postinstall"] {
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

/// Parse one JS file; `None` if it has syntax errors.
fn js(path: &str, text: &str) -> Option<Vec<Finding>> {
    let alloc = Allocator::default();
    let st = SourceType::from_path(path).unwrap_or_default();
    let ret = Parser::new(&alloc, text, st).parse();
    if ret.fatal_error || ret.diagnostics.has_errors() {
        return None;
    }
    let mut v = V {
        path,
        text,
        out: Vec::new(),
    };
    v.visit_program(&ret.program);
    Some(v.out)
}

struct V<'t> {
    path: &'t str,
    text: &'t str,
    out: Vec<Finding>,
}

impl V<'_> {
    fn add(&mut self, kind: Kind, detail: &str, offset: u32) {
        let line = self.text.as_bytes()[..offset as usize]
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

    fn host(&mut self, host: Option<String>, offset: u32) {
        if let Some(h) = host {
            self.add(Kind::Network, &format!("host:{h}"), offset);
        }
    }

    fn module(&mut self, name: &str, offset: u32) {
        let m = name.strip_prefix("node:").unwrap_or(name);
        let kind = match m {
            "http" | "https" | "net" | "dgram" | "dns" | "tls" | "http2" | "axios"
            | "node-fetch" | "got" | "request" | "undici" => Kind::Network,
            "child_process" => Kind::ProcessExec,
            "vm" => Kind::DynamicCode,
            _ => return,
        };
        self.add(kind, m, offset);
    }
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

fn is_env(object: &Expression, prop: &str) -> bool {
    prop == "env" && ident(object) == Some("process")
}

fn is_process_env(e: &Expression) -> bool {
    matches!(e, Expression::StaticMemberExpression(m)
        if m.property.name == "env" && ident(&m.object) == Some("process"))
}

impl<'a> Visit<'a> for V<'_> {
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        if let Some(m) = it.source.value.as_str() {
            self.module(m, it.span.start);
        }
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        match &it.source {
            Expression::StringLiteral(s) => {
                if let Some(m) = s.value.as_str() {
                    self.module(m, it.span.start);
                }
            }
            _ => self.add(Kind::DynamicCode, "require(dynamic)", it.span.start),
        }
        walk::walk_import_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        let start = it.span.start;
        match (ident(&it.callee), it.arguments.first()) {
            (Some("require"), Some(Argument::StringLiteral(s))) => {
                if let Some(m) = s.value.as_str() {
                    self.module(m, start)
                }
            }
            (Some("require"), _) => self.add(Kind::DynamicCode, "require(dynamic)", start),
            (Some("eval"), _) => self.add(Kind::DynamicCode, "eval", start),
            (Some("Function"), _) => self.add(Kind::DynamicCode, "Function", start),
            _ => {}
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
        if ident(&it.callee) == Some("Function") {
            self.add(Kind::DynamicCode, "Function", it.span.start);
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
        if is_env(&it.object, &it.property.name) {
            self.add(Kind::EnvAccess, "*", it.span.start);
        } else if is_process_env(&it.object) {
            self.add(Kind::EnvAccess, it.property.name.as_str(), it.span.start);
        } else {
            walk::walk_static_member_expression(self, it);
        }
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        if is_process_env(&it.object) {
            let key = match &it.expression {
                Expression::StringLiteral(s) => s.value.as_str().unwrap_or("*"),
                _ => "*",
            };
            self.add(Kind::EnvAccess, key, it.span.start);
            self.visit_expression(&it.expression);
        } else {
            walk::walk_computed_member_expression(self, it);
        }
    }
}
