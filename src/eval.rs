use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::Instant;

use crate::ast::*;
use crate::error::{SapphireError, Span};
use crate::stdlib;
use crate::value::{Env, FunctionVal, Value};

#[derive(Debug)]
pub enum EvalSignal {
    Return(Value),
    Break(Option<Value>),
    Continue,
    Error(SapphireError),
}

impl From<SapphireError> for EvalSignal {
    fn from(e: SapphireError) -> Self {
        EvalSignal::Error(e)
    }
}

pub type EvalResult<T = Value> = Result<T, EvalSignal>;

pub struct Evaluator {
    pub globals: Env,
    pub structs: HashMap<String, Vec<(String, Option<TypeAnn>)>>,
    pub enums: HashMap<String, Vec<EnumVariantDef>>,
    pub impls: HashMap<String, HashMap<String, Rc<FunctionVal>>>,
    pub captured_output: Option<Vec<String>>,
    pub start_time: Instant,
}

impl Evaluator {
    pub fn new() -> Self {
        let globals = Env::new();
        stdlib::register_globals(&globals);
        Self {
            globals,
            structs: HashMap::new(),
            enums: HashMap::new(),
            impls: HashMap::new(),
            captured_output: None,
            start_time: Instant::now(),
        }
    }

    pub fn with_captured_output() -> Self {
        let mut ev = Self::new();
        ev.captured_output = Some(Vec::new());
        ev
    }

    pub fn take_output(&mut self) -> String {
        self.captured_output
            .as_mut()
            .map(|buf| std::mem::take(buf).join(""))
            .unwrap_or_default()
    }

    pub fn write_out(&mut self, text: &str) {
        if let Some(ref mut buf) = self.captured_output {
            buf.push(text.to_string());
        } else {
            print!("{}", text);
        }
    }

    pub fn eval_program(&mut self, program: &Program) -> Result<Value, SapphireError> {
        let env = self.globals.clone();
        let mut last = Value::Nil;
        for stmt in &program.stmts {
            match self.eval_stmt(stmt, &env) {
                Ok(v) => last = v,
                Err(EvalSignal::Error(e)) => return Err(e),
                Err(EvalSignal::Return(_)) => {
                    return Err(SapphireError::runtime(
                        "no puedes usar 'return' fuera de una función (Sugerencia: ponlo dentro de un bloque 'fn')",
                        Span::zero(),
                    ));
                }
                Err(EvalSignal::Break(_)) => {
                    return Err(SapphireError::runtime(
                        "no puedes usar 'break' fuera de un bucle (while, for o loop)",
                        Span::zero(),
                    ));
                }
                Err(EvalSignal::Continue) => {
                    return Err(SapphireError::runtime(
                        "no puedes usar 'continue' fuera de un bucle (while, for o loop)",
                        Span::zero(),
                    ));
                }
            }
        }
        Ok(last)
    }

