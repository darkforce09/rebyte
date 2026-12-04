use super::*;

fn int(bits: u32) -> Slot {
    Slot {
        kind: SlotKind::Int,
        bits,
    }
}

#[test]
fn constructors_take_this_and_return_nothing() {
    let parsed = Signature::parse("public: __cdecl Ref10::Ref10(void) __ptr64").expect("parse");
    assert_eq!(
        parsed.result,
        Slot {
            kind: SlotKind::None,
            bits: 0
        }
    );
    assert_eq!(parsed.slots, vec![int(64)]);
}

#[test]
fn members_take_this_first() {
    let parsed = Signature::parse(
        "public: void __cdecl Transform::operator=(struct Transform const & __ptr64) __ptr64",
    )
    .expect("parse");
    assert_eq!(
        parsed.result,
        Slot {
            kind: SlotKind::None,
            bits: 0
        }
    );
    assert_eq!(parsed.slots, vec![int(64), int(64)]);
}

#[test]
fn free_functions_have_no_this() {
    let parsed =
        Signature::parse("void * __ptr64 __cdecl operator new(unsigned __int64,void * __ptr64)")
            .expect("parse");
    assert_eq!(parsed.result, int(64));
    assert_eq!(parsed.slots, vec![int(64), int(64)]);
}

#[test]
fn aggregates_travel_by_hidden_pointer() {
    let parsed = Signature::parse("public: struct Transform __cdecl Maker::make(int) __ptr64")
        .expect("parse");
    assert_eq!(parsed.result, int(64));
    assert_eq!(parsed.slots, vec![int(64), int(64), int(32)]);
}

#[test]
fn scalars_keep_their_widths() {
    let parsed = Signature::parse("float __cdecl mix(float,double,char)").expect("parse");
    assert_eq!(
        parsed.result,
        Slot {
            kind: SlotKind::Float,
            bits: 32
        }
    );
    assert_eq!(
        parsed.slots,
        vec![
            Slot {
                kind: SlotKind::Float,
                bits: 32
            },
            Slot {
                kind: SlotKind::Float,
                bits: 64
            },
            int(8),
        ]
    );
}

#[test]
fn commas_inside_templates_do_not_split() {
    let parsed = Signature::parse("public: __cdecl Ref10::Ref10(struct Ref10 && __ptr64) __ptr64")
        .expect("parse");
    assert_eq!(parsed.slots, vec![int(64), int(64)]);
}

#[test]
fn non_functions_do_not_parse() {
    assert!(Signature::parse("const IFoo::`vftable'").is_none());
    assert!(Signature::parse("`string'").is_none());
    assert!(Signature::parse("").is_none());
}

#[test]
fn pointer_to_pointer_params_cap_stack_stub_writes_at_8_bytes() {
    let parsed = Signature::parse(
        "__int64 __cdecl FUN_140141280(void * __ptr64,char const * __ptr64 * __ptr64,float * __ptr64,void * __ptr64 & __ptr64)",
    )
    .expect("parse");
    assert_eq!(parsed.stack_write_caps, vec![24, 8, 24, 8]);
}

fn sizes() -> ObjectSizes {
    let mut sizes = ObjectSizes::default();
    sizes.note("Vector3", 12, false);
    sizes.note("Entity", 16, true);
    sizes.note("Empty", 1, false);
    sizes.note("Matrix4", 48, false);
    sizes.note("AutoArray<int,MemAllocD>", 16, false);
    sizes.note("Outer::Inner", 8, false);
    sizes
}

fn caps(declaration: &str, sizes: &ObjectSizes) -> Vec<u8> {
    Signature::parse_sized(declaration, sizes)
        .expect("parse")
        .stack_write_caps
}

