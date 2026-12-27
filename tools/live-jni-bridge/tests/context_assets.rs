use ddb_fixture_jni::general as g;
#[test]
fn context_method_has_distinct_asset_capability_and_scalar_result() {
    let mut lines=["1 1","sample/Activity","0 I read (Landroid/content/Context;)I"].into_iter();
    let plan=g::Plan::read(|buf| {let line=lines.next()?.as_bytes();buf[..line.len()].copy_from_slice(line);Some(line.len())}).unwrap();
    let method=plan.methods[0];
    let mut scratch=[0;g::MAX_DESCRIPTOR];
    assert_eq!(method.descriptor(&plan,&mut scratch).unwrap(),g::CONTEXT_DESCRIPTOR);
    assert!(g::asset_signature(method.signature));
    assert!(!g::primitive_signature(method.signature));
    for (text,valid) in [
        ("0 0 0 8 0 1 0 0",true),
        ("0 0 0 8 32 0 0 0",true),
        ("0 0 0 8 32 1 0 0",false),
        ("0 0 0 8 1 0 0 0",false),
        ("0 0 0 7 32 0 0 0",false),
        ("0 0 0 1 32 0 0 0",false),
        ("1 0 0 8 32 0 0 0",false),
    ]{
        let packet=g::Call::parse(text.as_bytes().split(|&b|b==b' ')).unwrap();
        assert_eq!(method.valid_packet(packet,1),valid,"{text}");
    }
    assert!(g::result_valid(method.signature,i32::MIN as i64));
    assert!(!g::result_valid(method.signature,i64::MAX));
}
