//! The 14.43 list scheduler: function RVAs, DAG structure offsets and the priority model.
//!
//! The scheduler builds one dependence DAG per block (`DagBuildGraph`), gives every node a static
//! priority (`SchComputeStaticPriority`), then issues ready nodes cycle by cycle in descending
//! dynamic priority (`SchSelectInstrs`), ties going to the lower order index.

/// `Schedule`: per-function scheduler driver.
pub const SCHEDULE: u32 = 0x0016_8058;
/// `SchComputeStaticPriority(DAGGRAPH*)`.
pub const COMPUTE_STATIC_PRIORITY: u32 = 0x0016_92c8;
/// `SchSchedGraph`: schedules one DAG.
pub const SCHED_GRAPH: u32 = 0x0016_9f34;
/// `SchSelectInstrs(unsigned cycle)`: issues ready nodes for one cycle.
pub const SELECT_INSTRS: u32 = 0x0016_a1fc;
/// `SchAddToReadyList(DAGNODE*)`.
pub const ADD_TO_READY_LIST: u32 = 0x0016_aec4;
/// `SchRemoveFromReadyList(DAGNODE*)`: called when a node issues.
pub const REMOVE_FROM_READY_LIST: u32 = 0x0016_ad24;
/// `SchmdDepIsBreakable(DAGEDGE*)`: visited once per edge while the DAG is walked.
pub const DEP_IS_BREAKABLE: u32 = 0x0016_9518;
/// `DagBuildGraph`.
pub const DAG_BUILD_GRAPH: u32 = 0x0010_f920;
/// `DagMakeDep`.
pub const DAG_MAKE_DEP: u32 = 0x0011_17a8;
/// `DagRemoveDep`.
pub const DAG_REMOVE_DEP: u32 = 0x0011_252c;

/// `DAGGRAPH` field offsets.
pub mod graph {
    /// Entry (first) node.
    pub const ENTRY: u32 = 0x0;
    /// Exit node.
    pub const EXIT: u32 = 0x8;
}

/// `DAGNODE` field offsets.
pub mod node {
    /// Next node in the graph's node list.
    pub const NEXT: u32 = 0x0;
    /// Successor edge list.
    pub const SUCCESSORS: u32 = 0x18;
    /// Ready-list forward link.
    pub const READY_NEXT: u32 = 0x20;
    /// Ready-list backward link.
    pub const READY_PREV: u32 = 0x28;
    /// The IL tuple this node schedules.
    pub const TUPLE: u32 = 0x38;
    /// Static priority (u32).
    pub const STATIC_PRIORITY: u32 = 0x48;
    /// Dynamic priority (u32).
    pub const DYNAMIC_PRIORITY: u32 = 0x4c;
    /// Earliest cycle the node may issue (u32).
    pub const EARLIEST_CYCLE: u32 = 0x50;
    /// Critical-path height (u16).
    pub const HEIGHT: u32 = 0x56;
    /// Order index: the node's position in the original tuple order (u16).
    pub const ORDER_INDEX: u32 = 0x58;
    /// Predecessor count (u16).
    pub const PRED_COUNT: u32 = 0x5a;
    /// Successor count (u16).
    pub const SUCC_COUNT: u32 = 0x5c;
    /// Flag byte feeding the static priority.
    pub const FLAGS: u32 = 0x61;
}

/// `DAGEDGE` field offsets.
pub mod edge {
    /// Next edge in the list.
    pub const NEXT: u32 = 0x0;
    /// Target node.
    pub const TO: u32 = 0x18;
    /// Dependence kind bits (u32).
    pub const KIND: u32 = 0x20;
    /// Latency (u32).
    pub const LATENCY: u32 = 0x24;
}

/// Edge-kind bit: store ordered after store through a different pointer.
pub const EDGE_STORE_STORE: u32 = 0x80;
/// Edge-kind bit: load ordered after store.
pub const EDGE_STORE_LOAD: u32 = 0x20;
/// Edge-kind bit: store ordered after load.
pub const EDGE_LOAD_STORE: u32 = 0x40;
/// Mask of all memory-ordering edge bits; the low bits are register dependences.
pub const EDGE_MEMORY_MASK: u32 = EDGE_STORE_STORE | EDGE_STORE_LOAD | EDGE_LOAD_STORE;

/// Shift weights read from `[TLS + 0x158d0 + 0x130]`, in table order.
pub const PRIORITY_WEIGHTS: [u32; 7] = [23, 5, 10, 1, 25, 15, 0];

/// Shift for the dynamic bonus a ready node gets when its decoder class pairs with another ready
/// node (`SchmdDagDecoder`).
pub const DECODER_PAIR_SHIFT: u32 = PRIORITY_WEIGHTS[4];

/// Static priority from a node's fields:
/// `(flags bit1) << 23 + height << 5 + successors << 10 + (flags bit0) << 1 + (flags bit2) << 15`.
/// The memory-write term has weight 0 in 14.43 and is omitted.
pub fn static_priority(flags: u8, height: u16, successors: u16) -> u32 {
    let w = PRIORITY_WEIGHTS;
    let bit = |n: u8| u32::from((flags >> n) & 1);
    (bit(1) << w[0])
        .wrapping_add(u32::from(height) << w[1])
        .wrapping_add(u32::from(successors) << w[2])
        .wrapping_add(bit(0) << w[3])
        .wrapping_add(bit(2) << w[5])
}

/// Whether an edge kind carries any memory-ordering bit.
pub fn is_memory_edge(kind: u32) -> bool {
    kind & EDGE_MEMORY_MASK != 0
}
