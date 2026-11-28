# SigmaOS-ports-tree

SigmaOS component: **ports-tree** — ports tree index (BSD-ports-inspired). Every ported package has a category-keyed directory with port.toml metadata, pkg-descr (DESCRIPTION + COMMENT), and MOVES relocation history. This crate is the index sigmaos-ports queries; build recipes live in the tree itself.

## Structure

- `src/lib.rs` — library implementation
- `src/main.rs` — CLI entry point
- `docs/` — architecture, principles, testing, security docs

## License

GPL-3.0-or-later
## Documentation

Wiki documentation is available in the SigmaOS Wiki Staging repository:

- [SigmaOS Wiki Staging](https://github.com/AaryanSinghChauhan09/sigmaos-wiki-staging#SigmaOS-ports-tree) - Full Wiki documentation for all SigmaOS components

## See Also

Related SigmaOS **Package Management** repositories:

- [SigmaOS-build-system](../SigmaOS-build-system/README.md) — SigmaOS package build system
- [SigmaOS-ports](../SigmaOS-ports/README.md) — SigmaOS ports tree
- [SigmaOS-dkms](../SigmaOS-dkms/README.md) — SigmaOS dynamic kernel module support
- [SigmaOS-pkg-core](../SigmaOS-pkg-core/README.md) — SigmaOS package database & records
- [SigmaOS-pkg-solver](../SigmaOS-pkg-solver/README.md) — SigmaOS dependency solver
- [SigmaOS-update-system](../SigmaOS-update-system/README.md) — SigmaOS rolling-release update manager
- [SigmaOS-rollback](../SigmaOS-rollback/README.md) — SigmaOS transactional rollback manager
- [SigmaOS-atomic-root](../SigmaOS-atomic-root/README.md) — SigmaOS atomic root updates
- [SigmaOS-efi-boot](../SigmaOS-efi-boot/README.md) — SigmaOS EFI boot integration
- [SigmaOS-recovery-system](../SigmaOS-recovery-system/README.md) — SigmaOS snapshot & recovery utility
