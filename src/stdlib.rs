use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

use crate::error::{SapphireError, Span};
use crate::eval::Evaluator;
use crate::value::{Env, NativeFn, Value};

pub fn register_globals(env: &Env) {
    let globals: &[(&str, Option<usize>, fn(&mut Evaluator, Vec<Value>, Span) -> Result<Value, SapphireError>)] = &[
        ("puts", None, native_puts),
        ("say", None, native_puts),
        ("print", None, native_print),
        ("ask", None, native_ask),
        ("len", Some(1), native_len),
        ("type_of", Some(1), native_type_of),
        ("range", Some(2), native_range),
        ("assert", None, native_assert),
        ("clock", Some(0), native_clock),
        ("str", Some(1), native_str),
        ("int", Some(1), native_int),
        ("float", Some(1), native_float),
        ("Ok", Some(1), |_, mut args, _| Ok(Value::ok(args.remove(0)))),
        ("Err", Some(1), |_, mut args, _| Ok(Value::err(args.remove(0)))),
        ("Some", Some(1), |_, mut args, _| Ok(Value::some(args.remove(0)))),
    ];

    for (name, arity, func) in globals {
        env.define(
            (*name).to_string(),
            Value::NativeFunction(NativeFn {
                name: (*name).to_string(),
                arity: *arity,
                func: *func,
            }),
            false,
            None,
        );
    }

    env.define("None".to_string(), Value::none(), false, None);
}

fn native_puts(ev: &mut Evaluator, args: Vec<Value>, _span: Span) -> Result<Value, SapphireError> {
    let line = args
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    ev.write_out(&format!("{}\n", line));
    Ok(Value::Nil)
}

fn native_print(ev: &mut Evaluator, args: Vec<Value>, _span: Span) -> Result<Value, SapphireError> {
    let text = args
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    ev.write_out(&text);
    Ok(Value::Nil)
}

fn native_ask(ev: &mut Evaluator, args: Vec<Value>, span: Span) -> Result<Value, SapphireError> {
    if args.len() > 1 {
        return Err(SapphireError::runtime(
            format!("'ask' recibe 0 o 1 argumento (el mensaje), pero recibió {}", args.len()),
            span,
        ));
    }
    if let Some(prompt) = args.first() {
        ev.write_out(&prompt.to_string());
        let _ = io::stdout().flush();
    }
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|e| SapphireError::runtime(format!("no se pudo leer la entrada: {}", e), span))?;
    Ok(Value::String(input.trim_end_matches(&['\r', '\n'][..]).to_string()))
}

fn native_len(_ev: &mut Evaluator, args: Vec<Value>, span: Span) -> Result<Value, SapphireError> {
    match &args[0] {
        Value::String(s) => Ok(Value::Int(s.chars().count() as i64)),
        Value::Array(a) => Ok(Value::Int(a.borrow().len() as i64)),
        Value::Map(m) => Ok(Value::Int(m.borrow().len() as i64)),
        Value::Range {
            start,
            end,
            inclusive,
        } => Ok(Value::Int(Value::range_items(*start, *end, *inclusive).len() as i64)),
        other => Err(SapphireError::type_err(
            format!("'len' no funciona con tipo '{}' (usa texto, lista, mapa o rango)", other.type_name()),
            span,
        )),
    }
}

fn native_type_of(_ev: &mut Evaluator, args: Vec<Value>, _span: Span) -> Result<Value, SapphireError> {
    Ok(Value::String(args[0].type_name().to_string()))
}

fn native_range(_ev: &mut Evaluator, args: Vec<Value>, span: Span) -> Result<Value, SapphireError> {
    match (&args[0], &args[1]) {
        (Value::Int(a), Value::Int(b)) => Ok(Value::Range {
            start: *a,
            end: *b,
            inclusive: false,
        }),
        (a, b) => Err(SapphireError::type_err(
            format!(
                "'range' necesita dos enteros, pero recibió '{}' y '{}'",
                a.type_name(),
                b.type_name()
            ),
            span,
        )),
    }
}