    pub fn eval_stmt(&mut self, stmt: &Stmt, env: &Env) -> EvalResult {
        match stmt {
            Stmt::Let {
                name,
                mutable,
                type_ann,
                value,
                span,
            } => {
                let val = self.eval_expr(value, env)?;
                if let Some(ref ann) = type_ann {
                    val.check_type(ann, *span)?;
                }
                env.define(name.clone(), val, *mutable, type_ann.clone());
                Ok(Value::Nil)
            }
            Stmt::FnDef(fndef) => {
                let func = Rc::new(FunctionVal {
                    name: Some(fndef.name.clone()),
                    params: fndef.params.clone(),
                    return_type: fndef.return_type.clone(),
                    body: Expr::new(ExprKind::Block(fndef.body.clone()), fndef.span),
                    env: env.clone(),
                });
                env.define(fndef.name.clone(), Value::Function(func), false, None);
                Ok(Value::Nil)
            }
            Stmt::StructDef { name, fields, .. } => {
                self.structs.insert(name.clone(), fields.clone());
                Ok(Value::Nil)
            }
            Stmt::EnumDef { name, variants, .. } => {
                self.enums.insert(name.clone(), variants.clone());
                Ok(Value::Nil)
            }
            Stmt::ImplBlock {
                type_name, methods, ..
            } => {
                let entry = self.impls.entry(type_name.clone()).or_default();
                for m in methods {
                    let func = Rc::new(FunctionVal {
                        name: Some(format!("{}::{}", type_name, m.name)),
                        params: m.params.clone(),
                        return_type: m.return_type.clone(),
                        body: Expr::new(ExprKind::Block(m.body.clone()), m.span),
                        env: env.clone(),
                    });
                    entry.insert(m.name.clone(), func);
                }
                Ok(Value::Nil)
            }
            Stmt::Return { value, .. } => {
                let val = match value {
                    Some(expr) => self.eval_expr(expr, env)?,
                    None => Value::Nil,
                };
                Err(EvalSignal::Return(val))
            }
            Stmt::Break { value, .. } => {
                let val = match value {
                    Some(expr) => Some(self.eval_expr(expr, env)?),
                    None => None,
                };
                Err(EvalSignal::Break(val))
            }
            Stmt::Continue { .. } => Err(EvalSignal::Continue),
            Stmt::While { cond, body, .. } => {
                while self.eval_expr(cond, env)?.is_truthy() {
                    match self.eval_block(body, env) {
                        Ok(_) => {}
                        Err(EvalSignal::Continue) => continue,
                        Err(EvalSignal::Break(v)) => return Ok(v.unwrap_or(Value::Nil)),
                        Err(other) => return Err(other),
                    }
                }
                Ok(Value::Nil)
            }
            Stmt::For {
                var,
                iter,
                body,
                span,
            } => {
                let iterable = self.eval_expr(iter, env)?;
                let items: Vec<Value> = match iterable {
                    Value::Array(arr) => arr.borrow().clone(),
                    Value::Range {
                        start,
                        end,
                        inclusive,
                    } => Value::range_items(start, end, inclusive)
                        .into_iter()
                        .map(Value::Int)
                        .collect(),
                    Value::String(s) => s.chars().map(|c| Value::String(c.to_string())).collect(),
                    Value::Map(m) => m.borrow().keys().cloned().map(Value::String).collect(),
                    other => {
                        return Err(SapphireError::runtime(
                            format!(
                                "no se puede recorrer un valor de tipo '{}' con 'for' (usa una lista, rango, texto o mapa)",
                                other.type_name()
                            ),
                            *span,
                        )
                        .into());
                    }
                };
                for item in items {
                    let loop_env = Env::extend(env);
                    loop_env.define(var.clone(), item, false, None);
                    match self.eval_block(body, &loop_env) {
                        Ok(_) => {}
                        Err(EvalSignal::Continue) => continue,
                        Err(EvalSignal::Break(v)) => return Ok(v.unwrap_or(Value::Nil)),
                        Err(other) => return Err(other),
                    }
                }
                Ok(Value::Nil)
            }
            Stmt::Loop { body, .. } => loop {
                match self.eval_block(body, env) {
                    Ok(_) => {}
                    Err(EvalSignal::Continue) => continue,
                    Err(EvalSignal::Break(v)) => return Ok(v.unwrap_or(Value::Nil)),
                    Err(other) => return Err(other),
                }
            },
            Stmt::Expr { expr, has_semi, .. } => {
                let v = self.eval_expr(expr, env)?;
                if *has_semi {
                    Ok(Value::Nil)
                } else {
                    Ok(v)
                }
            }
        }
    }

    pub fn eval_block(&mut self, block: &Block, parent: &Env) -> EvalResult {
        let block_env = Env::extend(parent);
        for stmt in &block.stmts {
            self.eval_stmt(stmt, &block_env)?;
        }
        if let Some(ref tail) = block.tail {
            self.eval_expr(tail, &block_env)
        } else {
            Ok(Value::Nil)
        }
    }

