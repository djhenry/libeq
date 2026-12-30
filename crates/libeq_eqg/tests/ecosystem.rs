use libeq_eqg::ecosystem::{self, ParseError, Part, RecordKind as K};

#[test]
fn records_preserve_order_spelling_offsets_and_opaque_suffix() {
    let bytes = b" \r\n*TEXTUREPART\r\n\t*LAYER soil\r\n*DETAILMAP bark.dds\t*DETAILMAP raw\xff
*CHILDLAYER ridge *NORMALREPEAT\n+005.0\r\n*END_CHILDLAYER *END_LAYER *END_TEXTUREPART
*FLORAPART *LAYER sprouts *FLORA stem *TEXTURELAYER soil *MINALPHA 8 *END_LAYER *END_FLORAPART
*OBJECTPART *LAYER rocks *OBJECT pebble *DENSITY 1.e0 *END_LAYER *END_OBJECTPART\0opaque\0";
    let doc = ecosystem::parse(bytes).unwrap();
    assert_eq!(doc.source().as_ptr(), bytes.as_ptr());
    assert_eq!(doc.nul_offset(), Some(bytes.len() - 8));
    assert_eq!(doc.trailing_data(), Some(b"opaque\0".as_slice()));
    let records: Vec<_> = doc.records().collect();
    assert_eq!(
        records.iter().map(|record| record.kind).collect::<Vec<_>>(),
        [
            K::BeginPart(Part::Texture),
            K::BeginLayer,
            K::Property,
            K::Property,
            K::BeginChildLayer,
            K::Property,
            K::EndChildLayer,
            K::EndLayer,
            K::EndPart(Part::Texture),
            K::BeginPart(Part::Flora),
            K::BeginLayer,
            K::Property,
            K::Property,
            K::Property,
            K::EndLayer,
            K::EndPart(Part::Flora),
            K::BeginPart(Part::Object),
            K::BeginLayer,
            K::Property,
            K::Property,
            K::EndLayer,
            K::EndPart(Part::Object)
        ]
    );
    let valued: Vec<_> = records.iter().filter_map(|record| record.value).collect();
    assert_eq!(
        valued.iter().map(|token| token.bytes).collect::<Vec<_>>(),
        [
            b"soil".as_slice(),
            b"bark.dds",
            b"raw\xff",
            b"ridge",
            b"+005.0",
            b"sprouts",
            b"stem",
            b"soil",
            b"8",
            b"rocks",
            b"pebble",
            b"1.e0"
        ]
    );
    assert_eq!(records[0].key.byte_offset, 3);
    assert_eq!(records[0].key.raw, b"*TEXTUREPART\r");
    assert_eq!(valued[4].raw, b"+005.0\r");
    for token in records.iter().map(|r| r.key).chain(valued) {
        let start = token.byte_offset;
        assert_eq!(token.raw, &bytes[start..start + token.raw.len()]);
        assert_eq!(token.bytes.as_ptr(), bytes[start..].as_ptr());
    }
    assert_eq!(doc.records().collect::<Vec<_>>(), records);
}

#[test]
fn completed_empty_and_repeated_parts_remain_in_source_order() {
    let bytes =
        b"*FLORAPART *END_FLORAPART *TEXTUREPART *END_TEXTUREPART *FLORAPART *END_FLORAPART";
    let doc = ecosystem::parse(bytes).unwrap();
    assert_eq!(doc.nul_offset(), None);
    assert_eq!(doc.trailing_data(), None);
    assert_eq!(
        doc.records().map(|r| r.kind).collect::<Vec<_>>(),
        [
            K::BeginPart(Part::Flora),
            K::EndPart(Part::Flora),
            K::BeginPart(Part::Texture),
            K::EndPart(Part::Texture),
            K::BeginPart(Part::Flora),
            K::EndPart(Part::Flora)
        ]
    );
}

#[test]
fn lexer_consumes_declared_values_even_if_they_look_like_keys() {
    let doc = ecosystem::parse(
        b"*TEXTUREPART *LAYER *END_LAYER *COVERMAP *END_TEXTUREPART *END_LAYER *END_TEXTUREPART\0",
    )
    .unwrap();
    assert_eq!(
        doc.records().nth(1).unwrap().value.unwrap().bytes,
        b"*END_LAYER"
    );
    assert_eq!(
        doc.records().nth(2).unwrap().value.unwrap().bytes,
        b"*END_TEXTUREPART"
    );
    assert_eq!(doc.trailing_data(), Some(b"".as_slice()));
}

