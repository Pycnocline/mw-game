//! 读句式语言。一行一句，关键字是中文。

use crate::token::{lex, Tok, Tokens};
use crate::{validate, Error, If, Move, Names, Parsed, Program, Stmt, Test, Trigger, MAX_DEPTH};
use mw_filter::{Card, Cond, Join, Mode, Rule};

pub(crate) const CATEGORIES: [(&str, &str); 5] = [
    ("工具", "tool"),
    ("设备", "device"),
    ("方块", "block"),
    ("材料", "material"),
    ("其他", "other"),
];

struct Parser<'a> {
    t: Tokens,
    names: &'a dyn Names,
}

impl Parser<'_> {
    fn end_line(&mut self) -> Result<(), Error> {
        if self.t.next() != Some(Tok::Line) {
            self.t.next();
            return Err(Error::new(self.t.line(), "这一行后面有多余的内容"));
        }
        self.blank();
        Ok(())
    }

    fn blank(&mut self) {
        while self.t.peek() == Some(&Tok::Line) {
            self.t.next();
        }
    }

    fn text(&mut self) -> Result<String, Error> {
        match self.t.peek() {
            Some(Tok::Word(s) | Tok::Str(s)) => {
                let s = s.clone();
                self.t.next();
                Ok(s)
            }
            _ => Err(self.t.error("这里缺一个名字")),
        }
    }

    fn labels(&mut self) -> Result<Vec<String>, Error> {
        let mut out = vec![self.text()?];
        while self.t.sym(",") {
            out.push(self.text()?);
        }
        Ok(out)
    }

    fn card(&mut self) -> Result<Card, Error> {
        let not = self.t.word("非");
        let cond = if self.t.word("名称含") {
            Cond::Name(self.text()?)
        } else if self.t.word("代号含") {
            Cond::Key(self.text()?)
        } else if self.t.word("类别") {
            let word = self.text()?;
            let found = CATEGORIES.iter().find(|c| c.0 == word);
            let id = found.ok_or_else(|| self.t.error(format!("没有类别“{word}”")))?;
            Cond::Category(id.1.to_owned())
        } else if self.t.word("叠放少于") {
            Cond::StackBelow(self.t.number()?)
        } else if self.t.word("能吃") {
            Cond::Food
        } else if self.t.word("是工具") {
            Cond::Tool
        } else {
            let line = self.t.line();
            let word = self.text()?;
            let key = self.names.key(&word);
            let key = key.ok_or_else(|| Error::new(line, format!("不认识物品“{word}”")))?;
            Cond::Item(key.to_owned())
        };
        Ok(Card { not, cond })
    }

    fn rule(&mut self, mode: Mode) -> Result<Rule, Error> {
        let mut cards = vec![self.card()?];
        let mut join = None;
        loop {
            let next = if self.t.word("且") {
                Join::All
            } else if self.t.word("或") {
                Join::Any
            } else {
                break;
            };
            if join.is_some_and(|j| j != next) {
                return Err(self.t.error("一句里“且”和“或”不能混用"));
            }
            join = Some(next);
            cards.push(self.card()?);
        }
        let join = join.unwrap_or(Join::All);
        Ok(Rule { mode, join, cards })
    }

    fn moving(&mut self) -> Result<Move, Error> {
        let from = self.labels()?;
        self.t.want("到")?;
        let to = self.labels()?;
        let mut m = Move {
            from,
            to,
            filter: None,
            batch: None,
            keep: None,
            upto: None,
        };
        loop {
            let mode = if self.t.word("只要") {
                Some(Mode::White)
            } else if self.t.word("不要") {
                Some(Mode::Black)
            } else {
                None
            };
            let (slot, value) = if let Some(mode) = mode {
                if m.filter.is_some() {
                    return Err(self.t.error("一句只能有一组筛选"));
                }
                m.filter = Some(self.rule(mode)?);
                continue;
            } else if self.t.word("每次") {
                (&mut m.batch, self.t.number()?)
            } else if self.t.word("留") {
                (&mut m.keep, self.t.number()?)
            } else if self.t.word("补到") {
                (&mut m.upto, self.t.number()?)
            } else {
                return Ok(m);
            };
            if slot.replace(value).is_some() {
                return Err(self.t.error("同一个数量写了两遍"));
            }
        }
    }

    fn condition(&mut self, depth: usize) -> Result<If, Error> {
        let labels = self.labels()?;
        self.t.want("里")?;
        let mode = if self.t.word("不要") {
            Mode::Black
        } else {
            self.t.word("只要");
            Mode::White
        };
        let filter = self.rule(mode)?;
        let test = if self.t.word("少于") {
            Test::Less
        } else {
            self.t.want("至少")?;
            Test::AtLeast
        };
        let n = self.t.number()?;
        self.end_line()?;
        let then = self.body(depth + 1)?;
        let other = if self.t.word("否则") {
            self.end_line()?;
            self.body(depth + 1)?
        } else {
            Vec::new()
        };
        Ok(If {
            labels,
            filter,
            test,
            n,
            then,
            other,
        })
    }

    /// 读到“结束”或“否则”之前。
    fn body(&mut self, depth: usize) -> Result<Vec<Stmt>, Error> {
        let mut out = Vec::new();
        loop {
            match self.t.peek() {
                Some(Tok::Word(w)) if w == "结束" || w == "否则" => return Ok(out),
                None => return Err(self.t.error("缺少“结束”")),
                _ => {}
            }
            if self.t.word("从") {
                out.push(Stmt::Move(self.moving()?));
                self.end_line()?;
            } else if self.t.word("如果") {
                if depth >= MAX_DEPTH {
                    return Err(self.t.error(format!("条件嵌套超过 {MAX_DEPTH} 层")));
                }
                out.push(Stmt::If(self.condition(depth)?));
                self.t.want("结束")?;
                self.end_line()?;
            } else {
                return Err(self.t.error("这一行应该以“从”或“如果”开头"));
            }
        }
    }
}

/// 读句式程序。
pub fn parse_sentence(source: &str, names: &dyn Names) -> Result<Parsed, Error> {
    let t = lex(source, "#")?;
    let comments = t.comments;
    let mut p = Parser { t, names };
    let mut triggers = Vec::new();
    p.blank();
    while p.t.peek().is_some() {
        p.t.want("每")?;
        let every = p.t.number()?;
        p.t.want("秒")?;
        p.end_line()?;
        let body = p.body(0)?;
        p.t.want("结束")?;
        p.end_line()?;
        triggers.push(Trigger { every, body });
    }
    let program = Program { triggers };
    validate(&program)?;
    Ok(Parsed { program, comments })
}