    pub fn eval_expr(&mut self, expr: &Expr, env: &Env) -> EvalResult {
        match &expr.kind {
            ExprKind::Int(n) => Ok(Value::Int(*n)),
            ExprKind::Float(f) => Ok(Value::Float(*f)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Nil => Ok(Value::Nil),
            ExprKind::String(s) => Ok(Value::String(s.clone())),
            ExprKind::InterpString(parts) => {
                let mut out = String::new();
                for p in parts {
                    match p {
                        InterpPart::Literal(lit) => out.push_str(lit),
                        InterpPart::Expr(e) => {
                            let val = self.eval_expr(e, env)?;
                            out.push_str(&val.to_string());
                        }
                    }
                }
                Ok(Value::String(out))
            }
            ExprKind::Ident(name) => env.get(name).ok_or_else(|| {
                SapphireError::runtime(
                    format!(
                        "la variable '{}' no existe todavía (Sugerencia: créala primero con 'let {} = ...')",
                        name, name
                    ),
                    expr.span,
                )
                .into()
            }),
            ExprKind::Array(items) => {
                let mut vals = Vec::with_capacity(items.len());
                for item in items {
                    vals.push(self.eval_expr(item, env)?);
                }
                Ok(Value::Array(Rc::new(RefCell::new(vals))))
            }
            ExprKind::Map(entries) => {
                let mut map = BTreeMap::new();
                for (k, v) in entries {
                    let key_val = self.eval_expr(k, env)?;
                    let val = self.eval_expr(v, env)?;
                    map.insert(key_val.to_string(), val);
                }
                Ok(Value::Map(Rc::new(RefCell::new(map))))
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let s = self.eval_expr(start, env)?;
                let e = self.eval_expr(end, env)?;
                match (s, e) {
                    (Value::Int(a), Value::Int(b)) => Ok(Value::Range {
                        start: a,
                        end: b,
                        inclusive: *inclusive,
                    }),
                    (a, b) => Err(SapphireError::type_err(
                        format!(
                            "un rango necesita números enteros, pero recibí '{}' y '{}'",
                            a.type_name(),
                            b.type_name()
                        ),
                        expr.span,
                    )
                    .into()),
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                let v = self.eval_expr(inner, env)?;
                match op {
                    UnaryOp::Neg => match v {
                        Value::Int(n) => Ok(Value::Int(-n)),
                        Value::Float(f) => Ok(Value::Float(-f)),
                        other => Err(SapphireError::type_err(
                            format!("no se puede negar un valor de tipo '{}'", other.type_name()),
                            expr.span,
                        )
                        .into()),
                    },
                    UnaryOp::Not => Ok(Value::Bool(!v.is_truthy())),
                }
            }
            ExprKind::Binary { op, left, right } => {
                if *op == BinaryOp::And {
                    let l = self.eval_expr(left, env)?;
                    if !l.is_truthy() {
                        return Ok(Value::Bool(false));
                    }
                    let r = self.eval_expr(right, env)?;
                    return Ok(Value::Bool(r.is_truthy()));
                }
                if *op == BinaryOp::Or {
                    let l = self.eval_expr(left, env)?;
                    if l.is_truthy() {
                        return Ok(Value::Bool(true));
                    }
                    let r = self.eval_expr(right, env)?;
                    return Ok(Value::Bool(r.is_truthy()));
                }
                let l = self.eval_expr(left, env)?;
                let r = self.eval_expr(right, env)?;
                self.eval_binary(*op, l, r, expr.span).map_err(Into::into)
            }
            ExprKind::Assign { target, op, value } => {
                let rhs = self.eval_expr(value, env)?;
                match target {
                    AssignTarget::Ident(name) => {
                        let new_val = if *op == AssignOp::Assign {
                            rhs
                        } else {
                            let cur = env.get(name).ok_or_else(|| {
                                SapphireError::runtime(
                                    format!("la variable '{}' no existe", name),
                                    expr.span,
                                )
                            })?;
                            self.apply_compound_op(*op, cur, rhs, expr.span)?
                        };
                        env.assign(name, new_val.clone(), expr.span)?;
                        Ok(new_val)
                    }
                    AssignTarget::Field { object, field } => {
                        let obj = self.eval_expr(object, env)?;
                        match obj {
                            Value::Struct { type_name, fields } => {
                                let mut map = fields.borrow_mut();
                                if !map.contains_key(field) {
                                    return Err(SapphireError::runtime(
                                        format!(
                                            "el struct '{}' no tiene el campo '{}'",
                                            type_name, field
                                        ),
                                        expr.span,
                                    )
                                    .into());
                                }
                                let new_val = if *op == AssignOp::Assign {
                                    rhs
                                } else {
                                    let cur = map.get(field).unwrap().clone();
                                    self.apply_compound_op(*op, cur, rhs, expr.span)?
                                };
                                map.insert(field.clone(), new_val.clone());
                                Ok(new_val)
                            }
                            Value::Map(map) => {
                                let mut m = map.borrow_mut();
                                let new_val = if *op == AssignOp::Assign {
                                    rhs
                                } else {
                                    let cur = m.get(field).cloned().unwrap_or(Value::Nil);
                                    self.apply_compound_op(*op, cur, rhs, expr.span)?
                                };
                                m.insert(field.clone(), new_val.clone());
                                Ok(new_val)
                            }
                            other => Err(SapphireError::type_err(
                                format!(
                                    "no se puede asignar el campo '{}' en un valor de tipo '{}'",
                                    field,
                                    other.type_name()
                                ),
                                expr.span,
                            )
                            .into()),
                        }
                    }
                    AssignTarget::Index { object, index } => {
                        let obj = self.eval_expr(object, env)?;
                        let idx = self.eval_expr(index, env)?;
                        match obj {
                            Value::Array(arr) => {
                                let i = match idx {
                                    Value::Int(n) => n,
                                    other => {
                                        return Err(SapphireError::type_err(
                                            format!(
                                                "el índice de una lista debe ser Int, pero recibí '{}'",
                                                other.type_name()
                                            ),
                                            expr.span,
                                        )
                                        .into());
                                    }
                                };
                                let mut v = arr.borrow_mut();
                                let len = v.len() as i64;
                                let resolved = if i < 0 { len + i } else { i };
                                if resolved < 0 || resolved >= len {
                                    return Err(SapphireError::runtime(
                                        format!(
                                            "índice {} fuera de rango (la lista tiene {} elementos)",
                                            i, len
                                        ),
                                        expr.span,
                                    )
                                    .into());
                                }
                                let u = resolved as usize;
                                let new_val = if *op == AssignOp::Assign {
                                    rhs
                                } else {
                                    let cur = v[u].clone();
                                    self.apply_compound_op(*op, cur, rhs, expr.span)?
                                };
                                v[u] = new_val.clone();
                                Ok(new_val)
                            }
                            Value::Map(map) => {
                                let key = idx.to_string();
                                let mut m = map.borrow_mut();
                                let new_val = if *op == AssignOp::Assign {
                                    rhs
                                } else {
                                    let cur = m.get(&key).cloned().unwrap_or(Value::Nil);
                                    self.apply_compound_op(*op, cur, rhs, expr.span)?
                                };
                                m.insert(key, new_val.clone());
                                Ok(new_val)
                            }
                            other => Err(SapphireError::type_err(
                                format!("no se puede indexar un valor de tipo '{}'", other.type_name()),
                                expr.span,
                            )
                            .into()),
                        }
                    }
                }
            }
            ExprKind::Call { callee, args } => {
                let func = self.eval_expr(callee, env)?;
                let mut evaluated = Vec::with_capacity(args.len());
                for a in args {
                    evaluated.push(self.eval_expr(a, env)?);
                }
                self.call_value(func, evaluated, expr.span).map_err(Into::into)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
            } => {
                let recv = self.eval_expr(receiver, env)?;
                let mut evaluated = Vec::with_capacity(args.len());
                for a in args {
                    evaluated.push(self.eval_expr(a, env)?);
                }
                self.call_method(recv, method, evaluated, expr.span)
                    .map_err(Into::into)
            }
            ExprKind::FieldAccess { object, field } => {
                let obj = self.eval_expr(object, env)?;
                match obj {
                    Value::Struct { type_name, fields } => fields
                        .borrow()
                        .get(field)
                        .cloned()
                        .ok_or_else(|| {
                            SapphireError::runtime(
                                format!("el struct '{}' no tiene el campo '{}'", type_name, field),
                                expr.span,
                            )
                            .into()
                        }),
                    Value::Map(map) => Ok(map.borrow().get(field).cloned().unwrap_or(Value::Nil)),
                    other => Err(SapphireError::runtime(
                        format!(
                            "el tipo '{}' no tiene el campo '{}'",
                            other.type_name(),
                            field
                        ),
                        expr.span,
                    )
                    .into()),
                }
            }
            ExprKind::Index { object, index } => {
                let obj = self.eval_expr(object, env)?;
                let idx = self.eval_expr(index, env)?;
                match obj {
                    Value::Array(arr) => {
                        let i = match idx {
                            Value::Int(n) => n,
                            other => {
                                return Err(SapphireError::type_err(
                                    format!(
                                        "el índice de una lista debe ser Int, pero recibí '{}'",
                                        other.type_name()
                                    ),
                                    expr.span,
                                )
                                .into());
                            }
                        };
                        let v = arr.borrow();
                        let len = v.len() as i64;
                        let resolved = if i < 0 { len + i } else { i };
                        if resolved < 0 || resolved >= len {
                            return Err(SapphireError::runtime(
                                format!(
                                    "índice {} fuera de rango (la lista tiene {} elementos)",
                                    i, len
                                ),
                                expr.span,
                            )
                            .into());
                        }
                        Ok(v[resolved as usize].clone())
                    }
                    Value::Map(map) => {
                        let key = idx.to_string();
                        Ok(map.borrow().get(&key).cloned().unwrap_or(Value::Nil))
                    }
                    Value::String(s) => {
                        let i = match idx {
                            Value::Int(n) => n,
                            other => {
                                return Err(SapphireError::type_err(
                                    format!(
                                        "el índice de un texto debe ser Int, pero recibí '{}'",
                                        other.type_name()
                                    ),
                                    expr.span,
                                )
                                .into());
                            }
                        };
                        let chars: Vec<char> = s.chars().collect();
                        let len = chars.len() as i64;
                        let resolved = if i < 0 { len + i } else { i };
                        if resolved < 0 || resolved >= len {
                            return Err(SapphireError::runtime(
                                format!(
                                    "índice {} fuera de rango (el texto tiene {} caracteres)",
                                    i, len
                                ),
                                expr.span,
                            )
                            .into());
                        }
                        Ok(Value::String(chars[resolved as usize].to_string()))
                    }
                    other => Err(SapphireError::type_err(
                        format!("no se puede indexar un valor de tipo '{}'", other.type_name()),
                        expr.span,
                    )
                    .into()),
                }
            }
            ExprKind::Path { head, member } => {
                if let Some(variants) = self.enums.get(head).cloned() {
                    if let Some(vdef) = variants.iter().find(|v| &v.name == member) {
                        if vdef.fields.is_empty() {
                            return Ok(Value::Enum {
                                enum_name: head.clone(),
                                variant: member.clone(),
                                payload: vec![],
                            });
                        } else {
                            return Ok(Value::EnumConstructor {
                                enum_name: head.clone(),
                                variant: member.clone(),
                                expected_arity: vdef.fields.len(),
                            });
                        }
                    }
                    return Err(SapphireError::runtime(
                        format!("el enum '{}' no tiene la variante '{}'", head, member),
                        expr.span,
                    )
                    .into());
                }
                if head == "Option" {
                    if member == "None" {
                        return Ok(Value::none());
                    }
                    if member == "Some" {
                        return Ok(Value::EnumConstructor {
                            enum_name: "Option".to_string(),
                            variant: "Some".to_string(),
                            expected_arity: 1,
                        });
                    }
                }
                if head == "Result" {
                    if member == "Ok" {
                        return Ok(Value::EnumConstructor {
                            enum_name: "Result".to_string(),
                            variant: "Ok".to_string(),
                            expected_arity: 1,
                        });
                    }
                    if member == "Err" {
                        return Ok(Value::EnumConstructor {
                            enum_name: "Result".to_string(),
                            variant: "Err".to_string(),
                            expected_arity: 1,
                        });
                    }
                }
                if let Some(methods) = self.impls.get(head) {
                    if let Some(func) = methods.get(member) {
                        return Ok(Value::Function(func.clone()));
                    }
                }
                Err(SapphireError::runtime(
                    format!("no se encontró '{}::{}'", head, member),
                    expr.span,
                )
                .into())
            }
            ExprKind::StructInit { name, fields } => {
                let Some(def_fields) = self.structs.get(name).cloned() else {
                    return Err(SapphireError::runtime(
                        format!(
                            "el struct '{}' no está definido (créalo primero con 'struct {} {{ ... }}')",
                            name, name
                        ),
                        expr.span,
                    )
                    .into());
                };
                let mut map = BTreeMap::new();
                for (fname, fexpr) in fields {
                    let val = self.eval_expr(fexpr, env)?;
                    if let Some((_, Some(ref ann))) =
                        def_fields.iter().find(|(dfn, _)| dfn == fname)
                    {
                        val.check_type(ann, fexpr.span)?;
                    } else if !def_fields.iter().any(|(dfn, _)| dfn == fname) {
                        return Err(SapphireError::runtime(
                            format!("el struct '{}' no tiene un campo llamado '{}'", name, fname),
                            fexpr.span,
                        )
                        .into());
                    }
                    map.insert(fname.clone(), val);
                }
                for (req_field, _) in &def_fields {
                    if !map.contains_key(req_field) {
                        return Err(SapphireError::runtime(
                            format!(
                                "falta el campo '{}' al crear '{}'",
                                req_field, name
                            ),
                            expr.span,
                        )
                        .into());
                    }
                }
                Ok(Value::Struct {
                    type_name: name.clone(),
                    fields: Rc::new(RefCell::new(map)),
                })
            }
            ExprKind::Closure { params, body } => {
                let func = Rc::new(FunctionVal {
                    name: None,
                    params: params.clone(),
                    return_type: None,
                    body: (**body).clone(),
                    env: env.clone(),
                });
                Ok(Value::Function(func))
            }
            ExprKind::Block(block) => self.eval_block(block, env),
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                if self.eval_expr(cond, env)?.is_truthy() {
                    self.eval_block(then_branch, env)
                } else if let Some(else_expr) = else_branch {
                    self.eval_expr(else_expr, env)
                } else {
                    Ok(Value::Nil)
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                let val = self.eval_expr(scrutinee, env)?;
                for arm in arms {
                    let arm_env = Env::extend(env);
                    if self.match_pattern(&arm.pattern, &val, &arm_env) {
                        if let Some(ref guard) = arm.guard {
                            if !self.eval_expr(guard, &arm_env)?.is_truthy() {
                                continue;
                            }
                        }
                        return self.eval_expr(&arm.body, &arm_env);
                    }
                }
                Err(SapphireError::runtime(
                    format!(
                        "ningún brazo del 'match' coincidió con el valor '{}' (Sugerencia: añade un brazo '_ => ...' al final)",
                        val
                    ),
                    expr.span,
                )
                .into())
            }
            ExprKind::Try(inner) => {
                let val = self.eval_expr(inner, env)?;
                match val {
                    Value::Enum {
                        enum_name,
                        variant,
                        payload,
                    } if enum_name == "Result" && variant == "Ok" => {
                        Ok(payload.into_iter().next().unwrap_or(Value::Nil))
                    }
                    Value::Enum {
                        enum_name,
                        variant,
                        payload,
                    } if enum_name == "Result" && variant == "Err" => {
                        Err(EvalSignal::Return(Value::Enum {
                            enum_name,
                            variant,
                            payload,
                        }))
                    }
                    Value::Enum {
                        enum_name,
                        variant,
                        payload,
                    } if enum_name == "Option" && variant == "Some" => {
                        Ok(payload.into_iter().next().unwrap_or(Value::Nil))
                    }
                    Value::Enum {
                        enum_name,
                        variant,
                        ..
                    } if enum_name == "Option" && variant == "None" => {
                        Err(EvalSignal::Return(Value::none()))
                    }
                    other => Err(SapphireError::type_err(
                        format!(
                            "el operador '?' solo funciona con Result (Ok/Err) u Option (Some/None), pero recibí '{}'",
                            other.type_name()
                        ),
                        expr.span,
                    )
                    .into()),
                }
            }
            ExprKind::Pipe { left, right } => {
                let lhs = self.eval_expr(left, env)?;
                match &right.kind {
                    ExprKind::Call { callee, args } => {
                        let func = self.eval_expr(callee, env)?;
                        let mut all_args = Vec::with_capacity(args.len() + 1);
                        all_args.push(lhs);
                        for a in args {
                            all_args.push(self.eval_expr(a, env)?);
                        }
                        self.call_value(func, all_args, right.span)
                            .map_err(Into::into)
                    }
                    _ => {
                        let func = self.eval_expr(right, env)?;
                        self.call_value(func, vec![lhs], right.span)
                            .map_err(Into::into)
                    }
                }
            }
        }
    }

    fn match_pattern(&self, pat: &Pattern, val: &Value, env: &Env) -> bool {
        match pat {
            Pattern::Wildcard => true,
            Pattern::Int(n) => matches!(val, Value::Int(v) if v == n),
            Pattern::Float(f) => matches!(val, Value::Float(v) if (v - f).abs() < f64::EPSILON),
            Pattern::Bool(b) => matches!(val, Value::Bool(v) if v == b),
            Pattern::String(s) => matches!(val, Value::String(v) if v == s),
            Pattern::Nil => matches!(val, Value::Nil),
            Pattern::Range {
                start,
                end,
                inclusive,
            } => match val {
                Value::Int(n) => {
                    if *inclusive {
                        n >= start && n <= end
                    } else {
                        n >= start && n < end
                    }
                }
                _ => false,
            },
            Pattern::Ident(name) => {
                // If it matches a known unit enum value like None, check equality instead of binding
                if name == "None" {
                    return matches!(
                        val,
                        Value::Enum {
                            enum_name,
                            variant,
                            payload
                        } if enum_name == "Option" && variant == "None" && payload.is_empty()
                    );
                }
                env.define(name.clone(), val.clone(), false, None);
                true
            }
            Pattern::Variant {
                enum_name,
                variant,
                bindings,
            } => match val {
                Value::Enum {
                    enum_name: ve,
                    variant: vv,
                    payload,
                } => {
                    if let Some(ref expected_enum) = enum_name {
                        if expected_enum != ve {
                            return false;
                        }
                    }
                    if variant != vv || bindings.len() != payload.len() {
                        return false;
                    }
                    for (sub_pat, sub_val) in bindings.iter().zip(payload.iter()) {
                        if !self.match_pattern(sub_pat, sub_val, env) {
                            return false;
                        }
                    }
                    true
                }
                _ => false,
            },
        }
    }

    pub fn call_value(
        &mut self,
        callee: Value,
        args: Vec<Value>,
        span: Span,
    ) -> Result<Value, SapphireError> {
        match callee {
            Value::Function(func) => {
                if args.len() != func.params.len() {
                    let fname = func.name.as_deref().unwrap_or("closure");
                    return Err(SapphireError::runtime(
                        format!(
                            "'{}' esperaba {} argumento(s), pero recibió {}",
                            fname,
                            func.params.len(),
                            args.len()
                        ),
                        span,
                    ));
                }
                let call_env = Env::extend(&func.env);
                for (param, arg) in func.params.iter().zip(args.into_iter()) {
                    if let Some(ref ann) = param.type_ann {
                        arg.check_type(ann, span)?;
                    }
                    call_env.define(param.name.clone(), arg, false, param.type_ann.clone());
                }
                let result = match self.eval_expr(&func.body, &call_env) {
                    Ok(v) => v,
                    Err(EvalSignal::Return(v)) => v,
                    Err(EvalSignal::Error(e)) => return Err(e),
                    Err(EvalSignal::Break(_)) => {
                        return Err(SapphireError::runtime(
                            "no puedes usar 'break' fuera de un bucle",
                            span,
                        ));
                    }
                    Err(EvalSignal::Continue) => {
                        return Err(SapphireError::runtime(
                            "no puedes usar 'continue' fuera de un bucle",
                            span,
                        ));
                    }
                };
                if let Some(ref ret_ann) = func.return_type {
                    result.check_type(ret_ann, span)?;
                }
                Ok(result)
            }
            Value::NativeFunction(nf) => {
                if let Some(expected) = nf.arity {
                    if args.len() != expected {
                        return Err(SapphireError::runtime(
                            format!(
                                "'{}' esperaba {} argumento(s), pero recibió {}",
                                nf.name,
                                expected,
                                args.len()
                            ),
                            span,
                        ));
                    }
                }
                (nf.func)(self, args, span)
            }
            Value::EnumConstructor {
                enum_name,
                variant,
                expected_arity,
            } => {
                if args.len() != expected_arity {
                    return Err(SapphireError::runtime(
                        format!(
                            "'{}::{}' esperaba {} argumento(s), pero recibió {}",
                            enum_name,
                            variant,
                            expected_arity,
                            args.len()
                        ),
                        span,
                    ));
                }
                Ok(Value::Enum {
                    enum_name,
                    variant,
                    payload: args,
                })
            }
            other => Err(SapphireError::type_err(
                format!(
                    "no se puede llamar a un valor de tipo '{}' como si fuera una función",
                    other.type_name()
                ),
                span,
            )),
        }
    }

    pub fn call_method(
        &mut self,
        receiver: Value,
        method: &str,
        args: Vec<Value>,
        span: Span,
    ) -> Result<Value, SapphireError> {
        // 1. Check user-defined impl methods first (for structs and enums)
        let type_name = receiver.type_name().to_string();
        if let Some(func) = self
            .impls
            .get(&type_name)
            .and_then(|m| m.get(method))
            .cloned()
        {
            let mut full_args = Vec::with_capacity(args.len() + 1);
            full_args.push(receiver);
            full_args.extend(args);
            return self.call_value(Value::Function(func), full_args, span);
        }

        // 2. Built-in Ruby-style methods
        stdlib::call_builtin_method(self, receiver, method, args, span)
    }

    fn apply_compound_op(
        &self,
        op: AssignOp,
        cur: Value,
        rhs: Value,
        span: Span,
    ) -> Result<Value, SapphireError> {
        let bin = match op {
            AssignOp::AddAssign => BinaryOp::Add,
            AssignOp::SubAssign => BinaryOp::Sub,
            AssignOp::MulAssign => BinaryOp::Mul,
            AssignOp::DivAssign => BinaryOp::Div,
            AssignOp::Assign => return Ok(rhs),
        };
        self.eval_binary(bin, cur, rhs, span)
    }

    fn eval_binary(
        &self,
        op: BinaryOp,
        left: Value,
        right: Value,
        span: Span,
    ) -> Result<Value, SapphireError> {
        match op {
            BinaryOp::Eq => Ok(Value::Bool(left.equals(&right))),
            BinaryOp::Neq => Ok(Value::Bool(!left.equals(&right))),
            BinaryOp::Add => match (left, right) {
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
                (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
                (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 + b)),
                (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a + b as f64)),
                (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{}{}", a, b))),
                (Value::Array(a), Value::Array(b)) => {
                    let mut combined = a.borrow().clone();
                    combined.extend(b.borrow().clone());
                    Ok(Value::Array(Rc::new(RefCell::new(combined))))
                }
                (a, b) => Err(SapphireError::type_err(
                    format!(
                        "no se puede sumar '{}' con '{}'",
                        a.type_name(),
                        b.type_name()
                    ),
                    span,
                )),
            },
            BinaryOp::Sub => match (left, right) {
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a - b)),
                (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a - b)),
                (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 - b)),
                (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a - b as f64)),
                (a, b) => Err(SapphireError::type_err(
                    format!(
                        "no se puede restar '{}' con '{}'",
                        a.type_name(),
                        b.type_name()
                    ),
                    span,
                )),
            },
            BinaryOp::Mul => match (left, right) {
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a * b)),
                (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a * b)),
                (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 * b)),
                (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a * b as f64)),
                (Value::String(s), Value::Int(n)) if n >= 0 => Ok(Value::String(s.repeat(n as usize))),
                (a, b) => Err(SapphireError::type_err(
                    format!(
                        "no se puede multiplicar '{}' por '{}'",
                        a.type_name(),
                        b.type_name()
                    ),
                    span,
                )),
            },
            BinaryOp::Div => match (left, right) {
                (Value::Int(_), Value::Int(0)) => Err(SapphireError::runtime(
                    "división por cero no permitida",
                    span,
                )),
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a / b)),
                (Value::Float(a), Value::Float(b)) => {
                    if b == 0.0 {
                        Err(SapphireError::runtime("división por cero no permitida", span))
                    } else {
                        Ok(Value::Float(a / b))
                    }
                }
                (Value::Int(a), Value::Float(b)) => {
                    if b == 0.0 {
                        Err(SapphireError::runtime("división por cero no permitida", span))
                    } else {
                        Ok(Value::Float(a as f64 / b))
                    }
                }
                (Value::Float(a), Value::Int(b)) => {
                    if b == 0 {
                        Err(SapphireError::runtime("división por cero no permitida", span))
                    } else {
                        Ok(Value::Float(a / b as f64))
                    }
                }
                (a, b) => Err(SapphireError::type_err(
                    format!(
                        "no se puede dividir '{}' entre '{}'",
                        a.type_name(),
                        b.type_name()
                    ),
                    span,
                )),
            },
            BinaryOp::Rem => match (left, right) {
                (Value::Int(_), Value::Int(0)) => Err(SapphireError::runtime(
                    "módulo por cero no permitido",
                    span,
                )),
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a % b)),
                (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a % b)),
                (a, b) => Err(SapphireError::type_err(
                    format!(
                        "no se puede calcular '%' entre '{}' y '{}'",
                        a.type_name(),
                        b.type_name()
                    ),
                    span,
                )),
            },
            BinaryOp::Lt | BinaryOp::LtEq | BinaryOp::Gt | BinaryOp::GtEq => {
                let cmp = match (&left, &right) {
                    (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
                    (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
                    (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
                    (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
                    (Value::String(a), Value::String(b)) => a.partial_cmp(b),
                    _ => {
                        return Err(SapphireError::type_err(
                            format!(
                                "no se puede comparar '{}' con '{}'",
                                left.type_name(),
                                right.type_name()
                            ),
                            span,
                        ));
                    }
                };
                let Some(ord) = cmp else {
                    return Ok(Value::Bool(false));
                };
                let res = match op {
                    BinaryOp::Lt => ord.is_lt(),
                    BinaryOp::LtEq => ord.is_le(),
                    BinaryOp::Gt => ord.is_gt(),
                    BinaryOp::GtEq => ord.is_ge(),
                    _ => unreachable!(),
                };
                Ok(Value::Bool(res))
            }
            BinaryOp::And | BinaryOp::Or => unreachable!(),
        }
    }
}

impl Default for Evaluator {
    fn default() -> Self {
        Self::new()
    }
}
