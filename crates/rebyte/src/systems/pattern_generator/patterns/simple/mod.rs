//! Straightforward single-idiom machine-code pattern recognisers and shared x86-64 register tables.

mod alloc_vtable_ctor;
mod copy_ctor;
mod init_thread_singleton;
mod plain_ctor;
mod pointer_dispatch;
mod ref_counted_ctor;
mod ref_release;
pub(super) mod registers;
mod rtti_type_chain;
mod thunks;
mod tiny_functions;

pub(in crate::systems::pattern_generator) use alloc_vtable_ctor::recognize_alloc_vtable_ctor;
pub(in crate::systems::pattern_generator) use copy_ctor::recognize_plain_copy_ctor;
pub(in crate::systems::pattern_generator) use init_thread_singleton::recognize_init_thread_singleton;
pub(in crate::systems::pattern_generator) use plain_ctor::recognize_plain_ctor;
pub(in crate::systems::pattern_generator) use pointer_dispatch::recognize_nmma_ptr_match;
pub(in crate::systems::pattern_generator) use ref_counted_ctor::recognize_nmra_ref_ctor;
pub(in crate::systems::pattern_generator) use ref_release::{
    recognize_atomic_global_release, recognize_ref_member_release,
};
pub(in crate::systems::pattern_generator) use rtti_type_chain::recognize_rtti_type_chain;
pub(in crate::systems::pattern_generator) use thunks::{
    recognize_adjustor_thunk, recognize_member_ptr_forward, recognize_tail_forward,
};
pub(in crate::systems::pattern_generator) use tiny_functions::{
    recognize_const_return, recognize_empty_void, recognize_field_accessor,
    recognize_global_accessor,
};

#[cfg(test)]
mod tests;
