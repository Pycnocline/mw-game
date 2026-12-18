//! Single-player bridge. Every page owns an isolated instance of the same
//! factory used by the native test suite. The host copies bytes synchronously.
use mw_machine::orders::Factory;
use std::cell::RefCell;

const SAVE_LIMIT: usize = 512 * 1024;
struct Game {
    factory: Factory,
    input: Vec<u8>,
    output: Vec<u8>,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            factory: Factory::default(),
            input: vec![0; SAVE_LIMIT],
            output: Vec::new(),
        }
    }
}

impl Game {
    fn dispatch(&mut self, opcode: u32, value: u32) -> Result<(), String> {
        let key = match opcode {
            0 => {
                self.output = self.factory.view().to_string().into_bytes();
                return Ok(());
            }
            1 => "advance",
            2 => "links",
            3 => "order",
            4 => "cancel",
            5 => "supply",
            6 => "collect",
            7 => {
                self.output = self.factory.save().into_bytes();
                return Ok(());
            }
            8 => {
                let data = self.input.get(..value as usize).ok_or("存档超出上限")?;
                let text = std::str::from_utf8(data).map_err(|_| "存档编码错误")?;
                self.factory = Factory::restore(text)?;
                return Ok(());
            }
            9 => {
                self.factory = Factory::default();
                return Ok(());
            }
            _ => return Err("未知命令".into()),
        };
        self.factory.command(key, value)
    }
}

thread_local! {
    static GAME: RefCell<Game> = RefCell::new(Game::default());
}

// The input allocation never moves. An output pointer is valid only until
// the next dispatch. No pointer received from the host is dereferenced.
#[no_mangle]
pub extern "C" fn input_ptr() -> *mut u8 {
    GAME.with_borrow_mut(|game| game.input.as_mut_ptr())
}

#[no_mangle]
pub extern "C" fn input_limit() -> usize {
    SAVE_LIMIT
}

#[no_mangle]
pub extern "C" fn output_ptr() -> *const u8 {
    GAME.with_borrow(|game| game.output.as_ptr())
}

#[no_mangle]
pub extern "C" fn output_len() -> usize {
    GAME.with_borrow(|game| game.output.len())
}

#[no_mangle]
pub extern "C" fn dispatch(opcode: u32, value: u32) -> u32 {
    GAME.with_borrow_mut(|game| {
        game.output.clear();
        match game.dispatch(opcode, value) {
            Ok(()) => 0,
            Err(message) => {
                game.output = message.into_bytes();
                1
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_in_progress_and_rejects_invalid_data_without_replacing_state() {
        let mut game = Game::default();
        game.dispatch(3, 10000).unwrap();
        game.dispatch(1, 305000).unwrap();
        game.dispatch(7, 0).unwrap();
        let bytes = game.output.clone();
        let before = game.factory.view();
        assert_eq!(before["press_progress_ms"], 5000);
        game.dispatch(9, 0).unwrap();
        game.input[..bytes.len()].copy_from_slice(&bytes);
        game.dispatch(8, bytes.len() as u32).unwrap();
        assert_eq!(game.factory.view(), before);
        assert!(game.dispatch(8, 0).is_err());
        assert!(game.dispatch(8, SAVE_LIMIT as u32 + 1).is_err());
        assert_eq!(game.factory.view(), before);
    }
}
