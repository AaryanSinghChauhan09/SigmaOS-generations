# SigmaOS-generations

SigmaOS component: **generations** — immutable system generations (NixOS-inspired). Every system state change produces a new Generation recording label, state hash, and timestamp. Activation is an atomic `active` pointer swap; rollback re-activates an older generation; GC keeps the active generation plus N newest. Single JSON doc, atomic tmp+rename writes.

## Structure

- `src/lib.rs` — library implementation
- `src/main.rs` — CLI entry point
- `docs/` — architecture, principles, testing, security docs

## License

GPL-3.0-or-later
## Documentation

Wiki documentation is available in the SigmaOS Wiki Staging repository:

- [SigmaOS Wiki Staging](https://github.com/AaryanSinghChauhan09/sigmaos-wiki-staging#SigmaOS-generations) - Full Wiki documentation for all SigmaOS components

## See Also

Related SigmaOS **Package Management** repositories:

- [SigmaOS-build-system](https://github.com/AaryanSinghChauhan09/SigmaOS-build-system) — SigmaOS package build system
- [SigmaOS-ports](https://github.com/AaryanSinghChauhan09/SigmaOS-ports) — SigmaOS ports tree
- [SigmaOS-dkms](https://github.com/AaryanSinghChauhan09/SigmaOS-dkms) — SigmaOS dynamic kernel module support
- [SigmaOS-pkg-core](https://github.com/AaryanSinghChauhan09/SigmaOS-pkg-core) — SigmaOS package database & records
- [SigmaOS-pkg-solver](https://github.com/AaryanSinghChauhan09/SigmaOS-pkg-solver) — SigmaOS dependency solver
- [SigmaOS-update-system](https://github.com/AaryanSinghChauhan09/SigmaOS-update-system) — SigmaOS rolling-release update manager
- [SigmaOS-rollback](https://github.com/AaryanSinghChauhan09/SigmaOS-rollback) — SigmaOS transactional rollback manager
- [SigmaOS-atomic-root](https://github.com/AaryanSinghChauhan09/SigmaOS-atomic-root) — SigmaOS atomic root updates
- [SigmaOS-efi-boot](https://github.com/AaryanSinghChauhan09/SigmaOS-efi-boot) — SigmaOS EFI boot integration
- [SigmaOS-recovery-system](https://github.com/AaryanSinghChauhan09/SigmaOS-recovery-system) — SigmaOS snapshot & recovery utility
