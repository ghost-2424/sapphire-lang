pub mod ast;
pub mod error;
pub mod eval;
pub mod lexer;
pub mod parser;
pub mod repl;
pub mod stdlib;
pub mod token;
pub mod value;

use crate::ast::Program;
use crate::error::SapphireError;
use crate::eval::Evaluator;
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::value::Value;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn parse_source(source: &str) -> Result<Program, SapphireError> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize()?;
    let mut parser = Parser::new(tokens);
    parser.parse_program()
}

pub fn run_source(source: &str) -> Result<Value, SapphireError> {
    let program = parse_source(source)?;
    let mut evaluator = Evaluator::new();
    evaluator.eval_program(&program)
}

pub fn run_source_captured(source: &str) -> Result<(Value, String), SapphireError> {
    let program = parse_source(source)?;
    let mut evaluator = Evaluator::with_captured_output();
    let value = evaluator.eval_program(&program)?;
    let output = evaluator.take_output();
    Ok((value, output))
}
