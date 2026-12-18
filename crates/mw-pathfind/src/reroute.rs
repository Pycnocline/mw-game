use crate::{search, Cell, Graph};
pub fn nearest_accepting(
    g: &dyn Graph,
    from: Cell,
    packet: u32,
    accepts: &dyn Fn(Cell) -> bool,
) -> Option<(Cell, Vec<Cell>)> {
    let tree = search(g, from, packet);
    let to = tree
        .reached()
        .filter(|&c| accepts(c))
        .min_by_key(|&c| (tree.time(c), c))?;
    Some((to, tree.path(to)?))
}
