use std::fs;
use std::path::PathBuf;

use sapphire::error::ErrorKind;
use sapphire::lexer::Lexer;
use sapphire::token::TokenKind;
use sapphire::value::Value;
use sapphire::{parse_source, run_source, run_source_captured};

#[test]
fn test_lexer_tokens_and_interpolation() {
    let src = r#"let x = 1_000
let msg = "Hola #{name}, 2+2=#{2 + 2}"
// comentario de línea
/* comentario /* anidado */ */
1..=5"#;
    let mut lexer = Lexer::new(src);
    let tokens = lexer.tokenize().expect("lexer should succeed");
    assert!(tokens.iter().any(|t| t.kind == TokenKind::Int(1000)));
    assert!(tokens.iter().any(|t| matches!(t.kind, TokenKind::InterpString(_))));
    assert!(tokens.iter().any(|t| t.kind == TokenKind::DotDotEq));
}

#[test]
fn test_immutability_and_mutability() {
    // Reassigning immutable let must fail with line/col and friendly Spanish hint
    let bad = "let x = 10
x = 20";
    let err = run_source(bad).expect_err("should reject mutating immutable variable");
    assert_eq!(err.kind, ErrorKind::RuntimeError);
    assert_eq!(err.span.line, 2);
    assert!(err.message.contains("let mut"), "error was: {}", err.message);

    // let mut must succeed
    let ok = "let mut x = 10
x += 5
x";
    let val = run_source(ok).expect("let mut should allow reassignment");
    assert!(matches!(val, Value::Int(15)));
}

#[test]
fn test_optional_types_and_runtime_type_checking() {
    let ok = r#"
fn doble(x) { x * 2 }
fn sumar(a: Int, b: Int) -> Int { a + b }
sumar(doble(5), 7)
"#;
    let val = run_source(ok).expect("should succeed");
    assert!(matches!(val, Value::Int(17)));

    let bad = r#"
fn sumar(a: Int, b: Int) -> Int { a + b }
sumar("hola", 5)
"#;
    let err = run_source(bad).expect_err("should reject type mismatch");
    assert_eq!(err.kind, ErrorKind::TypeError);
    assert_eq!(err.span.line, 3);
}

#[test]
fn test_structs_and_impl_methods() {
    let src = r#"
struct Counter { value: Int }
impl Counter {
    fn new(v: Int) -> Counter { Counter { value: v } }
    fn add(self, n: Int) -> Counter { Counter { value: self.value + n } }
}
let c = Counter::new(10).add(5).add(7)
c.value
"#;
    let val = run_source(src).expect("structs and impl should work");
    assert!(matches!(val, Value::Int(22)));
}

#[test]
fn test_enums_match_option_result_and_try() {
    let src = r#"
enum Status { Active, Banned(String) }

fn check(st: Status) -> String {
    match st {
        Status::Active => "ok",
        Status::Banned(reason) => "banned: #{reason}",
    }
}

fn parse_and_double(s: String) -> Result<Int, String> {
    let n = s.to_int()?
    Ok(n * 2)
}

assert(check(Status::Active) == "ok")
assert(check(Status::Banned("spam")) == "banned: spam")
assert(parse_and_double("21").unwrap() == 42)
assert(parse_and_double("abc").is_err())
assert(Some(10).map(|x| x + 5).unwrap() == 15)
assert(None.unwrap_or(99) == 99)
parse_and_double("21").unwrap()
"#;
    let val = run_source(src).expect("enums, match, Result/Option, and ? should work");
    assert!(matches!(val, Value::Int(42)));
}

#[test]
fn test_closures_and_ruby_methods() {
    let src = r#"
let base = 10
let add_base = |x| x + base
let nums = [1, 2, 3, 4, 5]
let res = nums.map(add_base).filter(|n| n > 12).reduce(0, |a, b| a + b)
assert(res == 13 + 14 + 15)

let mut count = 0
4.times(|i| { count += i })
assert(count == 6)

assert("  sapphire  ".trim().upper() == "SAPPHIRE")
assert("a,b,c".split(",").reverse().join("-") == "c-b-a")
assert([1, 2, 3].contains(2))
assert([1, 2, 3].first().unwrap() == 1)
assert([1, 2, 3].last().unwrap() == 3)
assert(([1, 2, 3] |> len) == 3)
res
"#;
    let val = run_source(src).expect("closures and ruby methods should work");
    assert!(matches!(val, Value::Int(42)));
}

#[test]
fn test_say_and_interpolation_output() {
    let src = r#"
let nombre = "Janiel"
say("Hola #{nombre}!")
puts("2 + 2 = #{2 + 2}")
"#;
    let (_, out) = run_source_captured(src).expect("should capture output");
    assert_eq!(out, "Hola Janiel!
2 + 2 = 4
");
}

#[test]
fn test_error_diagnostics_line_and_column() {
    // Lex error: unterminated string
    let bad_lex = "let a = 1\nlet b = \"sin cerrar";
    let lex_err = parse_source(bad_lex).expect_err("should fail lexing");
    assert_eq!(lex_err.kind, ErrorKind::LexError);
    assert_eq!(lex_err.span.line, 2);
    let formatted = lex_err.format_with_source(bad_lex, "test.sph");
    assert!(formatted.contains("test.sph:2:"));
    assert!(formatted.contains("^"));

    // Parse error: missing closing brace
    let parse_err = parse_source("fn f() {\n  let x = 1\n").expect_err("should fail parsing");
    assert_eq!(parse_err.kind, ErrorKind::ParseError);

    // Runtime error: division by zero
    let div_err = run_source("let x = 10\nlet y = x / 0").expect_err("should fail div by zero");
    assert_eq!(div_err.kind, ErrorKind::RuntimeError);
    assert_eq!(div_err.span.line, 2);
}

#[test]
fn test_all_example_files_run_cleanly() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let examples = [
        ("principiante.sph", "¡Hola Janiel!"),
        ("hello.sph", "=== Sapphire v0.1 ==="),
        ("rpg_combat.sph", "Héroes en pie: Kai(70 HP), Rex(110 HP)"),
        ("algorithms.sph", "¡Todas las verificaciones de algoritmos pasaron!"),
    ];

    for (file, expected_snippet) in examples {
        let path = manifest_dir.join("examples").join(file);
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {}", path.display(), e));
        let (_, output) = run_source_captured(&source)
            .unwrap_or_else(|e| panic!("example {} failed:
{}", file, e.format_with_source(&source, file)));
        assert!(
            output.contains(expected_snippet),
            "example {} output did not contain {:?}.
Actual output:
{}",
            file,
            expected_snippet,
            output
        );
    }
}
