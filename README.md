# J-NOX TEE

English · [한국어](README.ko.md)

J-NOX TEE is a planned Rust firmware runtime for the secure world of an Arm AArch64 system. Its first client is the J-NOX real-time operating system. Its first service returns the J-NOX TEE interface version as public integers. [J-NOX operating system](https://github.com/Romanof123/JNOX)

**Status.** This repository contains the design and acceptance criteria. Firmware implementation, QEMU execution, independent verification and physical-board work are pending.

## First milestone

On a single-core QEMU `virt` machine with TrustZone enabled, J-NOX will request the interface version from the non-secure kernel. The EL3 monitor will select the secure payload. The TEE at Secure EL1 will validate the scalar arguments and return the version through the monitor. Shared buffers, keys and trusted applications are outside this milestone.

Acceptance requires a recorded world transition, exact return values for valid and rejected calls, preservation of unrelated state, and a bounded call path. The plan assigns responsibility for faults and defines what an independent reviewer must observe. [Design and verification plan](docs/design-verification.md) · [J-NOX integration issue #509](https://github.com/Romanof123/JNOX/issues/509)

## Compatibility

The first milestone defines a small, versioned J-NOX interface. Later design reviews may select individual GlobalPlatform Client API and Internal Core API operations or an OP-TEE interoperability profile. Each selected operation will need its own contract and tests. Hardware qualification and any certification assessment require a named product and independent evidence.
