//! 监控屏：存档、拼墙和轮换。期望值手算。

use mw_mod_camera::{layout, next_binding, Binding, Placed, Screen};
use mw_runtime::sites::Site;
use mw_runtime::{coord, from_i64};

fn at(x: i32, y: i32, face: u8, binding: Binding) -> Placed {
    Placed {
        pos: [coord(x), coord(y), 0],
        face,
        binding,
    }
}

const CAM: Binding = Binding::Camera([9, 9, 9]);

#[test]
fn a_screen_remembers_its_camera() {
    let mut s = Screen::place(&["2"]).unwrap();
    assert_eq!(s.view().face, 2);
    assert!(Screen::place(&["4"]).is_err());
    assert_eq!(s.view().binding, Binding::Follow);
    for (op, args, want) in [
        ("bind", &["1", "-2", "3"][..], Binding::Camera([1, -2, 3])),
        ("off", &[][..], Binding::Off),
    ] {
        s.edit(op, args).unwrap();
        assert_eq!(s.view().binding, want);
        assert_eq!(Screen::decode(&s.encode()).unwrap(), s);
    }
    assert!(s.edit("bind", &["1"]).is_err());
    assert!(Screen::decode(&[2, 2, 0]).is_err());
}

#[test]
fn neighbouring_screens_share_one_picture() {
    // 3×2 的墙，前面朝南，站在南面往北看，右手边是 +x。只点过左下角那块。
    let mut wall: Vec<Placed> = (0..3)
        .flat_map(|x| (0..2).map(move |y| at(x, y, 2, Binding::Follow)))
        .collect();
    wall[0].binding = CAM;
    let panels = layout(&wall);
    assert!(panels
        .iter()
        .all(|p| p.camera == Some([9, 9, 9]) && (p.cols, p.rows) == (3, 2)));
    let top_right = panels.iter().find(|p| p.pos == [2, 1, 0]).unwrap();
    assert_eq!((top_right.col, top_right.row), (2, 0));
}

#[test]
fn facing_north_mirrors_the_columns() {
    let panels = layout(&[at(0, 0, 0, CAM), at(1, 0, 0, Binding::Follow)]);
    assert_eq!((panels[0].col, panels[1].col), (1, 0));
}

#[test]
fn a_panel_switched_off_alone_leaves_the_rest() {
    let panels = layout(&[
        at(0, 0, 2, CAM),
        at(1, 0, 2, Binding::Follow),
        at(2, 0, 2, Binding::Off),
    ]);
    assert_eq!(panels[1].cols, 2);
    assert_eq!((panels[2].camera, panels[2].cols), (None, 1));
}

#[test]
fn different_facing_never_joins() {
    let panels = layout(&[at(0, 0, 2, CAM), at(1, 0, 0, Binding::Follow)]);
    assert_eq!(panels[1].camera, None);
    assert_eq!(panels[0].cols, 1);
}

#[test]
fn right_click_walks_the_cameras_then_switches_off() {
    let cams = [[0, 0, 0], [5, 0, 0]];
    assert_eq!(next_binding(None, &cams), Binding::Camera([0, 0, 0]));
    assert_eq!(
        next_binding(Some([0, 0, 0]), &cams),
        Binding::Camera([5, 0, 0])
    );
    assert_eq!(next_binding(Some([5, 0, 0]), &cams), Binding::Off);
    // 绑着的探头没了，接着往后轮。
    assert_eq!(
        next_binding(Some([1, 0, 0]), &cams),
        Binding::Camera([5, 0, 0])
    );
    assert_eq!(next_binding(None, &[]), Binding::Off);
}

#[test]
fn a_far_wall_joins_and_remembers_its_far_camera() {
    for base in [1 << 30, 99_900_000_000, -99_900_000_000]
        .into_iter()
        .filter_map(from_i64)
    {
        let eye = Binding::Camera([base, coord(9), -base]);
        let put = |dx: i32, binding| Placed {
            pos: [base + coord(dx), 0, base],
            face: 2,
            binding,
        };
        let panels = layout(&[put(0, eye), put(1, Binding::Follow)]);
        assert_eq!((panels[0].cols, panels[1].col), (2, 1));
        assert_eq!(panels[1].camera, Some([base, coord(9), -base]));
        let mut s = Screen::place(&[]).unwrap();
        let at = [base.to_string(), "9".into(), (-base).to_string()];
        s.edit("bind", &[&at[0], &at[1], &at[2]]).unwrap();
        assert_eq!(s.view().binding, eye);
        assert_eq!(Screen::decode(&s.encode()).unwrap(), s);
    }
}
