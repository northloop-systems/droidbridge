use droidbridge::{
    Abi, Report, RuntimeRequirement,
    launch::{Gate, ManagedRoute, assess_application},
    translation::X86_64_TO_ARM64,
};

#[test]
fn app_readiness_reports_deferrals_and_does_not_promote_a_proof_backend() {
    let mut report = Report::default();
    report.has_dex = true;
    report.inspected_apks.push("base.apk".into());
    report.deferred_apks.push("asset-pack.apk".into());
    report.libraries.entry(Abi::Arm64).or_default().insert("libfixture.so".into());
    let current = assess_application(&report);
    assert_eq!(current.requirement, Some(RuntimeRequirement::Translate(X86_64_TO_ARM64)));
    assert_eq!(current.managed_options, [ManagedRoute::DirectDex, ManagedRoute::DexToHostJvm]);
    assert_eq!(current.blockers, [
        Gate::SplitInspection, Gate::PackageIdentity, Gate::CpuApplication,
        Gate::ManagedActivity, Gate::AndroidNativeServices, Gate::RuntimeContainment,
    ]);
    assert!(current.unsupported.is_none());
}

#[test]
fn managed_or_native_classification_does_not_verify_application_identity() {
    let mut report = Report::default();
    report.has_dex = true;
    report.inspected_apks.push("base.apk".into());
    let current = assess_application(&report);
    assert_eq!(current.requirement, Some(RuntimeRequirement::ManagedAndroid));
    assert!(current.blockers.contains(&Gate::PackageIdentity));
    assert!(current.blockers.contains(&Gate::ManagedActivity));
    assert!(!current.blockers.contains(&Gate::CpuApplication));
    report.libraries.entry(Abi::X86_64).or_default().insert("libfixture.so".into());
    assert_eq!(assess_application(&report).requirement, Some(RuntimeRequirement::NativeX86_64));
    assert!(assess_application(&report).blockers.contains(&Gate::RuntimeContainment));
}
