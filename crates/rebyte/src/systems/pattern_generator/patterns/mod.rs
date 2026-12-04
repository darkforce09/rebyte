//! Machine-code pattern recognisers that emit verified C++ for common engine idioms without a model.

mod composite_ctor;
mod composite_dtor;
mod scalar_deleting_dtor;
mod simple;

pub(super) use composite_ctor::recognize_composite_ctor;
pub(super) use composite_dtor::recognize_composite_dtor;
pub(super) use scalar_deleting_dtor::recognize_scalar_deleting_dtor;
use simple::registers;
pub(super) use simple::{
    recognize_adjustor_thunk, recognize_alloc_vtable_ctor, recognize_atomic_global_release,
    recognize_const_return, recognize_empty_void, recognize_field_accessor,
    recognize_global_accessor, recognize_init_thread_singleton, recognize_member_ptr_forward,
    recognize_nmma_ptr_match, recognize_nmra_ref_ctor, recognize_plain_copy_ctor,
    recognize_plain_ctor, recognize_ref_member_release, recognize_rtti_type_chain,
    recognize_tail_forward,
};
