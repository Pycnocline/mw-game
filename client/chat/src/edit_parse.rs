//! 区域体素编辑命令（`//<子命令>` 与 `/edit <子命令>`）的参数解析。

use crate::command::{Command, Coord};
use crate::edit::{file_name, EditBrushCmd as Br, EditCmd as E};
use crate::parse::{coord, switch};

fn bad() -> String {
    crate::i18n::tr("chat.err.edit_usage")
}

fn pos_u32(s: &str) -> Result<u32, String> {
    s.parse::<u32>().ok().filter(|&v| v >= 1).ok_or_else(bad)
}

fn parse_i32(s: &str) -> Result<i32, String> {
    s.parse::<i32>().map_err(|_| bad())
}

fn parse_pos(args: &[&str]) -> Result<Option<[Coord; 3]>, String> {
    match args {
        [] => Ok(None),
        [x, y, z] => Ok(Some([
            coord(x).ok_or_else(bad)?,
            coord(y).ok_or_else(bad)?,
            coord(z).ok_or_else(bad)?,
        ])),
        _ => Err(bad()),
    }
}

fn amt_dir(args: &[&str]) -> Result<(i32, Option<String>), String> {
    match args {
        [n] => Ok((parse_i32(n)?, None)),
        [n, d] => Ok((parse_i32(n)?, Some(d.to_lowercase()))),
        _ => Err(bad()),
    }
}

fn flag_amt(args: &[&str]) -> Result<(i32, bool), String> {
    match args {
        [n] => Ok((parse_i32(n)?, false)),
        ["-h", n] | [n, "-h"] => Ok((parse_i32(n)?, true)),
        _ => Err(bad()),
    }
}

fn opt_u32(args: &[&str], def: u32) -> Result<u32, String> {
    match args {
        [] => Ok(def),
        [n] => pos_u32(n),
        _ => Err(bad()),
    }
}

fn parse_brush(args: &[&str]) -> Result<Br, String> {
    let Some((&k, rest)) = args.split_first() else {
        return Err(bad());
    };
    let lc = |s: &str| s.to_lowercase();
    Ok(match (lc(k).as_str(), rest) {
        ("off" | "none", []) => Br::Off,
        ("sphere" | "s", [p]) => Br::Sphere {
            pattern: lc(p),
            radius: 3,
        },
        ("sphere" | "s", [p, r]) => Br::Sphere {
            pattern: lc(p),
            radius: pos_u32(r)?,
        },
        ("cyl" | "c", [p]) => Br::Cyl {
            pattern: lc(p),
            radius: 3,
            height: 1,
        },
        ("cyl" | "c", [p, r]) => Br::Cyl {
            pattern: lc(p),
            radius: pos_u32(r)?,
            height: 1,
        },
        ("cyl" | "c", [p, r, h]) => Br::Cyl {
            pattern: lc(p),
            radius: pos_u32(r)?,
            height: pos_u32(h)?,
        },
        ("smooth", []) => Br::Smooth {
            radius: 3,
            iterations: 1,
        },
        ("smooth", [r]) => Br::Smooth {
            radius: pos_u32(r)?,
            iterations: 1,
        },
        ("smooth", [r, it]) => Br::Smooth {
            radius: pos_u32(r)?,
            iterations: pos_u32(it)?,
        },
        _ => return Err(bad()),
    })
}

fn parse_sphere(rest: &[&str], hollow: bool) -> Result<E, String> {
    let (pattern, radii) = match rest {
        [p, r] => {
            let r = pos_u32(r)?;
            (p.to_lowercase(), [r, r, r])
        }
        [p, x, y, z] => (p.to_lowercase(), [pos_u32(x)?, pos_u32(y)?, pos_u32(z)?]),
        _ => return Err(bad()),
    };
    Ok(E::Sphere {
        pattern,
        radii,
        hollow,
    })
}

fn parse_cyl(rest: &[&str], hollow: bool) -> Result<E, String> {
    let (pattern, rx, rz, height) = match rest {
        [p, r] => {
            let r = pos_u32(r)?;
            (p.to_lowercase(), r, r, 1)
        }
        [p, r, h] => {
            let r = pos_u32(r)?;
            (p.to_lowercase(), r, r, pos_u32(h)?)
        }
        [p, x, z, h] => (p.to_lowercase(), pos_u32(x)?, pos_u32(z)?, pos_u32(h)?),
        _ => return Err(bad()),
    };
    Ok(E::Cyl {
        pattern,
        rx,
        rz,
        height,
        hollow,
    })
}

fn parse_rot(rest: &[&str]) -> Result<E, String> {
    let [d] = rest else {
        return Err(bad());
    };
    let degrees = parse_i32(d)?;
    if degrees % 90 != 0 {
        return Err(bad());
    }
    Ok(E::Rotate { degrees })
}

