//! 两种文本写法共用的分词：词、引号串、数字和符号，记行号，跳过注释。

use crate::{Error, MAX_TEXT};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tok {
    Word(String),
    Str(String),
    Sym(&'static str),
    /// 句式语言按行分句。
    Line,
}

pub(crate) struct Tokens {
    list: Vec<(Tok, u32)>,
    at: usize,
    pub comments: bool,
}

/// `comment` 是行注释开头；Luau 另外认 `--[[ ]]`。
pub(crate) fn lex(source: &str, comment: &str) -> Result<Tokens, Error> {
    if source.len() > MAX_TEXT {
        return Err(Error::new(0, format!("程序超过 {MAX_TEXT} 字节")));
    }
    let mut list = Vec::new();
    let mut comments = false;
    let mut line = 1;
    let mut rest = source;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with(comment) {
            comments = true;
            let block = comment == "--" && rest.starts_with("--[[");
            let end = if block {
                rest.find("]]").map(|i| i + 2)
            } else {
                rest.find('\n')
            };
            let end = end.unwrap_or(rest.len());
            line += rest[..end].matches('\n').count() as u32;
            rest = &rest[end..];
            continue;
        }
        let mut used = c.len_utf8();
        if c == '\n' {
            list.push((Tok::Line, line));
            line += 1;
        } else if c == '"' || c == '\'' {
            let mut text = String::new();
            let mut chars = rest[1..].char_indices();
            used = loop {
                match chars.next() {
                    Some((i, q)) if q == c => break i + 2,
                    Some((_, '\\')) => match chars.next() {
                        Some((_, e @ ('\\' | '"' | '\''))) => text.push(e),
                        _ => return Err(Error::new(line, "引号里的反斜杠写法不认识")),
                    },
                    Some((_, '\n')) | None => return Err(Error::new(line, "引号没有配对")),
                    Some((_, other)) => text.push(other),
                }
            };
            list.push((Tok::Str(text), line));
        } else if let Some(sym) = [">=", "(", ")", "{", "}", "=", "<", ",", "，", "、"]
            .into_iter()
            .find(|s| rest.starts_with(s))
        {
            used = sym.len();
            let sym = if sym == "，" || sym == "、" {
                ","
            } else {
                sym
            };
            list.push((Tok::Sym(sym), line));
        } else if !c.is_whitespace() {
            used = rest
                .find(|c: char| c.is_whitespace() || "\"'(){}=<>,，、#".contains(c))
                .filter(|&i| i > 0)
                .unwrap_or(rest.len());
            list.push((Tok::Word(rest[..used].to_owned()), line));
        }
        rest = &rest[used..];
    }
    list.push((Tok::Line, line));
    Ok(Tokens {
        list,
        at: 0,
        comments,
    })
}

impl Tokens {
    /// 换行对这种写法没有意义时去掉。
    pub fn without_lines(mut self) -> Self {
        self.list.retain(|t| t.0 != Tok::Line);
        self
    }

    pub fn peek(&self) -> Option<&Tok> {
        self.list.get(self.at).map(|t| &t.0)
    }

    pub fn line(&self) -> u32 {
        let t = self.list.get(self.at).or_else(|| self.list.last());
        t.map_or(1, |t| t.1)
    }

    pub fn next(&mut self) -> Option<Tok> {
        let t = self.peek().cloned();
        self.at += usize::from(t.is_some());
        t
    }

    pub fn error(&self, message: impl Into<String>) -> Error {
        Error::new(self.line(), message)
    }

    /// 下一个是这个词就吃掉。
    pub fn word(&mut self, word: &str) -> bool {
        let hit = matches!(self.peek(), Some(Tok::Word(w)) if w == word);
        self.at += usize::from(hit);
        hit
    }

    pub fn sym(&mut self, sym: &str) -> bool {
        let hit = matches!(self.peek(), Some(Tok::Sym(s)) if *s == sym);
        self.at += usize::from(hit);
        hit
    }

    pub fn want(&mut self, what: &str) -> Result<(), Error> {
        if self.word(what) || self.sym(what) {
            return Ok(());
        }
        Err(self.error(format!("这里应该是“{what}”")))
    }

    pub fn number(&mut self) -> Result<u32, Error> {
        if let Some(Tok::Word(w)) = self.peek() {
            if let Ok(n) = w.parse() {
                self.at += 1;
                return Ok(n);
            }
        }
        Err(self.error("这里应该是一个数"))
    }
}