#[test]
fn malformed_blocks_and_wrong_scope_are_rejected() {
    assert_eq!(
        ecosystem::parse(b" \r\n\0*TEXTUREPART").unwrap_err(),
        ParseError::Empty
    );
    assert_eq!(
        ecosystem::parse(b"*TEXTUREPART *LAYER ground *DETAILMAP").unwrap_err(),
        ParseError::MissingValue { offset: 27 }
    );
    assert_eq!(
        ecosystem::parse(b"*TEXTUREPART *LAYER ground\0*END_LAYER").unwrap_err(),
        ParseError::Unclosed {
            expected: "*END_LAYER",
            offset: 26
        }
    );
    for bytes in [
        b"*TEXTUREPART *END_OBJECTPART".as_slice(),
        b"*FLORAPART *LAYER grass *CHILDLAYER detail *END_LAYER *END_FLORAPART",
        b"*OBJECTPART *LAYER rock *NORMALREPEAT 2 *END_LAYER *END_OBJECTPART",
        b"*TEXTUREPART *LAYER soil *UNKNOWN token *END_LAYER *END_TEXTUREPART",
        b"*texturepart *END_TEXTUREPART",
    ] {
        assert!(matches!(
            ecosystem::parse(bytes),
            Err(ParseError::UnexpectedDirective { .. })
        ));
    }
}

#[test]
fn object_relationships_preserve_targets_and_distance_tokens() {
    let bytes = b"*OBJECTPART *LAYER ground *RELATIONSHIP canopy\r\n\
        *MINDISTANCE 0 *MAXDISTANCE +1.50 *END_RELATIONSHIP \
        *RELATIONSHIP trunk *MINDISTANCE .2 *MAXDISTANCE 2e0 *END_RELATIONSHIP \
        *OBJECT stone *END_LAYER *END_OBJECTPART";
    let doc = ecosystem::parse(bytes).unwrap();
    let records: Vec<_> = doc.records().collect();
    let actual: Vec<_> = records[2..11]
        .iter()
        .map(|r| (r.kind, r.key.bytes, r.value.map(|v| v.bytes)))
        .collect();
    assert_eq!(
        actual,
        [
            (
                K::BeginRelationship,
                b"*RELATIONSHIP".as_slice(),
                Some(b"canopy".as_slice())
            ),
            (K::Property, b"*MINDISTANCE", Some(b"0")),
            (K::Property, b"*MAXDISTANCE", Some(b"+1.50")),
            (K::EndRelationship, b"*END_RELATIONSHIP", None),
            (K::BeginRelationship, b"*RELATIONSHIP", Some(b"trunk")),
            (K::Property, b"*MINDISTANCE", Some(b".2")),
            (K::Property, b"*MAXDISTANCE", Some(b"2e0")),
            (K::EndRelationship, b"*END_RELATIONSHIP", None),
            (K::Property, b"*OBJECT", Some(b"stone")),
        ]
    );
    let target = records[2].value.unwrap();
    assert_eq!(target.raw, b"canopy\r");
    assert_eq!(&bytes[target.byte_offset..][..target.raw.len()], target.raw);
}

#[test]
fn relationship_scope_and_end_are_checked() {
    for bytes in [
        b"*OBJECTPART *RELATIONSHIP canopy".as_slice(),
        b"*FLORAPART *LAYER ground *RELATIONSHIP canopy",
        b"*TEXTUREPART *LAYER ground *RELATIONSHIP canopy",
        b"*OBJECTPART *LAYER ground *MINDISTANCE 0",
        b"*OBJECTPART *LAYER ground *RELATIONSHIP canopy *DENSITY 1",
        b"*OBJECTPART *LAYER ground *RELATIONSHIP canopy *RELATIONSHIP trunk",
        b"*OBJECTPART *LAYER ground *RELATIONSHIP canopy *END_LAYER",
    ] {
        assert!(matches!(
            ecosystem::parse(bytes),
            Err(ParseError::UnexpectedDirective { .. })
        ));
    }
    let missing = b"*OBJECTPART *LAYER ground *RELATIONSHIP";
    assert_eq!(
        ecosystem::parse(missing).unwrap_err(),
        ParseError::MissingValue {
            offset: missing.len() - b"*RELATIONSHIP".len()
        }
    );
    let unclosed = b"*OBJECTPART *LAYER ground *RELATIONSHIP canopy *MINDISTANCE 0";
    assert_eq!(
        ecosystem::parse(unclosed).unwrap_err(),
        ParseError::Unclosed {
            expected: "*END_RELATIONSHIP",
            offset: unclosed.len()
        }
    );
}

#[test]
fn byte_limit_counts_original_input_including_the_suffix() {
    let bytes = b"*TEXTUREPART *END_TEXTUREPART\0opaque";
    assert!(ecosystem::parse_with_limit(bytes, bytes.len()).is_ok());
    assert_eq!(
        ecosystem::parse_with_limit(bytes, bytes.len() - 1).unwrap_err(),
        ParseError::ByteLimit {
            len: bytes.len(),
            limit: bytes.len() - 1
        }
    );
}
