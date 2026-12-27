// Compile against the production shared JNI ABI library, rather than a
// separate test implementation. Actual signed render/asset calls exercise
// the host and ARM64 dispatch independently.
use ddb_fixture_jni::general as g;

fn packet(line: &str) -> Option<g::Call> {
    g::Call::parse(line.as_bytes().split(|&b| b == b' '))
}

#[test]
fn reflection_requires_exact_descriptor_and_scoped_operations() {
    assert_eq!(g::SIGNATURES[g::REFLECTION], b"(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;\0");
    for line in ["-9223372036854775808 0 -1 8 32 0 0 0", "0 3 16 8 32 0 0 0"] {
        let call = packet(line).unwrap();
        for signature in 0..g::SIGNATURES.len() {
            assert_eq!(call.valid(signature, 1), signature == g::REFLECTION);
        }
    }
    for line in ["0 3 17 8 32 0 0 0", "0 3 -2 8 32 0 0 0", "0 4 0 8 32 0 0 0",
                 "0 3 0 8 32 1 0 0", "0 3 0 8 32 0 1 0", "0 3 0 8 32 0 0 0 4"] {
        assert!(!packet(line).unwrap().valid(g::REFLECTION, 1));
    }
    for line in ["RS00", "RC30", "RE4f", "RM32", "RD50", "RZ00"] {
        assert!(g::reflection_command(line.as_bytes()).is_some());
    }
    for line in ["RM33", "RM21", "RC00", "RD00", "RE50", "RE4g", "RZ01", "RZ10 x", "RX10"] {
        assert!(g::reflection_command(line.as_bytes()).is_none());
    }
}

#[test]
fn four_scalar_arguments_are_width_and_descriptor_checked() {
    let wide = packet("9223372036854775807 -1 0 0 32 0 0 0 -9223372036854775808").unwrap();
    assert_eq!(wide.trailing_scalar(), Some(i64::MIN));
    assert!(wide.valid(41, 1));
    assert!(!wide.valid(40, 1));
    let ints = packet("-2147483648 0 42 0 32 0 0 0 2147483647").unwrap();
    assert!(ints.valid(40, 1));
    for signature in 0..40 { assert!(!ints.valid(signature, 1)); }
    for signature in [40, 41] {
        assert!(!packet("0 0 0 0 32 0 0 0").unwrap().valid(signature, 1));
        assert!(!packet("1 2 3 4 32 0 0 0 1").unwrap().valid(signature, 1));
        assert!(!g::result_valid(signature, 1));
    }
    for index in 0..4 {
        let mut args = [0i64; 4];
        args[index] = i64::from(i32::MAX) + 1;
        let [a, b, c, d] = args;
        let call = packet(&format!("{a} {b} {c} 0 32 0 0 0 {d}")).unwrap();
        assert!(!call.valid(40, 1));
        assert!(call.valid(41, 1));
    }
    assert!(packet("1 2 3 0 32 0 0 0 4 5").is_none());
}

#[test]
fn exact_service_capabilities_and_result_types() {
    for signature in 0..g::SIGNATURES.len() {
        assert_eq!(g::surface_signature(signature), matches!(signature, 22 | 36..=38));
        assert_eq!(g::asset_signature(signature), matches!(signature, 29 | 35));
    }
    for signature in 35..=37 {
        assert!(g::result_valid(signature, 0));
        assert!(!g::result_valid(signature, 1));
    }
    assert!(g::result_valid(38, 0));
    assert!(g::result_valid(38, 1));
    assert!(!g::result_valid(38, 2));
    assert!(!g::result_valid(38, -1));
}

#[test]
fn surface_argument_is_not_geometry_and_cannot_escape_descriptor() {
    let plain = packet("7 40 30 4 32 0 0 0").unwrap();
    assert!(plain.valid(22, 1) && plain.valid(36, 1));
    assert!(!plain.valid(37, 1) && !plain.valid(38, 1));
    for value in [i32::MIN, 0, i32::MAX] {
        let extended = packet(&format!("7 40 30 4 32 0 0 0 {value}")).unwrap();
        assert_eq!(extended.args, [7, 40, 30]);
        assert_eq!(extended.surface_int, Some(value));
        assert!(extended.valid(37, 1) && extended.valid(38, 1));
        assert!(!extended.valid(22, 1) && !extended.valid(36, 1));
        assert!(!extended.valid(35, 1) && !extended.valid(17, 1));
    }
    assert!(packet("7 40 30 4 32 0 0 0 2147483648").is_none());
    assert!(packet("7 40 30 4 32 0 0 0 -2147483649").is_none());
    assert!(packet("7 40 30 4 32 0 0 0 0 0").is_none());
    assert!(!packet("0 40 30 4 32 0 0 0 7").unwrap().valid(38, 1));
    assert!(!packet("7 129 30 4 32 0 0 0 7").unwrap().valid(37, 1));
    assert!(!packet("7 40 30 1 32 0 0 0 7").unwrap().valid(37, 1));
    assert!(!packet("7 40 30 4 32 1 0 0 7").unwrap().valid(38, 1));
}

#[test]
fn asset_void_requires_same_identity_contract() {
    let admitted = packet("0 0 0 7 32 0 0 0").unwrap();
    assert!(admitted.valid(29, 1) && admitted.valid(35, 1));
    let null = packet("0 0 0 1 32 0 0 0").unwrap();
    assert!(!null.valid(29, 1) && !null.valid(35, 1));
    assert!(!packet("1 0 0 7 32 0 0 0").unwrap().valid(35, 1));
    assert!(!packet("0 0 0 7 32 0 0 0 1").unwrap().valid(35, 1));
}