fn native_assert(_ev: &mut Evaluator, args: Vec<Value>, span: Span) -> Result<Value, SapphireError> {
    if args.is_empty() || args.len() > 2 {
        return Err(SapphireError::runtime(
            format!("'assert' espera 1 o 2 argumentos, pero recibió {}", args.len()),
            span,
        ));
    }
    if !args[0].is_truthy() {
        let msg = args
            .get(1)
            .map(|v| v.to_string())
            .unwrap_or_else(|| "la condición de assert fue falsa".to_string());
        return Err(SapphireError::runtime(format!("assert falló: {}", msg), span));
    }
    Ok(Value::Nil)
}

fn native_clock(ev: &mut Evaluator, _args: Vec<Value>, _span: Span) -> Result<Value, SapphireError> {
    Ok(Value::Float(ev.start_time.elapsed().as_secs_f64()))
}

fn native_str(_ev: &mut Evaluator, args: Vec<Value>, _span: Span) -> Result<Value, SapphireError> {
    Ok(Value::String(args[0].to_string()))
}

fn native_int(_ev: &mut Evaluator, args: Vec<Value>, span: Span) -> Result<Value, SapphireError> {
    match &args[0] {
        Value::Int(n) => Ok(Value::Int(*n)),
        Value::Float(f) => Ok(Value::Int(*f as i64)),
        Value::Bool(b) => Ok(Value::Int(if *b { 1 } else { 0 })),
        Value::String(s) => s.trim().parse::<i64>().map(Value::Int).map_err(|_| {
            SapphireError::runtime(
                format!("no se pudo convertir el texto '{}' a número entero", s),
                span,
            )
        }),
        other => Err(SapphireError::type_err(
            format!("no se puede convertir '{}' a Int", other.type_name()),
            span,
        )),
    }
}

fn native_float(_ev: &mut Evaluator, args: Vec<Value>, span: Span) -> Result<Value, SapphireError> {
    match &args[0] {
        Value::Float(f) => Ok(Value::Float(*f)),
        Value::Int(n) => Ok(Value::Float(*n as f64)),
        Value::String(s) => s.trim().parse::<f64>().map(Value::Float).map_err(|_| {
            SapphireError::runtime(
                format!("no se pudo convertir el texto '{}' a número decimal", s),
                span,
            )
        }),
        other => Err(SapphireError::type_err(
            format!("no se puede convertir '{}' a Float", other.type_name()),
            span,
        )),
    }
}

pub fn call_builtin_method(
    ev: &mut Evaluator,
    receiver: Value,
    method: &str,
    args: Vec<Value>,
    span: Span,
) -> Result<Value, SapphireError> {
    match receiver {
        Value::Array(arr) => call_array_method(ev, arr, method, args, span),
        Value::Range {
            start,
            end,
            inclusive,
        } => {
            let items: Vec<Value> = Value::range_items(start, end, inclusive)
                .into_iter()
                .map(Value::Int)
                .collect();
            if method == "to_array" {
                expect_arity(method, &args, 0, span)?;
                return Ok(Value::Array(Rc::new(RefCell::new(items))));
            }
            call_array_method(ev, Rc::new(RefCell::new(items)), method, args, span)
        }
        Value::Int(n) => call_int_method(ev, n, method, args, span),
        Value::Float(f) => call_float_method(f, method, args, span),
        Value::String(s) => call_string_method(s, method, args, span),
        Value::Map(m) => call_map_method(m, method, args, span),
        Value::Enum {
            enum_name,
            variant,
            payload,
        } if enum_name == "Option" || enum_name == "Result" => {
            call_option_result_method(ev, enum_name, variant, payload, method, args, span)
        }
        other => Err(SapphireError::runtime(
            format!(
                "el tipo '{}' no tiene el método '.{}()'",
                other.type_name(),
                method
            ),
            span,
        )),
    }
}

