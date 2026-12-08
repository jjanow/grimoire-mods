//! **The item bar's double-right arrow from 91 lands on 100** (docs/re/explore-screen.md, "Item bar"). The bar
//! shows 9 of the party's 100 item cells from a first-shown index (party +0x4C12). Its update 0x508FA0 moves
//! that index by 9 on the double-right arrow and takes 100 off only when the result is *above* 100
//! (`cmp [ebp-0xC], 100; jle` at 0x50911A), so from 91 it stores 100, one past the last cell. The drawing
//! (0x508900) and every later move take the index mod 100, so the bar looks and behaves as if at 0; the stored
//! value is out of range all the same. `item_bar_wrap` makes the test `jl`: 100 becomes 0.

use grim_runtime::ModCtx;

/// `cmp dword ptr [ebp-0xC], 0x64; jle +9` in the bar update 0x508FA0 (double-right arrow).
const WRAP_TEST: u32 = 0x0050_911A;
const WRAP_TEST_OLD: [u8; 6] = [0x83, 0x7D, 0xF4, 0x64, 0x7E, 0x09];
/// The same with `jl`: 100 and more wrap.
const WRAP_TEST_NEW: [u8; 6] = [0x83, 0x7D, 0xF4, 0x64, 0x7C, 0x09];

pub fn patch(ctx: &mut ModCtx) -> Result<(), String> {
    ctx.patch(WRAP_TEST, &WRAP_TEST_OLD, &WRAP_TEST_NEW)?;
    ctx.log("item bar: the double-right arrow wraps 100 to 0");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_jump_changes() {
        assert_eq!(WRAP_TEST_OLD[..4], WRAP_TEST_NEW[..4]);
        assert_eq!(WRAP_TEST_OLD[5], WRAP_TEST_NEW[5]);
        assert_eq!((WRAP_TEST_OLD[4], WRAP_TEST_NEW[4]), (0x7E, 0x7C));
    }
}
