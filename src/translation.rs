//! CPU capability planning, deliberately separate from Android runtime services.

use crate::Abi;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TranslationTarget {
    pub host: Abi,
    pub guest: Abi,
}

pub const X86_64_TO_ARM64: TranslationTarget = TranslationTarget {
    host: Abi::X86_64,
    guest: Abi::Arm64,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Workload {
    SyntheticLinuxElf,
    AndroidApplication,
}

/// Planning-only capability interface for replaceable CPU translation backends.
/// An implementation does not give the Android loader permission to launch a package.
pub trait CpuBackend {
    fn name(&self) -> &'static str;
    fn supports(&self, target: TranslationTarget, workload: Workload) -> bool;
}

/// QEMU user-mode was verified with authored Linux ELF fixtures. It is not an
/// Android app backend: DDB must supply the Android runtime separately.
pub struct QemuUserProof;

impl CpuBackend for QemuUserProof {
    fn name(&self) -> &'static str {
        "QEMU user-mode (synthetic proof only)"
    }

    fn supports(&self, target: TranslationTarget, workload: Workload) -> bool {
        target == X86_64_TO_ARM64 && workload == Workload::SyntheticLinuxElf
    }
}
