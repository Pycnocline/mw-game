//! Compartment tank: each cell holds one fluid, and a reservation binds the
//! cell. Held and reserved volumes are kept apart, so a litre is in one place.

/// Capacity of a tier 1 cell in millilitres.
pub const CELL_T1_ML: u64 = 100_000;

/// A reservation or withdrawal failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TankError {
    /// No cell has room for that fluid.
    NoRoom,
    /// The cell index does not exist or holds less than asked.
    Short,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Cell {
    fluid: Option<String>,
    held: u64,
    reserved: u64,
}

/// A tank of equal cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompartmentTank {
    cells: Vec<Cell>,
    capacity: u64,
}

impl CompartmentTank {
    /// `cells` tier 1 cells of 100,000 ml.
    pub fn tier1(cells: usize) -> Self {
        Self::with_capacity(cells, CELL_T1_ML)
    }

    /// `cells` cells of `capacity` ml each (higher tiers' figures are not given).
    pub fn with_capacity(cells: usize, capacity: u64) -> Self {
        Self {
            cells: vec![Cell::default(); cells],
            capacity,
        }
    }

    /// Reserves `ml` of `fluid`: the first cell already bound to it with room,
    /// else the first unbound cell. Returns the cell index.
    pub fn reserve(&mut self, fluid: &str, ml: u64) -> Result<usize, TankError> {
        let cap = self.capacity;
        let fits = |c: &Cell| c.held + c.reserved + ml <= cap;
        let i = self
            .cells
            .iter()
            .position(|c| c.fluid.as_deref() == Some(fluid) && fits(c))
            .or_else(|| self.cells.iter().position(|c| c.fluid.is_none() && fits(c)))
            .ok_or(TankError::NoRoom)?;
        let c = &mut self.cells[i];
        c.fluid = Some(fluid.to_owned());
        c.reserved += ml;
        Ok(i)
    }

    /// Turns `ml` of a cell's reservation into held fluid.
    pub fn fill(&mut self, cell: usize, ml: u64) -> Result<(), TankError> {
        let c = self.cells.get_mut(cell).ok_or(TankError::Short)?;
        if ml > c.reserved {
            return Err(TankError::Short);
        }
        c.reserved -= ml;
        c.held += ml;
        Ok(())
    }

    /// Takes `ml` out of a cell; an emptied, unreserved cell becomes unbound.
    pub fn drain(&mut self, cell: usize, ml: u64) -> Result<(), TankError> {
        let c = self.cells.get_mut(cell).ok_or(TankError::Short)?;
        c.held = c.held.checked_sub(ml).ok_or(TankError::Short)?;
        if c.held == 0 && c.reserved == 0 {
            c.fluid = None;
        }
        Ok(())
    }

    /// Fluid bound to a cell, if any.
    pub fn fluid(&self, cell: usize) -> Option<&str> {
        self.cells.get(cell)?.fluid.as_deref()
    }

    /// (held, reserved) of a cell.
    pub fn volumes(&self, cell: usize) -> Option<(u64, u64)> {
        self.cells.get(cell).map(|c| (c.held, c.reserved))
    }
}
