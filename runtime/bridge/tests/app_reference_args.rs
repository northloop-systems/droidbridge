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
        "1 1\napp/Owner\n0 I take (Lapp/Owner;Lapp/Owner;)V\n",
        "1 1\napp/Owner\n0 I take ([Lapp/Owner;)V\n",
        "1 1\napp/Owner\n0 S take (Lapp/Owner;)Lapp/Owner;\n",
    ] {
        assert!(plan(invalid).is_none(), "admitted invalid plan: {invalid:?}");
    }
    let owner = format!("{}/{}/{}/{}", "a".repeat(64), "b".repeat(64), "c".repeat(64), "T".repeat(45));
    let source = format!("1 1\n{owner}\n0 I {} (L{owner};)V\n", "t".repeat(64));
    assert!(plan(&source).is_some());
}
