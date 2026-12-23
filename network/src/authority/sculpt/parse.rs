//! 服务端体素雕刻子命令参数解析（与聊天解析器保持同一语法，无客户端包依赖）。

use super::op::{Brush, SculptOp};
use anyhow::{bail, Result};
use mw_sculpt::{MAX_RADIUS, MAX_SMOOTH_ITERATIONS};

fn pos_u32(s: &str) -> Result<u32> {
    let v: u32 = s.parse()?;
    if v == 0 {
        bail!("value must be >= 1");
    }
    Ok(v)
}

fn opt_u32(args: &[&str], def: u32) -> Result<u32> {
    match args {
        [] => Ok(def),
        [n] => pos_u32(n),
        _ => bail!("invalid sculpt arguments"),
    }
}

fn parse_pos(args: &[&str]) -> Result<Option<[i32; 3]>> {
    match args {
        [] => Ok(None),
        [x, y, z] => Ok(Some([x.parse()?, y.parse()?, z.parse()?])),
        _ => bail!("usage: //pos1|//pos2 [<x> <y> <z>]"),
    }
}

fn amt_dir(args: &[&str]) -> Result<(i32, Option<String>)> {
    match args {
        [n] => Ok((n.parse()?, None)),
        [n, d] => Ok((n.parse()?, Some(d.to_ascii_lowercase()))),
        _ => bail!("invalid amount/direction arguments"),
    }
}

fn flag_amt(args: &[&str]) -> Result<(i32, bool)> {
    match args {
        [n] => Ok((n.parse()?, false)),
        ["-h", n] | [n, "-h"] => Ok((n.parse()?, true)),
        _ => bail!("usage: //inset|//outset [-h] <amount>"),
    }
}

fn parse_sphere(rest: &[&str], hollow: bool) -> Result<SculptOp> {
    let (pattern, radii) = match rest {
        [p, r] => {
            let r = pos_u32(r)?;
            (p.to_ascii_lowercase(), [r, r, r])
        }
        [p, x, y, z] => (
            p.to_ascii_lowercase(),
            [pos_u32(x)?, pos_u32(y)?, pos_u32(z)?],
        ),
        _ => bail!("usage: //sphere|//hsphere <pattern> <r|rx ry rz>"),
    };
    Ok(SculptOp::Sphere {
        pattern,
        radii,
        hollow,
    })
}

fn parse_cyl(rest: &[&str], hollow: bool) -> Result<SculptOp> {
    let (pattern, rx, rz, height) = match rest {
        [p, r] => {
            let r = pos_u32(r)?;
            (p.to_ascii_lowercase(), r, r, 1)
        }
        [p, r, h] => {
            let r = pos_u32(r)?;
            (p.to_ascii_lowercase(), r, r, pos_u32(h)?)
        }
        [p, x, z, h] => (
            p.to_ascii_lowercase(),
            pos_u32(x)?,
            pos_u32(z)?,
            pos_u32(h)?,
        ),
        _ => bail!("usage: //cyl|//hcyl <pattern> <r|rx rz> [height]"),
    };
    Ok(SculptOp::Cyl {
        pattern,
        rx,
        rz,
        height,
        hollow,
    })
}

fn parse_brush(rest: &[&str]) -> Result<SculptOp> {
    let usage = "usage: //brushat <x> <y> <z> sphere|cyl|smooth ...";
    let [x, y, z, kind, args @ ..] = rest else {
        bail!(usage);
    };
    let brush = match (*kind, args) {
        ("sphere", [p, r]) => Brush::Sphere {
            pattern: p.to_ascii_lowercase(),
            radius: pos_u32(r)?,
        },
        ("cyl", [p, r, h]) => Brush::Cyl {
            pattern: p.to_ascii_lowercase(),
            radius: pos_u32(r)?,
            height: pos_u32(h)?,
        },
        ("smooth", [r, n]) => Brush::Smooth {
            radius: pos_u32(r)?,
            iterations: pos_u32(n)?.min(MAX_SMOOTH_ITERATIONS),
        },
        _ => bail!(usage),
    };
    if brush.reach() > MAX_RADIUS {
        bail!("brush exceeds max {MAX_RADIUS}");
    }
    Ok(SculptOp::BrushAt {
        center: [x.parse()?, y.parse()?, z.parse()?],
        brush,
    })
}

