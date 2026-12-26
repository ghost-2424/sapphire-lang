use std::io::{self, Write};

use crate::eval::Evaluator;
use crate::parse_source;
use crate::value::Value;
use crate::VERSION;

pub fn start_repl() {
    println!("Sapphire v{} — REPL interactivo", VERSION);
    println!("Escribe código y pulsa Enter. Usa ':tutorial' para empezar o ':help' para ver comandos.\n");

    let mut evaluator = Evaluator::new();
    let mut buffer = String::new();
    let stdin = io::stdin();

    loop {
        if buffer.is_empty() {
            print!("sapphire> ");
        } else {
            print!("      ... ");
        }
        let _ = io::stdout().flush();

        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) => {
                println!("\n¡Hasta pronto!");
                break;
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("Error al leer entrada: {}", e);
                break;
            }
        }

        let trimmed = line.trim();
        if buffer.is_empty() {
            match trimmed {
                "" => continue,
                ":quit" | ":exit" | ":q" => {
                    println!("¡Hasta pronto!");
                    break;
                }
                ":help" | ":h" => {
                    print_help();
                    continue;
                }
                ":tutorial" | ":t" => {
                    print_tutorial();
                    continue;
                }
                ":clear" => {
                    evaluator = Evaluator::new();
                    println!("Entorno limpiado. Todas las variables fueron borradas.");
                    continue;
                }
                ":env" => {
                    let vars = evaluator.globals.list_names();
                    if vars.is_empty() {
                        println!("(no hay variables definidas todavía)");
                    } else {
                        for (name, ty, mutable) in vars {
                            let mut_tag = if mutable { "mut " } else { "" };
                            println!("  let {}{}: {}", mut_tag, name, ty);
                        }
                    }
                    continue;
                }
                _ => {}
            }
        }

        buffer.push_str(&line);

        if needs_more_input(&buffer) {
            continue;
        }

        let code = std::mem::take(&mut buffer);
        match parse_source(&code) {
            Ok(program) => match evaluator.eval_program(&program) {
                Ok(Value::Nil) => {}
                Ok(val) => println!("=> {}", val),
                Err(err) => eprint!("{}", err.format_with_source(&code, "<repl>")),
            },
            Err(err) => eprint!("{}", err.format_with_source(&code, "<repl>")),
        }
    }
}

fn needs_more_input(src: &str) -> bool {
    let mut brace: i32 = 0;
    let mut paren: i32 = 0;
    let mut bracket: i32 = 0;
    let mut in_string = false;
    let mut escape = false;

    for ch in src.chars() {
        if in_string {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => brace += 1,
            '}' => brace -= 1,
            '(' => paren += 1,
            ')' => paren -= 1,
            '[' => bracket += 1,
            ']' => bracket -= 1,
            _ => {}
        }
    }

    brace > 0 || paren > 0 || bracket > 0
}

fn print_help() {
    println!(
        "Comandos del REPL de Sapphire:
  :tutorial   Muestra 5 mini-ejemplos súper fáciles para empezar
  :help       Muestra esta ayuda
  :env        Lista las variables y funciones que creaste
  :clear      Reinicia el entorno y borra las variables
  :quit       Sale del REPL
"
    );
}

fn print_tutorial() {
    println!(
        "{}",
        "=== Mini-tutorial de Sapphire (copia y prueba cada ejemplo) ===

1) Imprimir texto y guardar un dato:
   let nombre = \"Janiel\"
   say(\"Hola #{nombre}, ¡bienvenido a Sapphire!\")

2) Cambiar un valor (usa 'let mut'):
   let mut puntos = 10
   puntos = puntos + 5
   say(\"Puntos: #{puntos}\")

3) Repetir algo fácilmente (estilo Ruby):
   3.times(|i| say(\"Vuelta #{i + 1}\"))

4) Transformar una lista en una sola línea:
   [1, 2, 3, 4].map(|n| n * 10)

5) Crear tu propia función (sin tipos obligatorios):
   fn doble(x) { x * 2 }
   doble(21)
"
    );
}
