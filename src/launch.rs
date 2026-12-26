//! Read-only app launch eligibility. CPU classification is not runtime admission.

use crate::{plan, Plan, Report, RuntimeRequirement};

/// A managed route is a runtime choice. Both require the Android framework
/// classes and JNI/native contracts used by the target Activity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ManagedRoute {
    DirectDex,
    DexToHostJvm,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gate {
    SplitInspection,
    PackageIdentity,
    ManagedActivity,
    CpuApplication,
    AndroidNativeServices,
    RuntimeContainment,
}

impl Gate {
    pub const fn description(self) -> &'static str {
        match self {
            Self::SplitInspection => "one or more original splits were deferred; retain every split and verify package content",
            Self::PackageIdentity => "verify signing, base/split membership, launch component and required assets",
            Self::ManagedActivity => "no verified managed backend for this Activity and its framework classes",
            Self::CpuApplication => "the required instruction translation is only proven for authored fixtures",
            Self::AndroidNativeServices => "native JNI, graphics, asset and audio/media contracts are not verified for this app",
            Self::RuntimeContainment => "production offline resource and input containment is not verified for this app",
        }
    }
}

/// Result from the actual inspected package plus the backend DDB currently has.
/// Deliberately lacks an executable selection, so fixed local development
/// fixtures cannot be mistaken for a production app route.
#[must_use]
#[derive(Debug, Eq, PartialEq)]
pub struct LaunchPlan {
    pub requirement: Option<RuntimeRequirement>,
    pub managed_options: &'static [ManagedRoute],
    pub blockers: Vec<Gate>,
    pub unsupported: Option<&'static str>,
}

pub fn assess_application(report: &Report) -> LaunchPlan {
    let mut blockers = Vec::with_capacity(6);
    if !report.deferred_apks.is_empty() {
        blockers.push(Gate::SplitInspection);
    }
    let (requirement, unsupported) = match plan(report) {
        Plan::Candidate(required) | Plan::ReviewRequired(required) => (Some(required), None),
        Plan::Refused(reason) => (None, Some(reason)),
    };
    blockers.push(Gate::PackageIdentity);
    if matches!(requirement, Some(RuntimeRequirement::Translate(_))) {
        blockers.push(Gate::CpuApplication);
    }
    blockers.extend([Gate::ManagedActivity, Gate::AndroidNativeServices, Gate::RuntimeContainment]);
    LaunchPlan {
        requirement,
        managed_options: &[ManagedRoute::DirectDex, ManagedRoute::DexToHostJvm],
        blockers,
        unsupported,
    }
}
