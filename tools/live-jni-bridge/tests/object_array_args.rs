use ddb_fixture_jni::general as g;
fn plan(source:&str)->Option<g::Plan>{
    let mut lines=source.lines();
    let plan=g::Plan::read(|buf|{let line=lines.next()?.as_bytes();buf.get_mut(..line.len())?.copy_from_slice(line);Some(line.len())})?;
    if lines.next().is_some(){return None;}Some(plan)
}
fn packet(s:&str)->g::Call{g::Call::parse(s.as_bytes().split(|&b|b==b' ')).unwrap()}
#[test]
fn exact_ordinary_array_grammar_and_identity_canonicality(){
    let parsed=plan("2 2\napp/Owner\napp/Entry\n0 S read ([Lapp/Entry;)V\n0 I read ([Lapp/Owner;)Z\n").unwrap();
    let [one,two]=[parsed.methods[0],parsed.methods[1]];
    let mut descriptor=[0;g::MAX_DESCRIPTOR];
    assert_eq!(one.descriptor(&parsed,&mut descriptor).unwrap(),b"([Lapp/Entry;)V\0");
    assert_eq!(two.descriptor(&parsed,&mut descriptor).unwrap(),b"([Lapp/Owner;)Z\0");
    let normal=packet("4 0 0 9 1 0 0 0");
    assert!(one.valid_packet(normal,2));
    assert!(!two.valid_packet(normal,2));
    let mut out=[0;g::MAX_OBJECT_ARRAY];
    assert!(g::object_array_ids(&one,normal,b"02000205",&mut out).is_some());
    for invalid in [b"01000205",b"03000205",b"02000305",b"020002ff"]{
        assert!(g::object_array_ids(&one,normal,invalid,&mut out).is_none());
    }
    let owner=packet("3 0 0 9 0 0 0 0");
    assert!(two.valid_packet(owner,2));
    assert!(g::object_array_ids(&two,owner,b"010301",&mut out).is_some());
    assert!(g::object_array_ids(&two,owner,b"010302",&mut out).is_none());
    assert!(!one.valid_packet(packet("17 0 0 9 1 0 0 0"),2));
    assert!(one.valid_packet(packet("0 0 0 1 32 0 0 0"),2));
    assert!(!g::result_valid(g::OBJECT_ARRAY_BOOL,2));
    for invalid in ["([[Lapp/Owner;)V","([Ljava/lang/String;)V","([Lapp/Other;)V","([Lapp/Owner;Lapp/Owner;)V","([Lapp/Owner;)[Lapp/Owner;"]{
        assert!(plan(&format!("1 1\napp/Owner\n0 S read {invalid}\n")).is_none());
    }
}
