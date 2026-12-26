use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::rc::Rc;

use crate::ast::{Expr, Param, TypeAnn};
use crate::error::{SapphireError, Span};

#[derive(Debug, Clone)]
pub struct Binding {
    pub value: Value,
    pub mutable: bool,
    pub type_ann: Option<TypeAnn>,
}

#[derive(Debug)]
struct EnvFrame {
    bindings: HashMap<String, Binding>,
    parent: Option<Env>,
}

#[derive(Debug, Clone)]
pub struct Env {
    frame: Rc<RefCell<EnvFrame>>,
}

impl Env {
    pub fn new() -> Self {
        Self {
            frame: Rc::new(RefCell::new(EnvFrame {
                bindings: HashMap::new(),
                parent: None,
            })),
        }
    }

    pub fn extend(parent: &Env) -> Self {
        Self {
            frame: Rc::new(RefCell::new(EnvFrame {
                bindings: HashMap::new(),
                parent: Some(parent.clone()),
            })),
        }
    }

    pub fn define(&self, name: String, value: Value, mutable: bool, type_ann: Option<TypeAnn>) {
        self.frame.borrow_mut().bindings.insert(
            name,
            Binding {
                value,
                mutable,
                type_ann,
            },
        );
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        let f = self.frame.borrow();
        if let Some(b) = f.bindings.get(name) {
            return Some(b.value.clone());
        }
        f.parent.as_ref().and_then(|p| p.get(name))
    }

    pub fn assign(&self, name: &str, value: Value, span: Span) -> Result<(), SapphireError> {
        let mut f = self.frame.borrow_mut();
        if let Some(b) = f.bindings.get_mut(name) {
            if !b.mutable {
                return Err(SapphireError::runtime(
                    format!(
                        "no puedes cambiar la variable '{}' porque es inmutable (Sugerencia: declárala como 'let mut {} = ...' si quieres modificarla)",
                        name, name
                    ),
                    span,
                ));
            }
            if let Some(ref ann) = b.type_ann {
                value.check_type(ann, span)?;
            }
            b.value = value;
            return Ok(());
        }
        if let Some(ref parent) = f.parent {
            return parent.assign(name, value, span);
        }
        Err(SapphireError::runtime(
            format!("la variable '{}' no existe todavía (Sugerencia: créala primero con 'let {} = ...')", name, name),
            span,
        ))
    }

    pub fn list_names(&self) -> Vec<(String, String, bool)> {
        let f = self.frame.borrow();
        let mut items: Vec<_> = f
            .bindings
            .iter()
            .filter(|(_, b)| !matches!(b.value, Value::NativeFunction(_)))
            .map(|(k, b)| (k.clone(), b.value.type_name().to_string(), b.mutable))
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        items
    }
}

impl Default for Env {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct FunctionVal {
    pub name: Option<String>,
    pub params: Vec<Param>,
    pub return_type: Option<TypeAnn>,
    pub body: Expr,
    pub env: Env,
}

#[derive(Clone)]
pub struct NativeFn {
    pub name: String,
    pub arity: Option<usize>,
    pub func: fn(&mut crate::eval::Evaluator, Vec<Value>, Span) -> Result<Value, SapphireError>,
}

impl fmt::Debug for NativeFn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<native fn {}>", self.name)
    }
}

#[derive(Debug, Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Nil,
    Array(Rc<RefCell<Vec<Value>>>),
    Map(Rc<RefCell<BTreeMap<String, Value>>>),
    Range {
        start: i64,
        end: i64,
        inclusive: bool,
    },
    Struct {
        type_name: String,
        fields: Rc<RefCell<BTreeMap<String, Value>>>,
    },
    Enum {
        enum_name: String,
        variant: String,
        payload: Vec<Value>,
    },
    Function(Rc<FunctionVal>),
    NativeFunction(NativeFn),
    EnumConstructor {
        enum_name: String,
        variant: String,
        expected_arity: usize,
    },
}

impl Value {
    pub fn ok(v: Value) -> Self {
        Value::Enum {
            enum_name: "Result".to_string(),
            variant: "Ok".to_string(),
            payload: vec![v],
        }
    }

    pub fn err(e: Value) -> Self {
        Value::Enum {
            enum_name: "Result".to_string(),
            variant: "Err".to_string(),
            payload: vec![e],
        }
    }

    pub fn some(v: Value) -> Self {
        Value::Enum {
            enum_name: "Option".to_string(),
            variant: "Some".to_string(),
            payload: vec![v],
        }
    }

    pub fn none() -> Self {
        Value::Enum {
            enum_name: "Option".to_string(),
            variant: "None".to_string(),
            payload: vec![],
        }
    }

