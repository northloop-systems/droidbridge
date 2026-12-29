use super::*;

#[test]
fn element_range_and_captured_attribute_bounds() {
    let mut p = Pipeline {
        current: 1,
        element: 2,
        ..Default::default()
    };
    p.buffers.insert(2, vec![99, 0, 1, 0, 2, 0]);
    p.buffers.insert(3, vec![0; 60]);
    p.attrs[1] = Attribute {
        enabled: true,
        buffer: 3,
        offset: 8,
        width: 12,
        stride: 20,
    };
    assert_eq!(p.validate(2, 0x1403, 2), Ok(()));
    assert_eq!(p.validate(2, 0x1403, 1), Err(OPERATION));
    assert_eq!(p.validate(3, 0x1403, 2), Err(OPERATION));
    assert_eq!(p.validate(1, 0x1401, 0), Err(OPERATION));
    assert_eq!(p.validate(1, 0x1405, 0), Err(OPERATION));
    p.buffers.insert(3, vec![0; 59]);
    assert_eq!(p.validate(2, 0x1403, 2), Err(OPERATION));
    p.attrs[1].enabled = false;
    assert_eq!(p.validate(2, 0x1403, 2), Ok(()));
}

#[test]
fn malformed_records_fail_before_dispatch() {
    for header in [
        [SOURCE, 1, 0, 0, 0, LIMIT as u32 + 1],
        [COMPILE, 1, 0, 0, 0, 1],
        [GEN, 0, 1, 0, 0, 0],
        [DATA, ARRAY, 0, 4, 0, 4],
    ] {
        let mut reply = Vec::new();
        let mut p = Pipeline::default();
        assert!(unsafe { p.request(header, &mut &[][..], &mut reply) }.is_err());
        assert!(reply.is_empty());
    }
}