fn expect_arity(name: &str, args: &[Value], expected: usize, span: Span) -> Result<(), SapphireError> {
    if args.len() != expected {
        Err(SapphireError::runtime(
            format!(
                "el método '.{}()' esperaba {} argumento(s), pero recibió {}",
                name,
                expected,
                args.len()
            ),
            span,
        ))
    } else {
        Ok(())
    }
}

fn call_array_method(
    ev: &mut Evaluator,
    arr: Rc<RefCell<Vec<Value>>>,
    method: &str,
    args: Vec<Value>,
    span: Span,
) -> Result<Value, SapphireError> {
    match method {
        "len" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Int(arr.borrow().len() as i64))
        }
        "is_empty" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Bool(arr.borrow().is_empty()))
        }
        "push" => {
            expect_arity(method, &args, 1, span)?;
            arr.borrow_mut().push(args[0].clone());
            Ok(Value::Array(arr))
        }
        "pop" => {
            expect_arity(method, &args, 0, span)?;
            Ok(match arr.borrow_mut().pop() {
                Some(v) => Value::some(v),
                None => Value::none(),
            })
        }
        "first" => {
            expect_arity(method, &args, 0, span)?;
            Ok(match arr.borrow().first().cloned() {
                Some(v) => Value::some(v),
                None => Value::none(),
            })
        }
        "last" => {
            expect_arity(method, &args, 0, span)?;
            Ok(match arr.borrow().last().cloned() {
                Some(v) => Value::some(v),
                None => Value::none(),
            })
        }
        "reverse" => {
            expect_arity(method, &args, 0, span)?;
            let mut copy = arr.borrow().clone();
            copy.reverse();
            Ok(Value::Array(Rc::new(RefCell::new(copy))))
        }
        "contains" => {
            expect_arity(method, &args, 1, span)?;
            let found = arr.borrow().iter().any(|v| v.equals(&args[0]));
            Ok(Value::Bool(found))
        }
        "join" => {
            expect_arity(method, &args, 1, span)?;
            let sep = args[0].to_string();
            let joined = arr
                .borrow()
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(&sep);
            Ok(Value::String(joined))
        }
        "sum" => {
            expect_arity(method, &args, 0, span)?;
            let items = arr.borrow();
            let mut is_float = false;
            let mut total_i: i64 = 0;
            let mut total_f: f64 = 0.0;
            for item in items.iter() {
                match item {
                    Value::Int(n) => {
                        total_i += n;
                        total_f += *n as f64;
                    }
                    Value::Float(f) => {
                        is_float = true;
                        total_f += f;
                    }
                    other => {
                        return Err(SapphireError::type_err(
                            format!("'.sum()' solo puede sumar números, pero encontró '{}'", other.type_name()),
                            span,
                        ));
                    }
                }
            }
            if is_float {
                Ok(Value::Float(total_f))
            } else {
                Ok(Value::Int(total_i))
            }
        }
        "map" => {
            expect_arity(method, &args, 1, span)?;
            let func = args[0].clone();
            let snapshot = arr.borrow().clone();
            let mut out = Vec::with_capacity(snapshot.len());
            for item in snapshot {
                out.push(ev.call_value(func.clone(), vec![item], span)?);
            }
            Ok(Value::Array(Rc::new(RefCell::new(out))))
        }
        "filter" => {
            expect_arity(method, &args, 1, span)?;
            let func = args[0].clone();
            let snapshot = arr.borrow().clone();
            let mut out = Vec::new();
            for item in snapshot {
                if ev.call_value(func.clone(), vec![item.clone()], span)?.is_truthy() {
                    out.push(item);
                }
            }
            Ok(Value::Array(Rc::new(RefCell::new(out))))
        }
        "each" => {
            expect_arity(method, &args, 1, span)?;
            let func = args[0].clone();
            let snapshot = arr.borrow().clone();
            for item in snapshot {
                ev.call_value(func.clone(), vec![item], span)?;
            }
            Ok(Value::Array(arr))
        }
        "reduce" => {
            expect_arity(method, &args, 2, span)?;
            let mut acc = args[0].clone();
            let func = args[1].clone();
            let snapshot = arr.borrow().clone();
            for item in snapshot {
                acc = ev.call_value(func.clone(), vec![acc, item], span)?;
            }
            Ok(acc)
        }
        _ => Err(SapphireError::runtime(
            format!("Array no tiene el método '.{}()'", method),
            span,
        )),
    }
}

