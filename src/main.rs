#![no_std]
#![no_main]

use core::arch::{asm, global_asm};
use core::panic::PanicInfo;
// Keep the separately compiled handler reachable from the architecture entry stub.
extern crate jnox_tee;

const STORAGE_STATE_ADDRESS: usize = 0x0e011000;
global_asm!(
    include_str!("entry.S"),
    storage_bench = const cfg!(feature = "storage-bench") as u8,
    storage_state_address = const STORAGE_STATE_ADDRESS,
);

#[cfg(feature = "storage-bench")]
#[no_mangle]
extern "C" fn tee_storage_call(
    fid: u64, x1: u64, x2: u64, x3: u64, x4: u64, x5: u64, x6: u64, x7: u64,
) -> jnox_tee::storage::Reply {
    use jnox_tee::storage::State;
    let now: u64;
    // The trusted monitor enters one masked S-EL1 call at a time. The cold-zero
    // RAM symbol is private, aligned and live for the whole boot. No NS addresses enter this path.
    unsafe {
        asm!("isb", "mrs {}, cntpct_el0", out(reg) now, options(nostack, preserves_flags));
        let state = &mut *(STORAGE_STATE_ADDRESS as *mut State);
        state.request(fid, x1, x2, x3 | x4 | x5 | x6 | x7, now)
    }
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    // The trusted entry installed the secure vectors. This terminal path needs no stack.
    unsafe { asm!("b tee_panic_park", options(noreturn, nostack, nomem)) }
}
