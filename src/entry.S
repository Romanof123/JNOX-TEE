// EL3 enters masked S-EL1 with x0..x7 holding the unmodified request.
.section .text.entry,"ax"
.global tee_entry
.type tee_entry, %function
tee_entry:
    msr daifset, #15
    msr spsel, #1
    mov x9, #0x0e020000
    mov sp, x9
    adr x9, tee_vectors
    msr vbar_el1, x9
    isb
    movz w9, #0x4a00
    movk w9, #0xc300, lsl #16
    cmp x0, x9
.if {storage_bench}
    b.ne tee_storage_route
.else
    b.ne tee_exception_park
.endif
    b tee_dispatch
.size tee_entry, . - tee_entry

.section .text.completion,"ax"
.global tee_return_smc, tee_complete_smc
.type tee_return_smc, %function
tee_return_smc:
tee_complete_smc:
    smc #0
    b tee_exception_park
.size tee_return_smc, . - tee_return_smc

.section .text.arch,"ax"
.type tee_dispatch, %function
tee_dispatch:
    bl tee_version
tee_return_pair:
    mov x2, x1
    mov x1, x0
    mov x3, xzr
    mov x4, xzr
    movz w0, #0x4a01
    movk w0, #0xc300, lsl #16
    b tee_return_smc
.size tee_dispatch, . - tee_dispatch

.if {storage_bench}
.type tee_storage_route, %function
tee_storage_route:
    // x9 still contains the full-width VERSION ID from tee_entry.
    add x9, x9, #0x10
    sub x10, x0, x9
    cmp x10, #3
    b.hi tee_exception_park
    bl tee_storage_call
    b tee_return_pair
.size tee_storage_route, . - tee_storage_route

// Fixed single-core Secure RAM, cold-zeroed by QEMU before boot. The
// monitor serializes non-nested calls. The secure stack descends from 0x0e020000.
.global tee_storage_state
.set tee_storage_state, {storage_state_address}
.endif

.global tee_panic_park, tee_exception_park
.type tee_panic_park, %function
tee_panic_park:
    b tee_exception_park
.size tee_panic_park, . - tee_panic_park
.type tee_exception_park, %function
tee_exception_park:
    msr daifset, #15
    smc #1
1:  wfe
    b 1b
.size tee_exception_park, . - tee_exception_park

.section .tee_vectors,"ax"
.balign 2048
.global tee_vectors
tee_vectors:
.rept 16
    b tee_exception_park
    .space 124, 0
.endr
.size tee_vectors, . - tee_vectors
