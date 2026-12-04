use super::scheduler::{
    DECODER_PAIR_SHIFT, EDGE_LOAD_STORE, EDGE_STORE_LOAD, EDGE_STORE_STORE, is_memory_edge,
    static_priority,
};
use super::stackpack::{alignment_for_code, density, round_up};

#[test]
fn static_priority_matches_traced_lightreflector_nodes() {
    // Traced on 14.43: node 1 of the LightReflector constructor block logged st=0x23a2,
    // dyn=0x20023a2, with 8 successors, height 29 and flag bit 0 set.
    assert_eq!(static_priority(0b001, 29, 8), 0x23a2);
    assert_eq!(
        static_priority(0b001, 29, 8) + (1 << DECODER_PAIR_SHIFT),
        0x0200_23a2
    );
    assert_eq!(static_priority(0b010, 0, 0), 1 << 23);
    assert_eq!(static_priority(0b100, 0, 0), 1 << 15);
}

#[test]
fn memory_edges_are_the_high_kind_bits() {
    assert!(is_memory_edge(EDGE_STORE_STORE));
    assert!(is_memory_edge(EDGE_STORE_LOAD | 1));
    assert!(is_memory_edge(EDGE_LOAD_STORE));
    assert!(!is_memory_edge(0x1f));
}

#[test]
fn stackpack_density_and_alignment_rules() {
    assert_eq!(density(1, 4), 250);
    assert_eq!(density(3, 12), 250);
    assert_eq!(density(16, 64), 250);
    assert_eq!(density(5, 0), 0);
    assert_eq!(alignment_for_code(3, 16), 4);
    assert_eq!(alignment_for_code(4, 16), 8);
    assert_eq!(alignment_for_code(5, 16), 16);
    assert_eq!(alignment_for_code(5, 8), 8);
    assert_eq!(round_up(36, 8), 40);
    assert_eq!(round_up(12, 4), 12);
}
