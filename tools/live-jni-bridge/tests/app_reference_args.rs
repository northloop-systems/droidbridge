use ddb_fixture_jni::general as g;

fn plan(source: &str) -> Option<g::Plan> {
    let mut lines = source.lines();
    let plan = g::Plan::read(|buffer| {
        let line = lines.next()?.as_bytes();
        buffer.get_mut(..line.len())?.copy_from_slice(line);
        Some(line.len())
    })?;
    if lines.next().is_some() { return None; }
    Some(plan)
}
fn packet(line: &str) -> g::Call {
    g::Call::parse(line.as_bytes().split(|&b| b == b' ')).unwrap()
}

#[test]
fn overloads_keep_exact_descriptors_and_reference_only_types() {
    let parsed = plan("3 3\napp/Owner\napp/Token\napp/Other\n0 S take (Lapp/Token;)V\n0 S take (Lapp/Other;)V\n0 I alias (Lapp/Owner;)Z\n").unwrap();
    let [one, two, alias] = [parsed.methods[0], parsed.methods[1], parsed.methods[2]];
    let mut descriptor = [0; g::MAX_DESCRIPTOR];
    assert_eq!(one.descriptor(&parsed, &mut descriptor).unwrap(), b"(Lapp/Token;)V\0");
    assert_eq!(two.descriptor(&parsed, &mut descriptor).unwrap(), b"(Lapp/Other;)V\0");
    assert_eq!(one.signature, g::APP_REF_VOID);
    assert_eq!(alias.signature, g::APP_REF_BOOL);
    assert!(one.valid_packet(packet("0 0 0 3 1 0 0 0"), 3));
    assert!(!two.valid_packet(packet("0 0 0 3 1 0 0 0"), 3));
    assert!(!one.valid_packet(packet("0 0 0 3 1 1 0 0"), 3));
    assert!(!one.valid_packet(packet("0 0 0 3 1 0 0 0 2"), 3));
    assert!(!alias.valid_packet(packet("0 0 0 3 1 1 0 0"), 3));
    assert!(alias.valid_packet(packet("0 0 0 3 0 1 0 0"), 3));
    assert!(alias.valid_packet(packet("0 0 0 1 32 0 0 0"), 3));
    assert!(!alias.valid_packet(packet("0 0 0 1 0 0 0 0"), 3));
    assert!(g::result_valid(g::APP_REF_VOID, 0));
    assert!(!g::result_valid(g::APP_REF_VOID, 1));
    assert!(g::result_valid(g::APP_REF_BOOL, 0));
    assert!(g::result_valid(g::APP_REF_BOOL, 1));
    assert!(!g::result_valid(g::APP_REF_BOOL, 2));
}

#[test]
fn unknown_reserved_unused_duplicate_or_nonexact_types_fail() {
    for invalid in [
        "1 1\napp/Owner\n0 S take (Lapp/Unknown;)V\n",
        "2 1\napp/Owner\njava/lang/Class\n0 S take (Ljava/lang/Class;)Z\n",
        "2 1\napp/Owner\napp/Other\n0 S take (Lapp/Owner;)V\n",
        "2 2\napp/Owner\napp/Token\n0 S take (Lapp/Token;)V\n0 I take (Lapp/Token;)V\n",
        "1 1\napp/Owner\n0 I take (Lapp/Owner;Lapp/Owner;Lapp/Owner;Lapp/Owner;)V\n",
        "1 1\napp/Owner\n0 I take ([Lapp/Owner;)V\n",
        "1 1\napp/Owner\n0 S take (Lapp/Owner;)Lapp/Owner;\n",
    ] {
        assert!(plan(invalid).is_none(), "admitted invalid plan: {invalid:?}");
    }
    let owner = format!("{}/{}/{}/{}", "a".repeat(64), "b".repeat(64), "c".repeat(64), "T".repeat(45));
    let source = format!("1 1\n{owner}\n0 I {} (L{owner};)V\n", "t".repeat(64));
    assert!(plan(&source).is_some());
}

#[test]
fn multi_reference_plan_and_canonical_aliases() {
    let parsed = plan("3 3\napp/Owner\napp/Token\napp/Other\n0 S take (Lapp/Token;Lapp/Token;)V\n0 I all (Lapp/Owner;Lapp/Other;Lapp/Other;)Z\n0 S take (Lapp/Token;Lapp/Other;)V\n").unwrap();
    let [pair, triple, mixed] = [parsed.methods[0], parsed.methods[1], parsed.methods[2]];
    let mut descriptor = [0; g::MAX_DESCRIPTOR];
    assert_eq!(pair.descriptor(&parsed, &mut descriptor).unwrap(), b"(Lapp/Token;Lapp/Token;)V\0");
    assert_eq!(mixed.descriptor(&parsed, &mut descriptor).unwrap(), b"(Lapp/Token;Lapp/Other;)V\0");
    assert_eq!(triple.descriptor(&parsed, &mut descriptor).unwrap(), b"(Lapp/Owner;Lapp/Other;Lapp/Other;)Z\0");
    for accepted in ["1 1 0", "1 2 0", "-1 2 0", "-1 -1 0"] {
        assert!(pair.valid_packet(packet(&format!("{accepted} 0 32 0 0 0")), 3));
    }
    for rejected in ["0 1 0", "2 2 0", "-1 1 0", "1 1 1", "-2 1 0"] {
        assert!(!pair.valid_packet(packet(&format!("{rejected} 0 32 0 0 0")), 3));
    }
    assert!(!mixed.valid_packet(packet("1 1 0 0 32 0 0 0"), 3));
    assert!(triple.valid_packet(packet("0 2 2 0 32 0 0 0"), 3));
    assert!(!triple.valid_packet(packet("0 2 1 0 32 0 0 0"), 3));
    assert!(!triple.valid_packet(packet("0 2 2 3 0 0 0 0"), 3));
    assert!(!g::result_valid(g::APP_REFS_3_BOOL, 2));
}

#[test]
fn string_payload_is_bounded_and_only_at_one_declared_slot() {
    let p = plan("2 2\napp/Owner\napp/Token\n0 I label (Ljava/lang/String;Lapp/Token;)Z\n0 S decorate (Lapp/Token;Ljava/lang/String;Lapp/Token;)V\n").unwrap();
    let [one, two] = [p.methods[0], p.methods[1]];
    assert_eq!(one.string_argument(), Some(0));
    assert_eq!(two.string_argument(), Some(1));
    let mut descriptor = [0; g::MAX_DESCRIPTOR];
    assert_eq!(two.descriptor(&p, &mut descriptor).unwrap(), b"(Lapp/Token;Ljava/lang/String;Lapp/Token;)V\0");
    assert!(two.valid_packet(packet("1 2 1 0 32 0 5 11"), 2));
    assert!(!two.valid_packet(packet("1 1 1 0 32 0 5 11"), 2));
    assert!(!two.valid_packet(packet("1 -1 1 0 32 0 5 11"), 2));
    assert!(two.valid_packet(packet("1 -1 1 0 32 0 0 0"), 2));
    assert!(!two.valid_packet(packet("1 2 1 0 32 0 2049 2049"), 2));
    assert!(plan("1 1\napp/Owner\n0 I pair (Ljava/lang/String;Ljava/lang/String;)V\n").is_none());
}
