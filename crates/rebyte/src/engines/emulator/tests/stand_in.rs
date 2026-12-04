//! Unit tests for which signature a stand-in call goes by.

use super::super::core::overrides::IndirectHint;
use super::super::core::stand_in_logic::passed_signature;
use crate::engines::binary::signature::Signature;

#[test]
fn a_declared_signature_gives_way_to_a_call_site_of_another_shape() {
    // What the address a seeded table entry holds is declared as: a member without arguments.
    let declared = Signature::parse(
        "public: virtual void __cdecl EntityType::FUN_14012c3a0_slot34(void) __ptr64",
    )
    .expect("parse");
    // The type of the call site: a member that returns an object through a hidden pointer.
    let site = Signature::parse("public: struct PString __cdecl Entry::GetS(void)const __ptr64")
        .expect("parse");
    let alike = Signature::parse("public: void __cdecl Other::Touch(void) __ptr64").expect("parse");
    let hint = IndirectHint {
        target: 0x1_4012_c3a0,
        slots: site.slots.clone(),
        stack_write_caps: site.stack_write_caps.clone(),
    };

    // A direct call has nothing but the declaration.
    assert_eq!(
        passed_signature(Some(&declared), None, None),
        Some(&declared)
    );
    // An indirect call whose site passes what the declaration takes.
    assert_eq!(
        passed_signature(Some(&declared), Some(&alike), None),
        Some(&declared)
    );
    // The site passes a hidden result pointer the declaration does not take: the site decides.
    assert_eq!(passed_signature(Some(&declared), Some(&site), None), None);
    // In the game's run the hint of our run stands for the site.
    assert_eq!(passed_signature(Some(&declared), None, Some(&hint)), None);
    assert_eq!(passed_signature(None, Some(&site), None), None);
}