    pub fn type_name(&self) -> &str {
        match self {
            Value::Int(_) => "Int",
            Value::Float(_) => "Float",
            Value::Bool(_) => "Bool",
            Value::String(_) => "String",
            Value::Nil => "Nil",
            Value::Array(_) => "Array",
            Value::Map(_) => "Map",
            Value::Range { .. } => "Range",
            Value::Struct { type_name, .. } => type_name.as_str(),
            Value::Enum { enum_name, .. } => enum_name.as_str(),
            Value::Function(_) | Value::NativeFunction(_) | Value::EnumConstructor { .. } => {
                "Function"
            }
        }
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Nil => false,
            _ => true,
        }
    }

    pub fn check_type(&self, ann: &TypeAnn, span: Span) -> Result<(), SapphireError> {
        let expected = ann.name.as_str();
        if expected == "Any" {
            return Ok(());
        }
        let actual = self.type_name();
        let ok = match expected {
            "Unit" | "Nil" => actual == "Nil",
            "Fn" | "Function" => actual == "Function",
            "Float" => actual == "Float" || actual == "Int",
            other => actual == other,
        };
        if ok {
            Ok(())
        } else {
            Err(SapphireError::type_err(
                format!("tipo incorrecto: se esperaba '{}', pero recibí '{}'", expected, actual),
                span,
            ))
        }
    }

    pub fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
            (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Nil, Value::Nil) => true,
            (
                Value::Range {
                    start: s1,
                    end: e1,
                    inclusive: i1,
                },
                Value::Range {
                    start: s2,
                    end: e2,
                    inclusive: i2,
                },
            ) => s1 == s2 && e1 == e2 && i1 == i2,
            (Value::Array(a), Value::Array(b)) => {
                let a = a.borrow();
                let b = b.borrow();
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.equals(y))
            }
            (Value::Map(a), Value::Map(b)) => {
                let a = a.borrow();
                let b = b.borrow();
                a.len() == b.len()
                    && a.iter()
                        .all(|(k, v)| b.get(k).is_some_and(|bv| v.equals(bv)))
            }
            (
                Value::Struct {
                    type_name: t1,
                    fields: f1,
                },
                Value::Struct {
                    type_name: t2,
                    fields: f2,
                },
            ) => {
                if t1 != t2 {
                    return false;
                }
                let f1 = f1.borrow();
                let f2 = f2.borrow();
                f1.len() == f2.len()
                    && f1
                        .iter()
                        .all(|(k, v)| f2.get(k).is_some_and(|v2| v.equals(v2)))
            }
            (
                Value::Enum {
                    enum_name: e1,
                    variant: v1,
                    payload: p1,
                },
                Value::Enum {
                    enum_name: e2,
                    variant: v2,
                    payload: p2,
                },
            ) => {
                e1 == e2
                    && v1 == v2
                    && p1.len() == p2.len()
                    && p1.iter().zip(p2.iter()).all(|(x, y)| x.equals(y))
            }
            _ => false,
        }
    }

    pub fn range_items(start: i64, end: i64, inclusive: bool) -> Vec<i64> {
        if inclusive {
            (start..=end).collect()
        } else {
            (start..end).collect()
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{}", n),
            Value::Float(n) => {
                if n.fract() == 0.0 {
                    write!(f, "{:.1}", n)
                } else {
                    write!(f, "{}", n)
                }
            }
            Value::Bool(b) => write!(f, "{}", b),
            Value::String(s) => write!(f, "{}", s),
            Value::Nil => write!(f, "nil"),
            Value::Array(items) => {
                let items = items.borrow();
                write!(f, "[")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    match item {
                        Value::String(s) => write!(f, "\"{}\"", s)?,
                        other => write!(f, "{}", other)?,
                    }
                }
                write!(f, "]")
            }
            Value::Map(entries) => {
                let entries = entries.borrow();
                write!(f, "{{")?;
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    match v {
                        Value::String(s) => write!(f, "\"{}\": \"{}\"", k, s)?,
                        other => write!(f, "\"{}\": {}", k, other)?,
                    }
                }
                write!(f, "}}")
            }
            Value::Range {
                start,
                end,
                inclusive,
            } => {
                if *inclusive {
                    write!(f, "{}..={}", start, end)
                } else {
                    write!(f, "{}..{}", start, end)
                }
            }
            Value::Struct { type_name, fields } => {
                let fields = fields.borrow();
                write!(f, "{} {{ ", type_name)?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    match v {
                        Value::String(s) => write!(f, "{}: \"{}\"", k, s)?,
                        other => write!(f, "{}: {}", k, other)?,
                    }
                }
                write!(f, " }}")
            }
            Value::Enum {
                enum_name,
                variant,
                payload,
            } => {
                let prefix = if enum_name == "Option" || enum_name == "Result" {
                    variant.clone()
                } else {
                    format!("{}::{}", enum_name, variant)
                };
                if payload.is_empty() {
                    write!(f, "{}", prefix)
                } else {
                    write!(f, "{}(", prefix)?;
                    for (i, v) in payload.iter().enumerate() {
                        if i > 0 {
                            write!(f, ", ")?;
                        }
                        match v {
                            Value::String(s) => write!(f, "\"{}\"", s)?,
                            other => write!(f, "{}", other)?,
                        }
                    }
                    write!(f, ")")
                }
            }
            Value::Function(func) => match &func.name {
                Some(name) => write!(f, "<fn {}>", name),
                None => write!(f, "<closure>"),
            },
            Value::NativeFunction(nf) => write!(f, "<native fn {}>", nf.name),
            Value::EnumConstructor {
                enum_name, variant, ..
            } => write!(f, "<enum {}::{}>", enum_name, variant),
        }
    }
}
