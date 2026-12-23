use mw_command::Area;
use mw_coord::Coord;
use mw_crew::{plan, Crew, Job, Outcome, Site, Stall, Task};

struct Record {
    done: Vec<Task>,
    stock: u32,
}

impl Site for Record {
    fn work(&mut self, task: Task) -> Outcome {
        if task.fill {
            if self.stock == 0 {
                return Outcome::Stall(Stall::NoMaterial);
            }
            self.stock -= 1;
        }
        self.done.push(task);
        Outcome::Done
    }
}

fn record(stock: u32) -> Record {
    Record {
        done: Vec::new(),
        stock,
    }
}

fn run(crew: &mut Crew, site: &mut Record, ms: u32, total: u32) {
    for _ in 0..total / ms {
        crew.advance(ms, site);
    }
}

#[test]
fn dig_goes_top_down_and_fill_bottom_up() {
    let area = Area::drag([0, 0], [1, 1]);
    let dig = plan(area, Job::Dig(2), |_, _| Some(10));
    assert_eq!(dig.len(), 8);
    assert!(dig[..4].iter().all(|t| t.pos[1] == 10 && !t.fill));
    let fill = plan(area, Job::Fill(2), |x, _| (x == 0).then_some(10));
    assert_eq!(fill.len(), 4);
    assert_eq!((fill[0].pos[1], fill[3].pos[1]), (11, 12));
}

#[test]
fn level_cuts_high_columns_and_fills_low_ones() {
    let area = Area::drag([0, 0], [2, 0]);
    let tasks = plan(area, Job::Level(10), |x, _| Some(8 + 2 * x));
    let ys = |fill| -> Vec<(Coord, Coord)> {
        tasks
            .iter()
            .filter(|t| t.fill == fill)
            .map(|t| (t.pos[0], t.pos[1]))
            .collect()
    };
    assert_eq!(ys(false), [(2, 12), (2, 11)]);
    assert_eq!(ys(true), [(0, 9), (0, 10)]);
}

#[test]
fn drones_take_time_and_frame_rate_does_not_matter() {
    let tasks = plan(Area::drag([4, 4], [9, 9]), Job::Dig(1), |_, _| Some(0));
    let (mut a, mut b) = (Crew::default(), Crew::default());
    let (mut sa, mut sb) = (record(0), record(0));
    a.order([0, 0, 0], tasks.clone());
    b.order([0, 0, 0], tasks);
    a.advance(100, &mut sa);
    assert!(sa.done.is_empty(), "not instant");
    a.advance(100, &mut sa);
    run(&mut a, &mut sa, 100, 1800);
    run(&mut b, &mut sb, 20, 2000);
    assert_eq!(sa.done, sb.done);
    assert!(!sa.done.is_empty() && sa.done.len() < 36);
    run(&mut a, &mut sa, 100, 60_000);
    assert_eq!((sa.done.len(), a.remaining(), a.home()), (36, 0, None));
}

#[test]
fn missing_material_stalls_once_and_resumes() {
    let tasks = plan(Area::drag([0, 0], [2, 0]), Job::Fill(1), |_, _| Some(0));
    let (mut crew, mut site) = (Crew::default(), record(1));
    crew.order([0, 0, 0], tasks);
    run(&mut crew, &mut site, 50, 5000);
    assert_eq!(crew.take_new_stall(), Some(Stall::NoMaterial));
    run(&mut crew, &mut site, 50, 5000);
    assert_eq!(crew.take_new_stall(), None);
    assert_eq!((site.done.len(), crew.remaining()), (1, 2));
    site.stock = 5;
    run(&mut crew, &mut site, 50, 10_000);
    assert_eq!((site.done.len(), crew.stall(), site.stock), (3, None, 3));
}