fn call_int_method(
    ev: &mut Evaluator,
    n: i64,
    method: &str,
    args: Vec<Value>,
    span: Span,
) -> Result<Value, SapphireError> {
    match method {
        "times" => {
            expect_arity(method, &args, 1, span)?;
            let func = args[0].clone();
            for i in 0..n {
                ev.call_value(func.clone(), vec![Value::Int(i)], span)?;
            }
            Ok(Value::Int(n))
        }
        "abs" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Int(n.abs()))
        }
        "to_str" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::String(n.to_string()))
        }
        "to_float" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Float(n as f64))
        }
        _ => Err(SapphireError::runtime(
            format!("Int no tiene el método '.{}()'", method),
            span,
        )),
    }
}

fn call_float_method(
    f: f64,
    method: &str,
    args: Vec<Value>,
    span: Span,
) -> Result<Value, SapphireError> {
    match method {
        "abs" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Float(f.abs()))
        }
        "round" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Int(f.round() as i64))
        }
        "floor" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Int(f.floor() as i64))
        }
        "ceil" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Int(f.ceil() as i64))
        }
        "to_int" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Int(f as i64))
        }
        "to_str" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::String(Value::Float(f).to_string()))
        }
        _ => Err(SapphireError::runtime(
            format!("Float no tiene el método '.{}()'", method),
            span,
        )),
    }
}

fn call_string_method(
    s: String,
    method: &str,
    args: Vec<Value>,
    span: Span,
) -> Result<Value, SapphireError> {
    match method {
        "len" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Int(s.chars().count() as i64))
        }
        "upper" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::String(s.to_uppercase()))
        }
        "lower" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::String(s.to_lowercase()))
        }
        "trim" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::String(s.trim().to_string()))
        }
        "split" => {
            expect_arity(method, &args, 1, span)?;
            let sep = args[0].to_string();
            let parts: Vec<Value> = s
                .split(&sep)
                .map(|p| Value::String(p.to_string()))
                .collect();
            Ok(Value::Array(Rc::new(RefCell::new(parts))))
        }
        "contains" => {
            expect_arity(method, &args, 1, span)?;
            let sub = args[0].to_string();
            Ok(Value::Bool(s.contains(&sub)))
        }
        "replace" => {
            expect_arity(method, &args, 2, span)?;
            let from = args[0].to_string();
            let to = args[1].to_string();
            Ok(Value::String(s.replace(&from, &to)))
        }
        "chars" => {
            expect_arity(method, &args, 0, span)?;
            let chars: Vec<Value> = s.chars().map(|c| Value::String(c.to_string())).collect();
            Ok(Value::Array(Rc::new(RefCell::new(chars))))
        }
        "to_int" => {
            expect_arity(method, &args, 0, span)?;
            match s.trim().parse::<i64>() {
                Ok(n) => Ok(Value::ok(Value::Int(n))),
                Err(_) => Ok(Value::err(Value::String(format!(
                    "no se pudo convertir '{}' a entero",
                    s
                )))),
            }
        }
        _ => Err(SapphireError::runtime(
            format!("String no tiene el método '.{}()'", method),
            span,
        )),
    }
}

