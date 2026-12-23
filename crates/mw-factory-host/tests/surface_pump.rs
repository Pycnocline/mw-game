//! 取水机贴着水面就出水，经管道进锅炉的进水口；它不是地下水田上的井泵。

mod unload_rig;

use unload_rig::*;

#[test]
fn a_surface_pump_fills_the_water_port() {
    let mut r = Rig::new(&[C0]);
    r.place(at(3, 3), "base:water");
    r.place(at(4, 3), "base:water_pump_t0");
    for x in 5..8 {
        r.place(at(x, 3), "base:fluid_pipe_t3");
    }
    r.place(at(8, 3), "base:port_fluid_in_t1");
    r.settle();
    r.run(20, 100);
    assert!(r.machine_in_ml(at(8, 3)) > 0, "进水口是空的：取水机没出水");
}