/// 解析 `//` 之后的文本（如 `pos1 0 64 0` 或空串）。
pub fn parse_edit(rest: &str) -> Result<Command, String> {
    let args: Vec<&str> = rest.split_whitespace().collect();
    parse_edit_args(&args)
}

/// 解析 `/edit` 之后的参数切片。空切片返回 [`E::Help`]。
pub fn parse_edit_args(args: &[&str]) -> Result<Command, String> {
    let Some((&sub, rest)) = args.split_first() else {
        return Ok(Command::Edit(E::Help));
    };
    let lower = sub.to_lowercase();
    let lc = |s: &str| s.to_lowercase();
    let one = || match rest {
        [p] => Ok(lc(p)),
        _ => Err(bad()),
    };
    let none = |c| if rest.is_empty() { Ok(c) } else { Err(bad()) };
    let cmd = match lower.as_str() {
        "help" | "?" => none(E::Help)?,
        "pos1" => E::Pos1(parse_pos(rest)?),
        "pos2" => E::Pos2(parse_pos(rest)?),
        "sel" | "desel" => none(E::Sel)?,
        "size" => none(E::Size)?,
        "distr" => none(E::Distr)?,
        "expand" => {
            let (amount, dir) = amt_dir(rest)?;
            E::Expand { amount, dir }
        }
        "contract" => {
            let (amount, dir) = amt_dir(rest)?;
            E::Contract { amount, dir }
        }
        "shift" => {
            let (amount, dir) = amt_dir(rest)?;
            E::Shift { amount, dir }
        }
        "inset" => {
            let (amount, horiz) = flag_amt(rest)?;
            E::Inset { amount, horiz }
        }
        "outset" => {
            let (amount, horiz) = flag_amt(rest)?;
            E::Outset { amount, horiz }
        }
        "set" => E::Set { pattern: one()? },
        "replace" => match rest {
            [to] => E::Replace {
                from: None,
                to: lc(to),
            },
            [f, t] => E::Replace {
                from: Some(lc(f)),
                to: lc(t),
            },
            _ => return Err(bad()),
        },
        "walls" => E::Walls { pattern: one()? },
        "faces" => E::Faces { pattern: one()? },
        "hollow" => match rest {
            [] => E::Hollow {
                thickness: 1,
                pattern: None,
            },
            [t] => E::Hollow {
                thickness: pos_u32(t)?,
                pattern: None,
            },
            [t, p] => E::Hollow {
                thickness: pos_u32(t)?,
                pattern: Some(lc(p)),
            },
            _ => return Err(bad()),
        },
        "overlay" => E::Overlay { pattern: one()? },
        "line" => E::Line { pattern: one()? },
        "stack" => match rest {
            [n] => E::Stack {
                count: pos_u32(n)?,
                dir: None,
            },
            [n, d] => E::Stack {
                count: pos_u32(n)?,
                dir: Some(lc(d)),
            },
            _ => return Err(bad()),
        },
        "move" => {
            let (dist, dir) = amt_dir(rest)?;
            E::Move { dist, dir }
        }
        "copy" => none(E::Copy)?,
        "cut" => none(E::Cut)?,
        "paste" => match rest {
            [] => E::Paste { ignore_air: false },
            ["-a"] => E::Paste { ignore_air: true },
            _ => return Err(bad()),
        },
        "rotate" => parse_rot(rest)?,
        "flip" => match rest {
            [] => E::Flip { dir: None },
            [d] => E::Flip { dir: Some(lc(d)) },
            _ => return Err(bad()),
        },
        "sphere" | "hsphere" => parse_sphere(rest, lower == "hsphere")?,
        "cyl" | "hcyl" => parse_cyl(rest, lower == "hcyl")?,
        "pyramid" | "hpyramid" => match rest {
            [p, s] => E::Pyramid {
                pattern: lc(p),
                size: pos_u32(s)?,
                hollow: lower == "hpyramid",
            },
            _ => return Err(bad()),
        },
        "smooth" => E::Smooth {
            iterations: opt_u32(rest, 1)?,
        },
        "naturalize" => none(E::Naturalize)?,
        "drain" => match rest {
            [r] => E::Drain {
                radius: pos_u32(r)?,
            },
            _ => return Err(bad()),
        },
        "undo" => E::Undo {
            steps: opt_u32(rest, 1)?,
        },
        "redo" => E::Redo {
            steps: opt_u32(rest, 1)?,
        },
        "export" | "import" => {
            return match rest {
                [name] if file_name(name) => Ok(Command::Boxlist {
                    import: lower == "import",
                    name: (*name).into(),
                }),
                _ => Err(bad()),
            }
        }
        "wand" => match rest {
            [] => E::Wand(None),
            [s] => E::Wand(Some(switch(s).ok_or_else(bad)?)),
            _ => return Err(bad()),
        },
        "brush" => E::Brush(parse_brush(rest)?),
        _ => return Err(bad()),
    };
    Ok(Command::Edit(cmd))
}