fn call_map_method(
    map: Rc<RefCell<std::collections::BTreeMap<String, Value>>>,
    method: &str,
    args: Vec<Value>,
    span: Span,
) -> Result<Value, SapphireError> {
    match method {
        "len" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Int(map.borrow().len() as i64))
        }
        "keys" => {
            expect_arity(method, &args, 0, span)?;
            let keys: Vec<Value> = map.borrow().keys().cloned().map(Value::String).collect();
            Ok(Value::Array(Rc::new(RefCell::new(keys))))
        }
        "values" => {
            expect_arity(method, &args, 0, span)?;
            let vals: Vec<Value> = map.borrow().values().cloned().collect();
            Ok(Value::Array(Rc::new(RefCell::new(vals))))
        }
        "contains" => {
            expect_arity(method, &args, 1, span)?;
            let key = args[0].to_string();
            Ok(Value::Bool(map.borrow().contains_key(&key)))
        }
        "get" => {
            expect_arity(method, &args, 1, span)?;
            let key = args[0].to_string();
            Ok(match map.borrow().get(&key).cloned() {
                Some(v) => Value::some(v),
                None => Value::none(),
            })
        }
        "remove" => {
            expect_arity(method, &args, 1, span)?;
            let key = args[0].to_string();
            Ok(match map.borrow_mut().remove(&key) {
                Some(v) => Value::some(v),
                None => Value::none(),
            })
        }
        _ => Err(SapphireError::runtime(
            format!("Map no tiene el método '.{}()'", method),
            span,
        )),
    }
}

fn call_option_result_method(
    ev: &mut Evaluator,
    enum_name: String,
    variant: String,
    payload: Vec<Value>,
    method: &str,
    args: Vec<Value>,
    span: Span,
) -> Result<Value, SapphireError> {
    match method {
        "is_some" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Bool(enum_name == "Option" && variant == "Some"))
        }
        "is_none" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Bool(enum_name == "Option" && variant == "None"))
        }
        "is_ok" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Bool(enum_name == "Result" && variant == "Ok"))
        }
        "is_err" => {
            expect_arity(method, &args, 0, span)?;
            Ok(Value::Bool(enum_name == "Result" && variant == "Err"))
        }
        "unwrap" => {
            expect_arity(method, &args, 0, span)?;
            if variant == "Some" || variant == "Ok" {
                Ok(payload.into_iter().next().unwrap_or(Value::Nil))
            } else if variant == "Err" {
                let err_v = payload
                    .first()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "Err".to_string());
                Err(SapphireError::runtime(
                    format!("'.unwrap()' falló sobre Err({}) (Sugerencia: usa 'match' o '.unwrap_or(valor)')", err_v),
                    span,
                ))
            } else {
                Err(SapphireError::runtime(
                    "'.unwrap()' falló sobre None (Sugerencia: usa 'match' o '.unwrap_or(valor)')",
                    span,
                ))
            }
        }
        "unwrap_or" => {
            expect_arity(method, &args, 1, span)?;
            if variant == "Some" || variant == "Ok" {
                Ok(payload.into_iter().next().unwrap_or(Value::Nil))
            } else {
                Ok(args[0].clone())
            }
        }
        "map" => {
            expect_arity(method, &args, 1, span)?;
            if variant == "Some" {
                let inner = payload.into_iter().next().unwrap_or(Value::Nil);
                let mapped = ev.call_value(args[0].clone(), vec![inner], span)?;
                Ok(Value::some(mapped))
            } else if variant == "Ok" {
                let inner = payload.into_iter().next().unwrap_or(Value::Nil);
                let mapped = ev.call_value(args[0].clone(), vec![inner], span)?;
                Ok(Value::ok(mapped))
            } else {
                Ok(Value::Enum {
                    enum_name,
                    variant,
                    payload,
                })
            }
        }
        _ => Err(SapphireError::runtime(
            format!("{} no tiene el método '.{}()'", enum_name, method),
            span,
        )),
    }
}