#[test]
fn a_pointer_to_a_small_object_bounds_the_write_by_its_size() {
    let declaration = "void __cdecl FUN_140eece70(struct Vector3 * __ptr64,\
        struct Vector3 const & __ptr64,struct Vector3 && __ptr64,\
        class AutoArray<int,class MemAllocD> & __ptr64,struct Matrix4 * __ptr64,float * __ptr64,\
        struct Vector3 * __ptr64 * __ptr64)";
    assert_eq!(caps(declaration, &sizes()), vec![12, 12, 12, 16, 24, 24, 8]);
    // Without the sizes every object takes the widest write.
    assert_eq!(
        caps(declaration, &ObjectSizes::default()),
        vec![24, 24, 24, 24, 24, 24, 8]
    );
}

#[test]
fn virtual_functions_or_a_single_byte_leave_a_pointer_unbounded() {
    let declaration = "void __cdecl f(class Entity * __ptr64,struct Empty & __ptr64)";
    assert_eq!(caps(declaration, &sizes()), vec![24, 24]);
}

#[test]
fn an_object_by_value_is_written_at_exactly_its_size() {
    // `this` of a class that is not known, the hidden result, then the three objects.
    let declaration = "public: struct Vector3 const __cdecl Maker::make(struct Vector3,\
        class Entity,struct Empty) __ptr64";
    assert_eq!(caps(declaration, &sizes()), vec![24, 12, 12, 16, 1]);
    // The result and the two larger objects travel as the address of one object for certain;
    // an object of one byte may travel in a register.
    let by_value = |declaration: &str, sizes: &ObjectSizes| {
        Signature::parse_sized(declaration, sizes)
            .expect("parse")
            .by_value
    };
    assert_eq!(
        by_value(declaration, &sizes()),
        vec![false, true, true, true, false]
    );
    // Neither does one of eight bytes, nor a vector type of the processor, nor a type whose
    // size is not known; and behind a pointer or a reference an array may stand.
    let mut known = sizes();
    known.note("__m128", 16, false);
    let others = "union __m128 __cdecl f(struct Outer::Inner,union __m128,struct Unknown,\
        struct Vector3 * __ptr64,struct Vector3 & __ptr64)";
    assert_eq!(by_value(others, &known), vec![false; 6]);
}

#[test]
fn a_member_writes_no_further_than_its_class_reaches() {
    let sizes = sizes();
    let of = |declaration: &str| caps(declaration, &sizes);
    assert_eq!(
        of("public: void __cdecl Vector3::Normalize(void) __ptr64"),
        vec![12]
    );
    assert_eq!(
        of("public: void __cdecl AutoArray<int,class MemAllocD>::Clear(void) __ptr64"),
        vec![16]
    );
    assert_eq!(
        of("public: int __cdecl Outer::Inner::Get(int)const __ptr64"),
        vec![8, 24]
    );
    assert_eq!(
        of("public: virtual void __cdecl Entity::Move(void) __ptr64"),
        vec![24]
    );
    assert_eq!(
        of("public: void __cdecl Empty::Touch(void) __ptr64"),
        vec![24]
    );
    assert_eq!(
        of("public: static void __cdecl Vector3::Make(struct Vector3 * __ptr64)"),
        vec![12]
    );
}

#[test]
fn two_types_of_one_name_that_differ_bound_nothing() {
    for (first, second) in [((8, false), (16, false)), ((8, false), (8, true))] {
        let mut sizes = ObjectSizes::default();
        sizes.note("Pair", first.0, first.1);
        sizes.note("struct Pair", second.0, second.1);
        // A third note of the first type does not make the name known again.
        sizes.note("Pair", first.0, first.1);
        let declaration = "void __cdecl f(struct Pair * __ptr64,struct Pair)";
        assert_eq!(caps(declaration, &sizes), vec![24, 24]);
    }
    let mut same = ObjectSizes::default();
    same.note("Pair", 8, false);
    same.note("struct Pair", 8, false);
    assert_eq!(
        caps("void __cdecl f(struct Pair * __ptr64)", &same),
        vec![8]
    );
}