/// 将 `//` 或 `/edit` 之后的参数切片解析为 [`SculptOp`]。
pub(super) fn parse_op(args: &[String]) -> Result<SculptOp> {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some((&sub, rest)) = refs.split_first() else {
        return Ok(SculptOp::Help);
    };
    let lower = sub.to_ascii_lowercase();
    let lc = |s: &str| s.to_ascii_lowercase();
    let one = || match rest {
        [p] => Ok(lc(p)),
        _ => bail!("expected a single pattern argument"),
    };
    let none = |op| {
        if rest.is_empty() {
            Ok(op)
        } else {
            bail!("unexpected extra arguments")
        }
    };
    match lower.as_str() {
        "help" | "?" => none(SculptOp::Help),
        "pos1" => Ok(SculptOp::Pos1(parse_pos(rest)?)),
        "pos2" => Ok(SculptOp::Pos2(parse_pos(rest)?)),
        "sel" | "desel" => none(SculptOp::Sel),
        "size" => none(SculptOp::Size),
        "distr" => none(SculptOp::Distr),
        "expand" => {
            let (amount, dir) = amt_dir(rest)?;
            Ok(SculptOp::Expand { amount, dir })
        }
        "contract" => {
            let (amount, dir) = amt_dir(rest)?;
            Ok(SculptOp::Contract { amount, dir })
        }
        "shift" => {
            let (amount, dir) = amt_dir(rest)?;
            Ok(SculptOp::Shift { amount, dir })
        }
        "inset" => {
            let (amount, horiz) = flag_amt(rest)?;
            Ok(SculptOp::Inset { amount, horiz })
        }
        "outset" => {
            let (amount, horiz) = flag_amt(rest)?;
            Ok(SculptOp::Outset { amount, horiz })
        }
        "set" => Ok(SculptOp::Set { pattern: one()? }),
        "replace" => match rest {
            [to] => Ok(SculptOp::Replace {
                from: None,
                to: lc(to),
            }),
            [f, t] => Ok(SculptOp::Replace {
                from: Some(lc(f)),
                to: lc(t),
            }),
            _ => bail!("usage: //replace [from] <to>"),
        },
        "walls" => Ok(SculptOp::Walls { pattern: one()? }),
        "faces" => Ok(SculptOp::Faces { pattern: one()? }),
        "hollow" => match rest {
            [] => Ok(SculptOp::Hollow {
                thickness: 1,
                pattern: None,
            }),
            [t] => Ok(SculptOp::Hollow {
                thickness: pos_u32(t)?,
                pattern: None,
            }),
            [t, p] => Ok(SculptOp::Hollow {
                thickness: pos_u32(t)?,
                pattern: Some(lc(p)),
            }),
            _ => bail!("usage: //hollow [thickness] [pattern]"),
        },
        "overlay" => Ok(SculptOp::Overlay { pattern: one()? }),
        "line" => Ok(SculptOp::Line { pattern: one()? }),
        "stack" => match rest {
            [n] => Ok(SculptOp::Stack {
                count: pos_u32(n)?,
                dir: None,
            }),
            [n, d] => Ok(SculptOp::Stack {
                count: pos_u32(n)?,
                dir: Some(lc(d)),
            }),
            _ => bail!("usage: //stack <count> [dir]"),
        },
        "move" => {
            let (dist, dir) = amt_dir(rest)?;
            Ok(SculptOp::Move { dist, dir })
        }
        "copy" => none(SculptOp::Copy),
        "cut" => none(SculptOp::Cut),
        "paste" => match rest {
            [] => Ok(SculptOp::Paste { ignore_air: false }),
            ["-a"] => Ok(SculptOp::Paste { ignore_air: true }),
            _ => bail!("usage: //paste [-a]"),
        },
        "rotate" => match rest {
            [d] => {
                let degrees: i32 = d.parse()?;
                if degrees % 90 != 0 {
                    bail!("rotation must be a multiple of 90");
                }
                Ok(SculptOp::Rotate { degrees })
            }
            _ => bail!("usage: //rotate <degrees>"),
        },
        "flip" => match rest {
            [] => Ok(SculptOp::Flip { dir: None }),
            [d] => Ok(SculptOp::Flip { dir: Some(lc(d)) }),
            _ => bail!("usage: //flip [dir]"),
        },
        "sphere" | "hsphere" => parse_sphere(rest, lower == "hsphere"),
        "cyl" | "hcyl" => parse_cyl(rest, lower == "hcyl"),
        "pyramid" | "hpyramid" => match rest {
            [p, s] => Ok(SculptOp::Pyramid {
                pattern: lc(p),
                size: pos_u32(s)?,
                hollow: lower == "hpyramid",
            }),
            _ => bail!("usage: //pyramid|//hpyramid <pattern> <size>"),
        },
        "smooth" => {
            let iterations = opt_u32(rest, 1)?;
            if iterations > MAX_SMOOTH_ITERATIONS {
                bail!("smooth iterations exceed max {MAX_SMOOTH_ITERATIONS}");
            }
            Ok(SculptOp::Smooth { iterations })
        }
        "naturalize" => none(SculptOp::Naturalize),
        "drain" => match rest {
            [r] => Ok(SculptOp::Drain {
                radius: pos_u32(r)?,
            }),
            _ => bail!("usage: //drain <radius>"),
        },
        "undo" => Ok(SculptOp::Undo {
            steps: opt_u32(rest, 1)?,
        }),
        "redo" => Ok(SculptOp::Redo {
            steps: opt_u32(rest, 1)?,
        }),
        "brushat" => parse_brush(rest),
        "wand" | "brush" => bail!("{lower} requires a client session"),
        other => bail!("unknown sculpt subcommand: {other}"),
    }
}
