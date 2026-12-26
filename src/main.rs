use std::env;
use std::fs;
use std::process;

use sapphire::{parse_source, repl, run_source, VERSION};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.is_empty() {
        repl::start_repl();
        return;
    }

    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print_usage();
        }
        "-V" | "--version" | "version" => {
            println!("sapphire {}", VERSION);
        }
        "repl" => {
            repl::start_repl();
        }
        "run" => {
            let Some(path) = args.get(1) else {
                eprintln!("Error: falta indicar el archivo .sph\nUso: sapphire run <archivo.sph>");
                process::exit(1);
            };
            execute_file(path);
        }
        "check" => {
            let Some(path) = args.get(1) else {
                eprintln!("Error: falta indicar el archivo .sph\nUso: sapphire check <archivo.sph>");
                process::exit(1);
            };
            check_file(path);
        }
        path if !path.starts_with('-') => {
            execute_file(path);
        }
        unknown => {
            eprintln!("Opción desconocida: '{}'\n", unknown);
            print_usage();
            process::exit(1);
        }
    }
}

fn execute_file(path: &str) {
    let source = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error al abrir '{}': {}", path, e);
            process::exit(1);
        }
    };

    if let Err(err) = run_source(&source) {
        eprint!("{}", err.format_with_source(&source, path));
        process::exit(1);
    }
}

fn check_file(path: &str) {
    let source = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error al abrir '{}': {}", path, e);
            process::exit(1);
        }
    };

    match parse_source(&source) {
        Ok(program) => {
            println!(
                "OK: '{}' tiene sintaxis válida ({} sentencias principales).",
                path,
                program.stmts.len()
            );
        }
        Err(err) => {
            eprint!("{}", err.format_with_source(&source, path));
            process::exit(1);
        }
    }
}

fn print_usage() {
    println!(
        "Sapphire v{} — Lenguaje de programación (Rust + Ruby)

Uso:
  sapphire                      Abre el REPL interactivo
  sapphire repl                 Abre el REPL interactivo
  sapphire run <archivo.sph>    Ejecuta un archivo Sapphire
  sapphire <archivo.sph>        Atajo para ejecutar un archivo Sapphire
  sapphire check <archivo.sph>  Verifica la sintaxis sin ejecutar el archivo
  sapphire --version            Muestra la versión
  sapphire --help               Muestra esta ayuda",
        VERSION
    );
}
