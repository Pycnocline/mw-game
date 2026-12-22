//! 从固定写法的 Luau 读回程序。只认语法，不运行；别的写法一律报出所在行。

use crate::token::{lex, Tok, Tokens};
use crate::{validate, Error, If, Move, Parsed, Program, Stmt, Test, Trigger, MAX_DEPTH};
use mw_filter::Rule;

const NOT_FIXED: &str = "这里不是能转回卡片和句式的固定写法";

fn string(t: &mut Tokens) -> Result<String, Error> {
    match t.peek() {
        Some(Tok::Str(s)) => {
            let s = s.clone();
            t.next();
            Ok(s)
        }
        _ => Err(t.error(NOT_FIXED)),
    }
}

fn expect(t: &mut Tokens, all: &[&str]) -> Result<(), Error> {
    for what in all {
        if !(t.word(what) || t.sym(what)) {
            return Err(t.error(NOT_FIXED));
        }
    }
    Ok(())
}

fn labels(t: &mut Tokens) -> Result<Vec<String>, Error> {
    if !t.sym("{") {
        return Ok(vec![string(t)?]);
    }
    let mut out = vec![string(t)?];
    while t.sym(",") && !matches!(t.peek(), Some(Tok::Sym("}"))) {
        out.push(string(t)?);
    }
    expect(t, &["}"])?;
    Ok(out)
}

fn rule(t: &mut Tokens) -> Result<Rule, Error> {
    let line = t.line();
    let text = string(t)?;
    Rule::parse(&text).map_err(|_| Error::new(line, "筛选规则读不懂"))
}

fn moving(t: &mut Tokens) -> Result<Move, Error> {
    expect(t, &["("])?;
    let from = labels(t)?;
    expect(t, &[","])?;
    let to = labels(t)?;
    let mut m = Move {
        from,
        to,
        filter: None,
        batch: None,
        keep: None,
        upto: None,
    };
    if t.sym(",") {
        expect(t, &["{"])?;
        while !t.sym("}") {
            let twice = if t.word("filter") {
                expect(t, &["="])?;
                m.filter.replace(rule(t)?).is_some()
            } else {
                let slot = if t.word("batch") {
                    &mut m.batch
                } else if t.word("keep") {
                    &mut m.keep
                } else if t.word("upto") {
                    &mut m.upto
                } else {
                    return Err(t.error(NOT_FIXED));
                };
                expect(t, &["="])?;
                slot.replace(t.number()?).is_some()
            };
            if twice {
                return Err(t.error("同一项写了两遍"));
            }
            if !t.sym(",") {
                expect(t, &["}"])?;
                break;
            }
        }
    }
    expect(t, &[")"])?;
    Ok(m)
}

fn condition(t: &mut Tokens, depth: usize) -> Result<If, Error> {
    expect(t, &["count", "("])?;
    let labels = labels(t)?;
    expect(t, &[","])?;
    let filter = rule(t)?;
    expect(t, &[")"])?;
    let test = if t.sym("<") {
        Test::Less
    } else {
        expect(t, &[">="])?;
        Test::AtLeast
    };
    let n = t.number()?;
    expect(t, &["then"])?;
    let then = body(t, depth + 1)?;
    let other = if t.word("else") {
        body(t, depth + 1)?
    } else {
        Vec::new()
    };
    expect(t, &["end"])?;
    Ok(If {
        labels,
        filter,
        test,
        n,
        then,
        other,
    })
}

/// 读到 `end` 或 `else` 之前。
fn body(t: &mut Tokens, depth: usize) -> Result<Vec<Stmt>, Error> {
    let mut out = Vec::new();
    loop {
        if matches!(t.peek(), Some(Tok::Word(w)) if w == "end" || w == "else") {
            return Ok(out);
        }
        if t.word("move") {
            out.push(Stmt::Move(moving(t)?));
        } else if t.word("if") {
            if depth >= MAX_DEPTH {
                return Err(t.error(format!("条件嵌套超过 {MAX_DEPTH} 层")));
            }
            out.push(Stmt::If(condition(t, depth)?));
        } else {
            return Err(t.error(NOT_FIXED));
        }
    }
}

/// 读固定写法的 Luau。
pub fn from_luau(source: &str) -> Result<Parsed, Error> {
    let tokens = lex(source, "--")?;
    let comments = tokens.comments;
    let mut t = tokens.without_lines();
    let mut triggers = Vec::new();
    while t.peek().is_some() {
        expect(&mut t, &["every", "("])?;
        let every = t.number()?;
        expect(&mut t, &[",", "function", "(", ")"])?;
        let body = body(&mut t, 0)?;
        expect(&mut t, &["end", ")"])?;
        triggers.push(Trigger { every, body });
    }
    let program = Program { triggers };
    validate(&program)?;
    Ok(Parsed { program, comments })
}
