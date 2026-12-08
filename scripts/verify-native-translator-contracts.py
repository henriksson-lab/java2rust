#!/usr/bin/env python3
"""Frozen normal-producer Native contract batches; never whole CLI acceptance.

Uses the common source/normal-role/dep-info/lifecycle infrastructure. Large build
outputs and standalone hosts may be placed on a separate writable filesystem.
"""
import sys
sys.dont_write_bytecode = True
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
from checkpoint_support import (freeze, sha, atomic_json, check_frozen_tree,
    cargo_records, verdict, lifecycle_ok, source_paths, relative_rows, catalogue)
from checkpoint_process import run_child
from jvm_component_dep_info import capture_proof, recreate_proof

ROOT = Path(__file__).resolve().parents[1]
COHORTS = {
    'native-reflection-production': {
        'native_reflection_production_contracts': None,
        'native_reflection_scope_contracts': None,
        'header_original_reference_contracts': ['original_header_original_reference_standalone'],
        'assignment_result_header_contracts': ['assignment_results_preserve_converted_callback_header_standalone'],
        'native_url_production_contracts': None,
        'numbers_contracts': [
            'class_initializer_guard_does_not_discard_a_fallible_body_result',
            'anonymous_adapters_call_the_lexical_static_owner_not_rust_self',
        ],
        'csv_enum_reflection_contracts': ['enum_reflection_preserves_initialization_arrays_and_original_constants'],
        'source_static_imports': ['assembled_static_imports_execute_source_bodies_instead_of_facades'],
    },
    'native-url-production': {
        'external_original_reference_runtime_contracts': None,
        'header_original_reference_contracts': ['original_header_original_reference_standalone'],
        'facade_null_invocation_contracts': None,
        'native_url_production_contracts': None,
        'runtime_assets': ['url_bundle_contains_only_its_production_dependency_closure',
            'url_requirements_export_one_owner_for_both_cargo_packages',
            'copied_producer_exports_self_contained_url_dependency_and_refuses_existing_destination',
            'portable_url_and_direct_case_dependency_compile_from_one_export_tree',
            'exact_stdlib_functional_helper_compiles_and_runs_with_url_transitive_dependency',
            'generated_consumer_admits_each_required_runtime_once'],
        'native_process_bootstrap_contracts': None,
    },
    'process-bootstrap': {
        'native_process_bootstrap_contracts': None,
        'date_environment_runtime_contracts': None,
        'native_fixed_date_converter_contracts': None,
    },
    'process-locale-state': {
        'date_environment_runtime_contracts': None,
    },
    'process-locale': {
        'date_environment_runtime_contracts': None,
        'native_fixed_date_converter_contracts': None,
    },
    'provider-results': {
        'external_original_reference_runtime_contracts': None,
        'header_original_reference_contracts': ['original_header_original_reference_standalone'],
    },
}

# Continue only the remaining preservation hosts after a recipe-only repair;
# this is not a substitute for the complete production cohort.
COHORTS['native-reflection-preservation-tail'] = {
    name: COHORTS['native-reflection-production'][name]
    for name in ('numbers_contracts', 'csv_enum_reflection_contracts', 'source_static_imports')
}
COHORTS['native-reflection-static-import-preservation'] = {
    'source_static_imports': COHORTS['native-reflection-production']['source_static_imports'],
}
COHORTS['native-late-empty-header'] = {
    'native_reflection_production_contracts': [
        'late_empty_source_constructor_shares_inherited_state_through_parent_and_object_aliases',
    ],
}
COHORTS['native-late-empty-header-runtime'] = COHORTS['native-late-empty-header']
COHORTS['native-late-empty-header-preservation'] = {
    **COHORTS['native-reflection-production'],
    'object_equality_contracts': ['generic_constructor_field_and_erased_return_share_a_reference_contract'],
    'csv_erased_storage_contracts': ['erased_array_producers_retain_the_original_owner_through_fields_and_returns'],
    'sampling_value_contracts': ['retained_array_field_can_lend_its_existing_handle_to_a_constructor'],
    'source_interface_self_view_contracts': ['inherited_defaults_lend_the_original_object_and_callbacks_keep_its_state'],
}
COHORTS['native-late-empty-header-preservation-tail'] = {
    name: COHORTS['native-late-empty-header-preservation'][name]
    for name in ('csv_erased_storage_contracts', 'sampling_value_contracts', 'source_interface_self_view_contracts')
}
COHORTS['native-late-empty-header-rng-preservation'] = {
    name: COHORTS['native-late-empty-header-preservation'][name]
    for name in ('sampling_value_contracts', 'source_interface_self_view_contracts')
}
UNIT_CONTRACTS = {
    'native-late-empty-header': [
        'flattened_state_base::late_empty_header_tests::late_empty_header_requires_solved_nullable_slot_and_replays_exact_chain',
        'flattened_state_base::late_empty_header_tests::late_empty_header_does_not_admit_callbacks_or_initialized_or_shadowed_fields',
        'signature::late_empty_child_physical_slot_tests::late_empty_header_rejects_child_only_slot_change_with_declaring_slot_unchanged',
        'source_callbacks::late_empty_derived_producer_tests::late_empty_derived_producer_requires_real_published_body_context_and_same_header_endpoint',
        'representation_lowering::type_emission_tests::abstract_payload_reference_role_replays_original_modifier_and_exact_owner',
        'coercion::tests::erased_object_clone_recovery_records_recovery_shape',
    ],
}


# Verify the coherent owned-TYPE, immutable local ingress and retained-array
# boundary repairs together, before returning to the full pinned CLI baseline.
COHORTS['native-owned-ingress-repair'] = {
    'native_string_object_local_contracts': None,
    'object_equality_contracts': ['generic_constructor_field_and_erased_return_share_a_reference_contract'],
    'csv_erased_storage_contracts': ['erased_array_producers_retain_the_original_owner_through_fields_and_returns'],
}
COHORTS['native-owned-ingress-csv-preservation'] = {
    'csv_erased_storage_contracts': COHORTS['native-owned-ingress-repair']['csv_erased_storage_contracts'],
}
COHORTS['native-owned-ingress-existing-preservation'] = {
    name: COHORTS['native-owned-ingress-repair'][name]
    for name in ('object_equality_contracts', 'csv_erased_storage_contracts')
}
COHORTS['native-owned-ingress-repair-tail'] = {
    name: selection for name, selection in COHORTS['native-owned-ingress-repair'].items()
    if name != 'native_array_element_erasure_contracts'
}
UNIT_CONTRACTS['native-owned-ingress-repair'] = [
    'signature::native_string_object_local_header_tests::unbound_current_declaration_cannot_hide_a_duplicate_local_name',
    'signature::native_string_object_local_header_tests::stale_alias_edge_cannot_follow_a_renamed_current_declaration',
    'signature::native_string_object_local_header_tests::stale_usage_cannot_hide_current_body_writes_or_opaque_scopes',
    'signature::native_string_object_local_header_tests::stale_usage_cannot_move_an_alias_into_a_new_scope',
    'original_string_type_binding::original_date_type_binding_contracts::owned_platform_literals_keep_constructor_array_and_lambda_site_identity',
    'original_string_type_binding::original_date_type_binding_contracts::owned_platform_literal_named_scope_does_not_cover_a_local_class_body',
    'lower::tests::retained_array_element_contracts::retained_array_element_receipt_replays_real_owner_and_nullable_header_loans',
    'lower::tests::retained_array_element_contracts::retained_array_element_receipt_rejects_payload_views_domains_and_unproved_object_targets',
    'lower::tests::retained_array_element_contracts::retained_array_initializer_uses_the_shared_receipt_and_orders_fallible_producer_once',
    'original_string_type_binding::original_date_type_binding_contracts::owned_platform_literals_discharge_only_exact_sites_under_competing_wildcards',
    'original_string_type_binding::original_date_type_binding_contracts::owned_platform_literal_masks_reject_missing_duplicate_context_and_changed_schema',
    'original_string_type_binding::original_date_type_binding_contracts::owned_platform_literal_restoration_is_atomic_and_separate_from_local_masks',
    'original_string_type_binding::original_date_type_binding_contracts::owned_platform_literal_type_identity_preserves_source_foreign_and_java_prefix_shadows',
    'signature::native_string_object_local_header_tests::immutable_literal_null_and_single_write_aliases_earn_local_headers',
    'signature::native_string_object_local_header_tests::mutation_unknown_factory_and_parameters_do_not_supply_complete_ingress',
    'signature::native_string_object_local_header_tests::shadowed_binding_identity_cannot_lend_another_local_ingress',
    'signature::native_string_object_local_header_tests::source_binder_custom_mapping_and_missing_usage_cannot_mint_native_object_layout',
]


# This batch exercises the actual callback-result registry boundary. Immediate
# typed-array cast operations retain their separate failing diagnostic contract.
COHORTS['native-source-producer-result-domain'] = {
    'source_producer_source_result_contracts': None,
    'native_string_object_local_contracts': None,
    'object_equality_contracts': COHORTS['native-owned-ingress-repair']['object_equality_contracts'],
    'csv_erased_storage_contracts': COHORTS['native-owned-ingress-repair']['csv_erased_storage_contracts'],
    'owning_source_producer_ingress_contracts': None,
}
COHORTS['native-source-producer-owning-runtime'] = {
    'owning_source_producer_ingress_contracts': None,
}
UNIT_CONTRACTS['native-source-producer-result-domain'] = [
    *UNIT_CONTRACTS['native-owned-ingress-repair'],
    'lower::initializer_native_string_erasure_contracts::canonical_native_string_live_after_object_erasure_clones_the_existing_header',
    'lower::initializer_native_string_erasure_contracts::native_string_object_erasure_gate_does_not_force_clone_for_dead_or_nullable_locals',
    *('signature::source_producer_allocation_contracts::' + name for name in (
        'original_ingress_has_no_concrete_child_but_preserves_sam_result_domain',
        'selected_coordinates_refuse_effect_suffix_stale_header_and_same_rust_provider',
        'real_generic_storage_and_explicit_malformed_requirement_are_not_erased',
        'selected_source_result_header_requires_exact_role_scope_arity_and_backend',
        'selected_source_result_header_preserves_prepared_package_alias_identity',
        'concrete_source_result_demand_routes_to_selected_return_and_solves_original_provider',
        'selected_source_result_uses_actual_inherited_owner_overload_and_covariant_provider',
        'selected_source_result_rejects_declaration_only_and_replaced_selected_method',
    )),
]


UNIT_ONLY_COHORTS = {'native-source-producer-stateful-diagnostic'}
COHORTS['native-source-producer-stateful-diagnostic'] = {}
UNIT_CONTRACTS['native-source-producer-stateful-diagnostic'] = [
    'signature::source_producer_allocation_contracts::nested_fluent_source_producer_first_insertion_diagnostic',
]


UNIT_ONLY_COHORTS.add('native-source-producer-identity')
COHORTS['native-source-producer-identity'] = {}
UNIT_CONTRACTS['native-source-producer-identity'] = [
    'signature::source_producer_allocation_contracts::prepared_result_provider_identity_survives_mixed_packages_order_and_nested_shadow',
    'signature::source_producer_allocation_contracts::prepared_nested_result_declaration_retrieval_preserves_census_scope_and_backend_guards',
]

UNIT_CONTRACTS['native-source-producer-result-domain'] += UNIT_CONTRACTS['native-source-producer-identity']

UNIT_ONLY_COHORTS.add('native-source-frame')
COHORTS['native-source-frame'] = {}
UNIT_CONTRACTS['native-source-frame'] = [
    'lower::source_frame_contracts::fallible_constructor_field_values_keep_the_constructor_result_boundary',
    'lower::source_frame_contracts::class_literal_context_still_requires_the_original_current_body_node',
    'lower::source_frame_contracts::owned_class_literals_in_expression_callbacks_retain_the_creator_context',
]

# The compiler-unit checkpoint is separate; this cohort authenticates a fresh
# normal pair and exercises native behavior plus the existing result contracts.
COHORTS['native-source-frame-runtime'] = {
    **COHORTS['native-source-producer-result-domain'],
    'constructor_result_frame_contracts': None,
    'native_reflection_production_contracts': [
        'expression_callbacks_retain_original_class_literals_and_constructor_lookup',
        'owned_class_literals_retain_contextual_type_identity_and_initialization_semantics',
        'constructor_locals_preserve_repeated_borrows_rebinding_and_null',
    ],
}

UNIT_ONLY_COHORTS.add('native-physical-arguments')
COHORTS['native-physical-arguments'] = {}
UNIT_CONTRACTS['native-physical-arguments'] = [
    'lower::physical_argument_contracts::source_field_argument_completes_the_current_target_once_in_both_plans',
    'lower::physical_argument_contracts::source_field_completion_does_not_authorize_foreign_borrowed_or_replaced_slots',
    'lower::physical_argument_contracts::field_call_emission_preserves_one_null_shell_and_the_live_owner',
    'lower::physical_argument_contracts::constructed_source_header_completion_survives_only_its_owned_init_wrapper',
    'lower::physical_argument_contracts::optional_source_constructor_argument_keeps_one_owner_after_class_initialization',
]

COHORTS['native-physical-argument-runtime'] = {
    **COHORTS['native-source-frame-runtime'],
    'physical_argument_completion_contracts': None,
}

UNIT_ONLY_COHORTS.add('native-constructor-staging')
COHORTS['native-constructor-staging'] = {}
UNIT_CONTRACTS['native-constructor-staging'] = [
    'lower::constructor_staging_contracts::prior_field_dependencies_stage_in_implicit_and_explicit_constructors',
    'lower::constructor_staging_contracts::ordered_initializers_keep_declaration_scope_and_direct_stores',
    'lower::constructor_staging_contracts::ordered_fallible_dependent_initializers_keep_the_constructor_result',
    'lower::constructor_staging_contracts::interleaved_declaration_initializers_keep_order_and_default_value_reads',
    'lower::constructor_staging_contracts::ordered_independent_array_initializer_keeps_its_frozen_storage_recipe',
    'lower::tests::constructor_prefix_staging_stops_at_receiver_use_and_preserves_names',
    'lower::tests::constructor_prefix_field_reads_stop_at_publication_writes_and_deferred_reads',
    'lower::source_frame_contracts::fallible_constructor_field_values_keep_the_constructor_result_boundary',
]
COHORTS['native-constructor-staging-runtime'] = {
    'constructor_staging_contracts': None,
    'constructor_result_frame_contracts': None,
    'physical_argument_completion_contracts': None,
    'native_reflection_production_contracts': [
        'constructor_locals_preserve_repeated_borrows_rebinding_and_null',
    ],
}

UNIT_ONLY_COHORTS.add('native-callback-inputs')
COHORTS['native-callback-inputs'] = {}
UNIT_CONTRACTS['native-callback-inputs'] = [
    'lower::native_callback_input_contracts::default_inline_source_callable_primitive_and_supplier_axes_remain_separate',
    'lower::native_callback_input_contracts::retained_inputs_keep_root_nullability_and_parent_domain_out_of_child_schema',
    'lower::native_callback_input_contracts::selected_retained_inputs_refuse_replaced_source_binder_arity_and_changed_parent',
    'lower::native_callback_input_contracts::reference_stream_input_is_the_actual_nullable_item_and_is_replayed',
    'lower::native_callback_input_contracts::stream_closure_parameter_and_body_share_nullable_input_and_checked_dereference',
    'lower::native_callback_input_contracts::retained_nullable_input_survives_capture_wrapper_without_changing_result_boundary',
    'lower::native_callback_input_contracts::selected_retained_input_reaches_static_source_method_reference_normalization',
    'lower::native_callback_input_contracts::selected_input_mismatch_cannot_silently_reenter_default_inline_lowering',
    'lower::source_frame_contracts::class_literal_context_still_requires_the_original_current_body_node',
    'lower::source_frame_contracts::owned_class_literals_in_expression_callbacks_retain_the_creator_context',
]
COHORTS['native-callback-inputs-runtime'] = {
    'native_callback_input_contracts': None,
    'source_producer_source_result_contracts': None,
    'owning_source_producer_ingress_contracts': None,
    'native_reflection_production_contracts': [
        'expression_callbacks_retain_original_class_literals_and_constructor_lookup',
    ],
}

UNIT_ONLY_COHORTS.add('native-callback-inputs-completion')
COHORTS['native-callback-inputs-completion'] = {}
UNIT_CONTRACTS['native-callback-inputs-completion'] = [
    *UNIT_CONTRACTS['native-callback-inputs'],
    'lower::captured_source_owner_contracts::refined_nullable_source_owner_keeps_carrier_before_plain_and_compound_assignment',
    'lower::captured_source_owner_contracts::unrefined_nullable_owner_uses_the_same_header_carrier_recipe',
    'lower::captured_source_owner_contracts::nonnullable_source_header_copies_without_an_optional_adapter',
    'lower::captured_source_owner_contracts::admitted_nullable_borrowed_source_header_keeps_its_original_carrier',
    'lower::materialized_optional_contracts::block_mapper_optional_snapshot_keeps_the_actual_lowered_producer_payload',
    'lower::materialized_optional_contracts::block_mapper_or_else_boxes_fallback_then_unboxes_only_the_primitive_consumer',
    'lower::materialized_optional_contracts::block_mapper_or_else_reference_consumer_keeps_present_header_without_reboxing',
    'lower::materialized_optional_contracts::primitive_optional_control_keeps_scalar_payload_and_eager_fallback',
    'lower::materialized_optional_contracts::nullable_boxed_fallback_preserves_outer_receiver_check_and_eager_order',
    'lower::materialized_optional_contracts::block_mapper_get_keeps_empty_failure_before_primitive_consumption',
    'lower::materialized_optional_contracts::materialized_optional_requires_the_same_java_payload_descriptor',
    'class_initialization::plan::tests::native_consumer_empty_initialization_retains_its_default_interface_dependency',
    'class_initialization::plan::tests::source_consumer_cannot_borrow_the_native_empty_initialization_proof',
    'class_initialization::plan::tests::source_default_interface_after_native_consumer_keeps_order_and_own_initialization',
]

UNIT_ONLY_COHORTS.add('native-string-materialization')
COHORTS['native-string-materialization'] = {}
UNIT_CONTRACTS['native-string-materialization'] = [
    'lower::native_string_value_of_contracts::' + name for name in (
        'selected_value_of_call_routes_nullable_message_through_header_transport',
        'native_value_of_throwable_message_keeps_nullable_header_without_scalar_display',
        'native_value_of_effectful_source_string_argument_is_completed_once',
        'native_value_of_transport_distinguishes_header_and_nullable_loans',
        'native_value_of_declines_foreign_nominal_backend_payload_and_binder',
    )
]
COHORTS['native-string-materialization-runtime'] = {
    'native_string_materialization_contracts': None,
    'native_source_conversion_contracts': None,
}
UNIT_ONLY_COHORTS.add('native-cli-selection-diagnostic')
UNIT_ONLY_COHORTS.add('native-stream-optional-diagnostic')
COHORTS['native-stream-optional-diagnostic'] = {}
UNIT_CONTRACTS['native-stream-optional-diagnostic'] = [
    'stream::numeric_nominal_contracts::current_native_numeric_type_unifies_scalar_and_boxed_extremum_descriptors',
    'stream::numeric_nominal_contracts::numeric_nominal_expansion_requires_current_type_scope_and_default_wrapper_backend',
    'stream::numeric_nominal_contracts::materialized_comparator_source_retains_boxed_payload_and_canonical_java_descriptor',
    'stream_lowering::numeric_nominal_contracts::rendered_comparator_publication_uses_current_wrapper_type_without_reboxing',
    'lower::materialized_optional_contracts::original_source_collection_mapper_preserves_optional_descriptor_at_materialization',
    *(name for name in UNIT_CONTRACTS['native-callback-inputs-completion']
      if '::materialized_optional_contracts::' in name),
]
UNIT_ONLY_COHORTS.add('native-cli-callable-selection')
COHORTS['native-cli-callable-selection'] = {}
UNIT_CONTRACTS['native-cli-callable-selection'] = [
    'lower::native_callback_ingress_diagnostics::imported_source_retained_callback_input_diagnostic',
    'lower::native_path_original_contracts::original_paths_property_factory_reports_its_first_selected_predicate',
    'lower::native_path_original_contracts::original_paths_method_reference_uses_its_actual_qualified_sam_input',
]
COHORTS['native-cli-callable-runtime'] = {
    'native_imported_callback_inputs_contracts': None,
    'native_callback_input_contracts': None,
    'native_path_original_contracts': [
        'original_qualified_paths_sam_preserves_native_path_behavior',
    ],
}
COHORTS['native-cli-selection-diagnostic'] = {}
COHORTS['native-collection-stream-birth-runtime'] = {
    'native_stream_birth_contracts': None,
    'native_callback_input_contracts': [
        'stream_and_retained_inputs_preserve_null_capture_aliases_and_source_failure',
    ],
}
UNIT_CONTRACTS['native-cli-selection-diagnostic'] = [
    'lower::materialized_optional_contracts::original_source_collection_mapper_preserves_optional_descriptor_at_materialization',
    'stream::collection_birth_boundary_contracts::fused_retained_collection_birth_preserves_selected_backend_authority',
    'stream::collection_birth_boundary_contracts::fused_collection_birth_rejects_foreign_source_binder_and_stale_descriptor',
    'stream::collection_birth_boundary_contracts::collection_birth_gate_preserves_array_factory_and_existing_stream_routes',
    'usage::collection_stream_birth_contracts::collection_stream_birth_retains_source_getter_separately_from_yielded_child',
    'usage::collection_stream_birth_contracts::collection_stream_birth_copies_native_child_domain_without_promoting_stream_root',
    'usage::collection_stream_birth_contracts::collection_stream_birth_refuses_source_foreign_binder_and_replaced_operations',
    'lower::native_callback_ingress_diagnostics::imported_source_retained_callback_input_diagnostic',
    'lower::native_path_original_contracts::original_paths_property_factory_reports_its_first_selected_predicate',
    'lower::native_path_original_contracts::original_paths_method_reference_uses_its_actual_qualified_sam_input',
    *('native_collection_stream_birth::tests::' + name for name in (
        'source_getter_birth_retains_its_selected_stored_item',
        'direct_local_replay_uses_current_storage_not_old_item_expectations',
        'foreign_owner_and_same_rust_backend_cannot_borrow_native_birth',
        'constructor_only_collection_and_stream_backends_cannot_reuse_native_birth',
        'array_list_constructor_only_override_refuses_its_direct_retained_slot',
        'owned_original_getter_result_is_the_stream_item_authority',
        'owned_original_stream_birth_survives_source_return_local_alias_and_mapper',
        'non_null_collection_storage_does_not_acquire_a_nullable_stream_item',
    )),
]

UNIT_ONLY_COHORTS.add('native-string-search')
COHORTS['native-string-search'] = {}
UNIT_CONTRACTS['native-string-search'] = [
    *UNIT_CONTRACTS['native-string-materialization'],
    *('lower::native_string_search_contracts::' + name for name in (
        'prepared_qualified_string_searches_borrow_retained_headers',
        'search_snapshots_effectful_receiver_and_argument_once_before_null_checks',
        'search_rebinding_argument_cannot_change_the_captured_receiver',
        'search_null_needle_is_checked_only_after_receiver_and_argument_capture',
        'search_declines_source_charsequence_binder_and_same_name_replacement_backend',
    )),
    *('lower::native_throwable_ingress_contracts::' + name for name in (
        'native_throw_uses_exact_bare_and_qualified_static_storage_after_nonnull_branch',
        'native_throw_checked_source_getter_runs_once_before_nullable_consumption',
        'native_throw_null_and_nullable_parameter_produce_native_null_throwable',
        'native_throw_transport_preserves_exact_header_carrier_and_payload_loans',
        'native_throw_declines_source_foreign_binder_and_replacement_native_spelling',
        'native_throw_local_parameter_shadows_same_named_static_storage',
    )),
]

UNIT_ONLY_COHORTS.add('native-source-conversion')
COHORTS['native-source-conversion'] = {}
UNIT_CONTRACTS['native-source-conversion'] = [
    'lower::source_producer_result_contracts::numeric_operands_check_the_instantiated_source_wrapper_before_promotion',
    'lower::source_producer_result_contracts::numeric_operand_recovery_does_not_eagerly_cast_object_uses',
    'lower::source_producer_result_contracts::block_lambda_nullable_erasure_preserves_completed_numeric_conversion',
    'lower::source_producer_result_contracts::generic_result_checks_instantiated_wrapper_before_primitive_widening',
    'lower::source_producer_result_contracts::erased_supplier_forwarders_keep_selected_physical_result_without_reerasing_or_checking',
    'representation_lowering::type_emission_tests::abstract_payload_proof_uses_owning_unit_without_losing_interface_inventory',
    'representation_lowering::type_emission_tests::abstract_payload_reference_role_replays_original_modifier_and_exact_owner',
    'representation_lowering::type_emission_tests::representation_lowering_keeps_abstract_surface_without_raw_reference_endpoint',
    'facts::tests::pack_member_fallback_contracts::all_six_member_families_preserve_package_identity_and_ownership',
    'facts::tests::pack_member_fallback_contracts::duplicates_ambiguity_last_winner_and_mapping_mode_order_remain_distinct',
    'facts::tests::pack_member_fallback_contracts::fresh_queries_observe_append_extend_in_place_changes_and_reordering',
    'facts::tests::pack_member_fallback_contracts::actual_builtin_catalog_queries_match_the_old_scan',
    'facts::tests::pack_member_fallback_contracts::member_matching_work_is_independent_of_pack_count',
    'facts::tests::constructor_pack_group_does_not_make_unrelated_types_competing_owners',
    'facts::tests::duplicate_pack_evidence_preserves_unambiguous_simple_owner',
    'coercion::conversion_completion_contracts::optional_conversion_value_does_not_propagate_a_second_result',
    'coercion::conversion_completion_contracts::scalar_panic_recovery_recovers_operand_once_without_unwrapping_scalar',
    'coercion::conversion_completion_contracts::conversion_boundary_does_not_discharge_a_new_outer_call',
    'coercion::conversion_completion_contracts::recovery_respects_deferred_closure_tries_inside_operand',
    'lower::source_frame_contracts::class_literal_context_still_requires_the_original_current_body_node',
    'lower::source_frame_contracts::owned_class_literals_in_expression_callbacks_retain_the_creator_context',
]
COHORTS['native-source-conversion-runtime'] = {
    'native_source_conversion_contracts': None,
    'native_abstract_source_scope_contracts': None,
    **COHORTS['native-callback-inputs-runtime'],
}


COHORTS['native-character-identifier-runtime'] = {
    'native_character_identifier_contracts': None,
}
COHORTS['native-cli-character-capture-runtime'] = {
    'native_character_identifier_contracts': None,
    'native_callback_capture_array_contracts': None,
}

COHORTS['native-cli-character-capture-preservation'] = {
    'native_callback_input_contracts': None,
    'numbers_contracts': [
        'class_initializer_guard_does_not_discard_a_fallible_body_result',
        'anonymous_adapters_call_the_lexical_static_owner_not_rust_self',
    ],
    'sampling_value_contracts': ['retained_array_field_can_lend_its_existing_handle_to_a_constructor'],
    'csv_erased_storage_contracts': ['erased_array_producers_retain_the_original_owner_through_fields_and_returns'],
}

UNIT_ONLY_COHORTS.add('native-cli-current-contract-diagnostics')
COHORTS['native-cli-current-contract-diagnostics'] = {}
UNIT_CONTRACTS['native-cli-current-contract-diagnostics'] = [
    *('resolve::callback_argument_target_contracts::' + name for name in (
        'original_source_call_argument_captures_array_child_in_sync_callback_graph',
        'original_nested_constructor_and_poly_branch_targets_are_recorded_once',
        'original_varargs_targets_are_per_actual_and_invalid_receipts_grant_nothing',
        'original_expression_lambda_results_preserve_nested_lambda_and_bound_reference_targets',
    )),
    'lower::native_path_original_contracts::original_imported_paths_property_batch_reports_exact_invocation_first_gate',
    'lower::static_import_original_contracts::original_static_array_import_reports_current_owner_and_storage_first_gate',
    'signature::nullable_source_result_diagnostics::original_nullable_source_getter_local_result_diagnostic',
    'java_character_identifier_tests::jdk19_char_identifier_part_matches_all_prepared_oracle_units',
    'java_character_identifier_tests::jdk19_char_identifier_part_keeps_ignorable_controls_and_surrogate_units',
    *('call_plan::character_identifier_contracts::' + name for name in (
        'native_identifier_char_selects_bool_and_emits_one_lossless_operand',
        'native_identifier_char_refuses_integer_overload_and_stale_descriptor',
        'native_identifier_char_requires_current_type_and_default_class_member_backend',
    )),
]


UNIT_ONLY_COHORTS.add('native-cli-primary-selection-diagnostics')
COHORTS['native-cli-primary-selection-diagnostics'] = {}
UNIT_CONTRACTS['native-cli-primary-selection-diagnostics'] = [
    'lower::native_path_original_contracts::original_imported_paths_property_batch_reports_exact_invocation_first_gate',
    'lower::static_import_original_contracts::original_static_array_import_reports_current_owner_and_storage_first_gate',
]


UNIT_ONLY_COHORTS.add('native-cli-first-refusal-diagnostics')
COHORTS['native-cli-first-refusal-diagnostics'] = {}
UNIT_CONTRACTS['native-cli-first-refusal-diagnostics'] = [
    'signature::tests::external_argument_constraints_require_a_contract_for_unknown_slots',
    'signature::tests::external_constructor_argument_facts_shape_source_bindings',
    'signature::tests::external_argument_unknown_nullability_fact_keeps_non_null_default',
    'signature::tests::external_argument_nullable_fact_overrides_non_null_default',
    'signature::tests::native_callback_argument_effects_reuse_builtin_evidence_without_materialized_pack',
    *('lower::native_path::trace_contracts::' + name for name in (
        'original_path_factory_trace_preserves_selected_shape_and_rust_output',
        'original_path_factory_trace_records_first_refusal_without_admitting_uri',
        'path_factory_trace_filters_current_owner_method_and_receiver_without_global_env_mutation',
    )),
    *('signature::nullable_source_result_diagnostics::' + name for name in (
        'original_nullable_source_converter_argument_result_diagnostic',
        'original_nullable_source_guarded_string_consumer_result_diagnostic',
        'original_nullable_source_converter_direct_return_control',
        'original_nonnull_source_string_factory_control',
        'content_read_without_external_contract_does_not_prove_binding_nonnull',
        'source_string_argument_does_not_borrow_builtin_char_at_contract',
    )),
]


UNIT_ONLY_COHORTS.add('native-list-equals-diagnostic')
COHORTS['native-list-equals-diagnostic'] = {}
UNIT_CONTRACTS['native-list-equals-diagnostic'] = [
    'lower::native_list_equals_contracts::original_retained_string_list_equals_preserves_both_native_domains',
    'lower::native_list_equals_contracts::original_list_equals_null_keeps_the_existing_early_receiver_check',
]


COHORTS['native-string-list-equals'] = {'native_string_list_equals_contracts': None}
COHORTS['native-string-list-equals-runtime'] = {'native_string_list_equals_contracts': None}
UNIT_ONLY_COHORTS.add('native-boolean-value-diagnostic')
COHORTS['native-boolean-value-diagnostic'] = {}
UNIT_CONTRACTS['native-boolean-value-diagnostic'] = [
    'lower::native_boolean_value::contracts::original_boolean_value_reads_complete_nullable_and_checked_receivers_once',
]
UNIT_ONLY_COHORTS.add('native-boxed-value-logical-contracts')
COHORTS['native-boxed-value-logical-contracts'] = {}
UNIT_CONTRACTS['native-boxed-value-logical-contracts'] = [
    'stdlib::boolean_value_contracts::boolean_value_logical_metadata_is_exact_primitive_getter',
    'stdlib::boolean_value_contracts::boolean_value_logical_result_selects_primitive_source_overload',
    'stdlib::boolean_value_contracts::boolean_value_logical_schema_keeps_source_owner_and_replacement_admission_separate',
    'stdlib::boxed_character_call_contracts::boxed_character_call_has_one_logical_value_contract',
    'stdlib::boxed_character_call_contracts::boxed_character_call_resolves_the_primitive_source_overload',
    'stdlib::boxed_character_call_contracts::boxed_character_call_keeps_source_character_member_selection',
]

UNIT_CONTRACTS['native-string-list-equals'] = [
    *UNIT_CONTRACTS['native-list-equals-diagnostic'],
    *UNIT_CONTRACTS['native-boxed-value-logical-contracts'],
    'native_string_list_kernel_contracts::native_string_list_snapshot_kernel_preserves_null_order_utf16_and_headers',
    'lower::native_string_list_equals::contracts::original_native_string_list_equals_uses_independent_owned_domains',
    'lower::native_string_list_equals::contracts::original_native_string_list_equals_refuses_selected_method_type_and_constructor_replacements',
    'lower::native_string_list_equals::contracts::original_native_string_list_equals_declines_source_string_list_and_binder_domains',
    'lower::native_string_list_equals::contracts::original_native_string_list_equals_checks_nominal_and_declared_varargs_contracts',
    'lower::native_boolean_value::contracts::original_boolean_value_reads_complete_nullable_and_checked_receivers_once',
    'lower::native_boolean_value::contracts::original_boolean_value_rejects_same_bool_member_type_and_constructor_replacements',
    'lower::native_boolean_value::contracts::original_boolean_value_rejects_source_and_type_binder_receivers',
    'lower::arrays_as_list_birth::contracts::original_nullable_varargs_birth_preserves_actual_child_and_nominal_descriptor',
    'lower::arrays_as_list_birth::contracts::original_inline_nullable_list_equals_uses_actual_nullable_factory_storage',
    'lower::arrays_as_list_birth::contracts::original_nullable_varargs_birth_refuses_array_backing_null_array_and_backend_replacement',
    'lower::nullable_list_ingress_contracts::cast_null_reference_list_ingress_preserves_nullable_elements_until_consumer',
    'lower::nullable_list_ingress_contracts::reference_null_predicate_preserves_reference_array_and_source_selection_boundaries',
    'lower::nullable_list_ingress_contracts::lone_untyped_null_is_a_null_varargs_array_not_a_nullable_element',
]

COHORTS['native-completed-parent-reflection'] = {
    'native_reflection_completed_parent_contracts': None,
    **COHORTS['native-late-empty-header-runtime'],
}
COHORTS['native-completed-parent-reflection-runtime'] = COHORTS['native-completed-parent-reflection']
COHORTS['native-object-interface-cast'] = COHORTS['native-completed-parent-reflection-runtime']
UNIT_CONTRACTS['native-object-interface-cast'] = [
    'lower::source_interface_checked_cast::contracts::original_object_interface_cast_uses_positive_current_owned_factory_and_keeps_unknown_unsupported',
    'lower::source_interface_checked_cast::contracts::original_nullable_checked_object_interface_cast_completes_once_without_npe',
    'lower::source_interface_checked_cast::contracts::original_null_and_canonical_object_interface_casts_keep_source_storage_and_binder_authority',
    'lower::source_interface_checked_cast::contracts::original_object_interface_cast_refuses_stale_catalogue_replaced_owner_and_detached_operator',
    'lower::parent_interface_projection::contracts::original_parent_interface_cast_preserves_nullable_fallible_source_completion_once',
    'lower::parent_interface_projection::contracts::original_abstract_parent_type_emission_retains_owning_interface_conversion',
    'lower::parent_interface_projection::contracts::original_parent_interface_cast_preserves_reused_source_carrier',
    'representation_lowering::parent_interface_forwarding::contracts::original_full_type_carrier_emits_interface_only_getter_with_actual_header_and_leaf_override',
    'source_callbacks::late_empty_derived_producer_tests::late_empty_derived_producer_requires_real_published_body_context_and_same_header_endpoint',
]
UNIT_ONLY_COHORTS.add('native-object-interface-cast-diagnostic')
COHORTS['native-object-interface-cast-diagnostic'] = {}
UNIT_CONTRACTS['native-object-interface-cast-diagnostic'] = [
    UNIT_CONTRACTS['native-object-interface-cast'][0],
    'original_java_authority::type_operations::tests::explicit_operator_origin_is_native_syntax_kind_exact_and_sticky',
]
UNIT_CONTRACTS['native-object-interface-cast'].append(
    'original_java_authority::type_operations::tests::explicit_operator_origin_is_native_syntax_kind_exact_and_sticky')
UNIT_ONLY_COHORTS.add('native-parent-emission-contracts')
COHORTS['native-parent-emission-contracts'] = {}
UNIT_CONTRACTS['native-parent-emission-contracts'] = [
    'lower::parent_interface_projection::contracts::original_abstract_parent_type_emission_retains_owning_interface_conversion',
    'representation_lowering::parent_interface_forwarding::contracts::original_full_type_carrier_emits_interface_only_getter_with_actual_header_and_leaf_override',
]
UNIT_ONLY_COHORTS.add('native-erased-parent-cast-contracts')
COHORTS['native-erased-parent-cast-contracts'] = {}
UNIT_CONTRACTS['native-erased-parent-cast-contracts'] = [
    'lower::erased_parent_cast_contracts::original_erased_parent_cast_borrows_live_object_before_carrier_recovery',
    'lower::erased_parent_cast_contracts::original_erased_parent_cast_keeps_checked_temporary_alive_and_completes_once',
    'lower::erased_parent_cast_contracts::original_erased_parent_cast_reports_actual_null_plan_without_false_parity_claim',
    'lower::erased_parent_cast_contracts::original_nullable_erased_parent_cast_preserves_checked_null_present_and_live_alias',
]
UNIT_CONTRACTS['native-object-interface-cast'].extend(
    UNIT_CONTRACTS['native-erased-parent-cast-contracts'])
UNIT_ONLY_COHORTS.add('native-string-capture-contracts')
COHORTS['native-string-capture-contracts'] = {}
UNIT_CONTRACTS['native-string-capture-contracts'] = [
    'lower::native_string_capture_contracts::attributed_string_capture_retains_the_callers_header_before_move',
    'lower::native_string_capture_contracts::nullable_checked_string_capture_completes_once_and_retains_null',
    'lower::native_string_capture_contracts::string_capture_requires_the_default_nominal_owner_and_actual_header',
]
COHORTS['native-string-capture-runtime'] = {
    'native_string_capture_contracts': None,
    **COHORTS['native-cli-character-capture-preservation'],
}
UNIT_CONTRACTS['native-string-capture-runtime'] = UNIT_CONTRACTS['native-string-capture-contracts']
UNIT_ONLY_COHORTS.add('native-cli-runtime-repair-contracts')
COHORTS['native-cli-runtime-repair-contracts'] = {}
UNIT_CONTRACTS['native-cli-runtime-repair-contracts'] = [
    'lower::native_string_borrowed_call_contracts::original_system_facade_owns_completed_borrowed_string_defaults',
    'stdlib::reference_identity_snapshot_contracts::numeric_identity_retention_uses_same_eight_header_inventory_as_legacy_dispatch',
    'lower::native_string_borrowed_call_contracts::original_borrowed_string_call_completes_before_owned_nullable_argument_conversion',
    'lower::native_string_borrowed_call_contracts::borrowed_string_call_recovery_refuses_same_rust_backend_and_non_call_places',
    'stdlib::reference_identity_snapshot_contracts::native_throwable_erased_transport_retains_class_identity_cause_and_shared_state',
    'stdlib::reference_identity_snapshot_contracts::legacy_reference_identity_snapshots_retain_actual_owner_without_payload_copy',
    'lower::reference_identity::object_upcast_contracts::original_object_upcast_identity_uses_actual_managed_header_before_legacy_planning',
    'lower::reference_identity::object_upcast_contracts::original_object_upcast_normalization_refuses_source_binder_and_same_rust_backend',
    'lower::source_throwable_birth_identity::contracts::inherited_throwable_birth_replays_most_derived_current_constructor_identity',
    'lower::source_throwable_birth_identity::contracts::inherited_throwable_birth_refuses_unrelated_stale_or_replaced_constructor_authority',
    'lower::source_throwable_birth_identity::contracts::original_three_level_throwable_constructor_stamps_leaf_before_ancestor_observation',
    'native_system_property::tests::property_profile_has_nullable_checked_header_abi_and_is_idempotent',
    'native_system_property::tests::property_profile_does_not_borrow_source_or_replacement_authority',
    'native_process_clock::tests::process_clock_is_plain_long_and_does_not_request_reflection_or_date',
    'native_process_clock::tests::source_and_user_clock_authority_cannot_lend_builtin_abi',
]
COHORTS['native-cli-runtime-repair'] = {
    'native_object_upcast_identity_contracts': None,
    'native_source_throwable_birth_contracts': None,
    'native_system_property_contracts': None,
    **COHORTS['native-cli-character-capture-preservation'],
}
UNIT_CONTRACTS['native-cli-runtime-repair'] = UNIT_CONTRACTS['native-cli-runtime-repair-contracts']
COHORTS['native-ranking-entry-repair'] = {
    **COHORTS['native-cli-character-capture-preservation'],
}
UNIT_CONTRACTS['native-ranking-entry-repair'] = [
    'class_initialization::plan::tests::native_unary_operator_traverses_function_declared_defaults_with_empty_initialization',
    'class_initialization::plan::tests::native_function_empty_prerequisite_preserves_source_default_marker_order_and_body',
    'class_initialization::plan::tests::function_initialization_refuses_source_foreign_stale_and_replaced_backends',
    'lower::staged_callback_argument_contracts::original_self_getter_staging_preserves_selected_inline_callback_argument_contract',
    'lower::staged_callback_argument_contracts::staged_callback_keys_preserve_fixed_varargs_position_and_refuse_stale_or_foreign_selection',
    'lower::staged_callback_argument_contracts::stored_callback_adapter_keeps_native_backend_authority_and_noninvoked_null_policy',
    *UNIT_CONTRACTS['native-callback-inputs'],
    'class_initialization::plan::tests::native_consumer_empty_initialization_retains_its_default_interface_dependency',
    'class_initialization::plan::tests::source_consumer_cannot_borrow_the_native_empty_initialization_proof',
    'class_initialization::plan::tests::source_default_interface_after_native_consumer_keeps_order_and_own_initialization',
]
COHORTS['native-ranking-sam-view-repair'] = {
    **COHORTS['native-ranking-entry-repair'],
    'statistics_lowering_contracts': [
        'native_functional_parent_views_preserve_identity_nulls_and_array_domains',
        'functional_array_domains_preserve_source_inputs_results_and_retained_aliases',
    ],
}
UNIT_CONTRACTS['native-ranking-sam-view-repair'] = [
    *UNIT_CONTRACTS['native-ranking-entry-repair'],
    *(name for name in UNIT_CONTRACTS['native-source-producer-result-domain']
      if name.startswith('signature::source_producer_allocation_contracts::')),
    'generic_allocation_schedule::tests::transfer_preserves_paths_and_both_argument_guards',
    'generic_allocation_schedule::tests::mixed_legacy_and_indexed_rounds_reach_the_same_cyclic_closure',
    *('signature::source_producer_allocation_contracts::' + name for name in (
        'inherited_native_sam_alias_projects_demands_to_invocation_slots',
        'native_sam_view_coordinates_preserve_backend_ancestry_and_binder_authority',
        'native_sam_view_nullable_permission_targets_inputs_not_source_produced_results',
        'native_sam_view_distinguishes_java_case_and_original_method_identity',
        'native_sam_view_refuses_stale_original_sam_signature',
        'native_sam_view_replays_original_ancestry_and_explicit_native_import',
        'native_sam_view_does_not_borrow_another_original_units_import',
    )),
]
UNIT_ONLY_COHORTS.add('native-generic-null-composition-contracts')
COHORTS['native-generic-null-composition-contracts'] = {}
UNIT_CONTRACTS['native-generic-null-composition-contracts'] = [
    'lower::native_generic_null_composition::contracts::' + name for name in (
        'original_discarded_null_composition_is_abrupt_without_result_type_guess',
        'original_typed_null_and_effectful_receiver_preserve_single_completion',
        'null_composition_declines_nonliteral_argument_and_replacement_backend',
        'original_source_composition_method_is_not_native_abrupt_creation',
        'abrupt_creation_completion_is_idempotent_in_full_methods_and_outer_policy',
        'inherited_generic_composition_rejects_declaring_parent_member_replacements',
    )
]
UNIT_CONTRACTS['native-ranking-sam-view-repair'].extend(
    UNIT_CONTRACTS['native-generic-null-composition-contracts'])
UNIT_CONTRACTS['native-ranking-sam-view-repair'].extend(
    'lower::source_native_generic_composition_contracts::' + name for name in (
        'source_default_generic_composition_uses_solved_managed_input_and_result_domains',
        'source_default_literal_null_creation_stages_original_owner_without_native_placeholder',
        'source_composition_completes_getter_and_constructor_before_owner_capture_once',
        'source_generic_composition_declines_declaring_parent_backend_replacements',
        'callable_planning_retains_owned_symbols_without_promoting_legacy_replay',
    ))
UNIT_CONTRACTS['native-ranking-sam-view-repair'].extend(
    'source_native_sam_view::contracts::' + name for name in (
        'prepared_interface_and_concrete_views_share_exact_declaring_contract_without_claiming_layout',
        'selected_view_rejects_stale_signature_namespace_and_same_rust_backend',
        'default_dispatch_rejects_inherited_class_override_and_tracks_original_override_inventory',
        'default_dispatch_refuses_provider_ancestry_changed_before_selection',
    ))
UNIT_CONTRACTS['native-ranking-sam-view-repair'].extend(
    'usage::source_composition_contracts::' + name for name in (
        'owned_source_composition_routes_direct_and_nested_result_domains_to_real_slots',
        'literal_lambda_composition_uses_original_bindings_and_body_result_targets',
        'recursive_composition_keeps_terminal_environments_and_rolls_back_late_refusal',
    ))
UNIT_ONLY_COHORTS.add('native-ranking-source-composition-diagnostics')
COHORTS['native-ranking-source-composition-diagnostics'] = {}
UNIT_CONTRACTS['native-ranking-source-composition-diagnostics'] = [
    'lower::source_native_generic_composition_contracts::callable_planning_retains_owned_symbols_without_promoting_legacy_replay',
    'lower::source_native_generic_composition_contracts::source_default_generic_composition_uses_solved_managed_input_and_result_domains',
    'usage::source_composition_contracts::literal_lambda_composition_uses_original_bindings_and_body_result_targets',
]
UNIT_ONLY_COHORTS.add('native-ranking-source-capture-contracts')
COHORTS['native-ranking-source-capture-contracts'] = {}
UNIT_CONTRACTS['native-ranking-source-capture-contracts'] = [
    'signature::source_sam_header_retention_contracts::' + name for name in (
        'source_sam_alias_root_retains_local_and_synchronized_owning_source_headers',
        'source_sam_root_requires_every_provider_and_actual_source_trait_capability',
        'original_source_composition_capture_root_has_complete_source_provider_domain',
    )
]
UNIT_CONTRACTS['native-ranking-sam-view-repair'].extend(
    UNIT_CONTRACTS['native-ranking-source-capture-contracts'])
UNIT_CONTRACTS['native-ranking-sam-view-repair'].extend(
    'lower::source_native_generic_composition_contracts::' + name for name in (
        'source_literal_composition_shares_distinct_input_and_managed_alias_result_schema',
        'source_literal_composition_refuses_missing_solved_binding_and_stale_source_authority',
    ))
UNIT_CONTRACTS['native-ranking-sam-view-repair'].extend(
    'usage::source_composition_contracts::' + name for name in (
        'ephemeral_composition_links_nested_and_discarded_real_invocation_domains',
        'ephemeral_terminal_invocation_projects_real_input_and_return_without_callback_root_alias',
    ))
COHORTS['native-ranking-composition-values'] = {
    **COHORTS['native-ranking-sam-view-repair'],
}
UNIT_ONLY_COHORTS.add('native-ranking-literal-composition-contracts')
COHORTS['native-ranking-literal-composition-contracts'] = {}
UNIT_CONTRACTS['native-ranking-literal-composition-contracts'] = [
    'lower::source_native_generic_composition_contracts::' + name for name in (
        'source_literal_composition_shares_distinct_input_and_managed_alias_result_schema',
        'source_literal_composition_refuses_missing_solved_binding_and_stale_source_authority',
    )
]
UNIT_CONTRACTS['native-ranking-composition-values'] = [
    name for name in UNIT_CONTRACTS['native-ranking-sam-view-repair']
    if name.startswith(('lower::source_native_generic_composition_contracts::',
                        'usage::source_composition_contracts::'))
]
COHORTS['native-ranking-concrete-sam'] = {
    **COHORTS['native-ranking-sam-view-repair'],
}
UNIT_CONTRACTS['native-ranking-concrete-sam'] = [
    *UNIT_CONTRACTS['native-ranking-composition-values'],
    *('source_native_sam_view::contracts::' + name for name in (
        'prepared_interface_and_concrete_views_share_exact_declaring_contract_without_claiming_layout',
        'selected_view_rejects_stale_signature_namespace_and_same_rust_backend',
        'default_dispatch_rejects_inherited_class_override_and_tracks_original_override_inventory',
        'default_dispatch_refuses_provider_ancestry_changed_before_selection',
        'direct_native_class_sam_selects_exact_source_implementation_and_domains',
        'direct_native_class_overload_and_inherited_declaring_owner_are_preserved',
        'direct_native_class_sam_refuses_stale_signature_parent_and_backend',
    )),
]
COHORTS['native-ranking-operation-surfaces'] = {
    **COHORTS['native-ranking-concrete-sam'],
}
COHORTS['native-rng-client-api-entry'] = {
    **COHORTS['native-ranking-concrete-sam'],
}
UNIT_CONTRACTS['native-rng-client-api-entry'] = [
    *('class_initialization::plan::tests::' + name for name in (
        'spliterator_initialization_keeps_transitive_default_interfaces_and_source_effects',
        'spliterator_initialization_refuses_foreign_stale_and_replaced_ancestors',
        'native_unary_operator_traverses_function_declared_defaults_with_empty_initialization',
        'native_function_empty_prerequisite_preserves_source_default_marker_order_and_body',
        'function_initialization_refuses_source_foreign_stale_and_replaced_backends',
        'native_consumer_empty_initialization_retains_its_default_interface_dependency',
        'source_consumer_cannot_borrow_the_native_empty_initialization_proof',
        'source_default_interface_after_native_consumer_keeps_order_and_own_initialization',
    )),
    *('java_source_stream_factory::tests::' + name for name in (
        'known_source_factory_result_schema_requires_original_native_stream_item',
        'known_source_factory_site_records_exact_original_birth',
        'known_source_factory_site_rejects_foreign_source_and_value_owners',
        'known_source_factory_site_rejects_unknown_inherited_scope_and_method_binder',
        'known_source_factory_site_keeps_unknown_producer_parallel_and_overloads_closed',
        'known_source_factory_site_never_replays_synthetic_new_or_changed_declaration',
        'known_source_factory_site_replays_current_selected_constructor_and_arguments',
        'known_source_factory_site_action_transport_rejects_escape_raw_and_static_value_scope',
        'known_source_factory_site_null_check_result_cannot_escape_action',
        'known_source_factory_site_original_valid_local_Objects_is_an_action_escape',
        'primitive_source_factories_emit_owned_scalar_traversals_and_eager_effects',
        'primitive_source_default_factories_replay_original_poly_arguments',
        'primitive_source_factory_return_and_action_scope_are_not_name_proofs',
        'primitive_source_factory_backend_replacements_cannot_reuse_builtin_transport',
    )),
    'java_source_stream_factory::original_declaring_owner_key_contracts::primitive_poly_factory_replay_rejects_detached_target_body_and_scope',
    'java_source_stream_factory::prepared_original_unit_replay_contracts::prepared_replay_uses_selected_unit_scope_and_retains_full_typed_census',
]
COHORTS['native-rng-retained-varargs'] = {
    **COHORTS['native-rng-client-api-entry'],
    'native_retained_varargs_contracts': None,
    'sampling_value_contracts': ['retained_array_field_can_lend_its_existing_handle_to_a_constructor'],
}
UNIT_CONTRACTS['native-rng-retained-varargs'] = [
    *UNIT_CONTRACTS['native-rng-client-api-entry'],
    'lower::tests::expanded_varargs_fresh_pack_constructs_the_formal_array_owner_once',
]
UNIT_ONLY_COHORTS.add('native-rng-stream-entry-diagnostic')
COHORTS['native-rng-stream-entry-diagnostic'] = {}
UNIT_CONTRACTS['native-rng-stream-entry-diagnostic'] = [
    'signature::rng_stream_diagnostics::prepared_concrete_child_interface_return_reports_first_dispatch_and_final_storage',
    'lower::rng_stream_diagnostics::prepared_native_spliterator_local_reports_storage_and_conversion',
]
UNIT_ONLY_COHORTS.add('native-rng-stream-contract-units')
COHORTS['native-rng-stream-contract-units'] = {}
UNIT_CONTRACTS['native-rng-stream-contract-units'] = [
    'slot_render::source_spliterator_slot_tests::selected_spliterator_array_elements_match_the_complete_projected_slot',
    'slot_render::source_spliterator_slot_tests::unselected_spliterator_array_does_not_gain_a_protocol_view_from_its_name',
    'slot_render::source_spliterator_slot_tests::stored_spliterator_view_rendering_preserves_selected_backend_replacements',
    'parser::value_origin_policy_contracts::identical_conditionals_retain_native_and_jvm_original_executable_sites',
    'parser::value_origin_policy_contracts::native_self_remove_all_keeps_original_same_expression_equality',
    'resolve::native_spliterator_contracts::nested_native_spliterator_results_resolve_source_overloads_without_physical_authority',
    'resolve::native_spliterator_contracts::source_spliterator_lookalike_keeps_its_selected_result',
    'signature::rng_stream_diagnostics::prepared_concrete_child_interface_return_reports_first_dispatch_and_final_storage',
    'signature::rng_stream_diagnostics::concrete_source_dispatch_normalization_preserves_domains_and_refuses_nonparsed_or_binder',
    'signature::source_spliterator_ingress::tests::original_constructor_native_callback_annotations_require_exact_selected_formals',
    'signature::spliterator_ingress_item_contracts::nullable_ingress_item_feedback_requires_current_source_lineage_and_default_backend',
    'lower::rng_stream_diagnostics::source_object_cursor_birth_preserves_nullable_item_and_public_read_action',
    'lower::rng_stream_diagnostics::source_managed_cursor_birth_projects_the_actual_write_action_to_public_read',
    'lower::rng_stream_diagnostics::synchronized_source_factory_requires_its_actual_owning_callback_channel',
    'signature::source_spliterator_ingress::source_transit_contracts::original_concrete_source_alias_field_and_getter_reach_only_native_destinations',
    'signature::source_spliterator_ingress::source_transit_contracts::source_transit_bootstraps_without_factory_and_refuses_unknown_cycles_and_stale_births',
    'signature::source_spliterator_ingress::source_getter_authority_contracts::source_getter_dispatch_replays_original_flags_body_and_member_backend',
    *('lower::source_callback_entry::contracts::' + name for name in (
        'selected_source_callback_entry_preserves_erased_abi_and_original_source_binding',
        'explicit_object_callback_does_not_acquire_source_entry_cast',
        'source_callback_entry_refuses_missing_stale_and_replaced_authority',
        'original_callback_input_refuses_nominal_forgery_and_foreign_same_leaf',
        'packaged_original_callback_entry_uses_canonical_owner_and_replayed_bindings',
    )),
    *('signature::source_spliterator_ingress::tests::' + name for name in (
        'original_native_facet_binding_keeps_shadows_and_array_positions_distinct',
        'source_view_value_transport_requires_exact_facet_and_valid_array_path',
        'original_native_destination_replays_real_method_namespace_and_shadow',
        'conflicting_original_bindings_invalidate_transported_demands',
        'source_view_backend_replay_refuses_same_rust_replacement_and_changed_provider',
        'original_source_birth_collector_tracks_storage_and_reports_native_split_selection',
        'original_nested_provider_header_requires_exact_ingress_replay',
        'original_parent_arguments_replay_exact_nested_and_cross_unit_source_identity',
        'constructor_type_replay_preserves_original_formals_body_and_argument_syntax',
        'actual_native_int_fixture_replays_split_family_and_implicit_array_children',
        'original_source_birth_collector_refuses_mutated_new_and_provider_body',
        'unproved_iterator_producer_blocks_source_layout_promotion_across_real_aliases',
    )),
    *('lower::native_spliterator::contracts::' + name for name in (
        'original_native_spliterator_split_and_metadata_complete_once',
        'original_native_spliterator_actions_preserve_order_null_and_fallible_capture',
        'original_native_spliterator_call_requires_current_invocation_and_default_backend',
    )),
    'java_source_stream_factory::prepared_original_unit_replay_contracts::prepared_replay_uses_selected_unit_scope_and_retains_full_typed_census',
    'java_source_stream_factory::original_declaring_owner_key_contracts::primitive_poly_factory_replay_rejects_detached_target_body_and_scope',
]
COHORTS['native-rng-stream-contracts'] = {
    'native_source_spliterator_read_contracts': [
        'native_source_spliterator_public_read_preserves_nullable_items_state_and_actions',
    ],
    'native_int_spliterator_contracts': [
        'native_int_spliterator_preserves_split_actions_reentry_and_argument_order',
    ],
    'native_source_concrete_field_contracts': [
        'concrete_source_field_keeps_its_owner_across_nullable_interface_returns',
    ],
    **COHORTS['native-rng-retained-varargs'],
}
UNIT_CONTRACTS['native-rng-stream-contracts'] = list(dict.fromkeys([
    *UNIT_CONTRACTS['native-rng-retained-varargs'],
    *UNIT_CONTRACTS['native-rng-stream-contract-units'],
    'signature::source_spliterator_ingress::source_transit_contracts::original_whole_reference_boundaries_preserve_aliases_and_refuse_unknown_or_retargeted_inputs',
    'lower::rng_stream_diagnostics::nullable_source_cursor_getter_maps_the_completed_value_to_public_read',
    'lower::rng_stream_diagnostics::native_spliterator_erasure_classification_preserves_selected_headers',
    'lower::rng_stream_diagnostics::native_spliterator_field_reads_retain_the_current_complete_header',
    'lower::reference_identity::spliterator_identity_contracts::native_spliterator_identity_requires_complete_current_physical_header',
    'lower::reference_identity::spliterator_identity_contracts::original_native_spliterator_identity_stages_required_nullable_and_effects_once',
    'lower::reference_identity::spliterator_identity_contracts::original_source_managed_and_public_spliterator_views_compare_same_headers',
    'lower::native_spliterator::named_action::contracts::named_source_action_nullable_domain_reaches_storage_and_preserves_original_reference',
    'lower::native_spliterator::named_action::contracts::named_source_action_parameter_and_throwing_callback_use_checked_fallible_bridge',
    'lower::native_spliterator::named_action::contracts::named_source_action_bridge_refuses_missing_original_nominal_forgery_and_backend_replacement',
    'flattened_state_base::selected_constructor_evidence_tests::flattened_state_base_accepts_once_primitive_literal_in_nested_superclass',
    'flattened_state_base::selected_constructor_evidence_tests::flattened_state_base_literal_write_refuses_shadow_reference_effect_and_duplicate',
    'flattened_state_base::selected_constructor_evidence_tests::flattened_state_base_literal_conversion_requires_java_primitive_assignment',
]))
# The iterator seam keeps the complete previously accepted RNG batch and
# adds lazy runtime, checked-effect, exact Item-slot and authority contracts.
COHORTS['native-rng-stream-iterator'] = {
    'native_stream_iterator_contracts': [
        'native_stream_iterator_source_helpers_preserve_lazy_aliases_and_supplier_failure',
    ],
    **COHORTS['native-rng-stream-contracts'],
}
UNIT_CONTRACTS['native-rng-stream-iterator'] = [
    *UNIT_CONTRACTS['native-rng-stream-contracts'],
    'call_plan::stream_iterator_contracts::standard_stream_iterator_and_has_next_use_checked_channels',
    'call_plan::stream_iterator_contracts::iterator_adapters_do_not_acquire_foreign_source_binder_or_provider_authority',
    'expr_shape::inline_cursor_physical_shape_contracts::stream_iterator_keeps_the_complete_inline_and_named_item_slot',
    'expr_shape::inline_cursor_physical_shape_contracts::stream_iterator_shape_does_not_borrow_source_binder_or_replacement_authority',
    'usage::stream_iterator_value_domain_contracts::stream_iterator_transfers_item_domains_without_aliasing_protocol_roots',
    'stdlib::stream_iterator_runtime_contracts::actual_stream_iterator_preserves_lazy_nonclone_headers_retry_quota_and_aliases',
    'exception_plan::native_iterator_contracts::checked_native_iterator_effect_reaches_source_helpers_and_catch_dispatch',
    'exception_plan::native_iterator_contracts::checked_native_iterator_effect_uses_selected_standard_owner_backend_and_handlers',
    'conversion_plan::stream_alias_contracts::native_stream_alias_reborrows_the_actual_value_without_a_facade_marker',
    'conversion_plan::stream_alias_contracts::native_stream_alias_preserves_item_storage_and_independent_null_adapters',
    'conversion_plan::stream_alias_contracts::native_stream_alias_refuses_source_raw_binder_foreign_and_replaced_owners',
    'lower::stream_reference_staging_contracts::selected_stream_item_survives_overlapping_external_summaries_at_source_arguments',
]
# Run the newly added compiler contracts before an expensive preservation
# cycle when repairing a test recipe; the full batch still requires all87.
UNIT_ONLY_COHORTS.add('native-rng-stream-iterator-focused')
COHORTS['native-rng-stream-iterator-focused'] = {}
UNIT_CONTRACTS['native-rng-stream-iterator-focused'] = [
    name for name in UNIT_CONTRACTS['native-rng-stream-iterator']
    if name not in UNIT_CONTRACTS['native-rng-stream-contracts']
]
COHORTS['native-rng-stream-physical-slots'] = {
    'native_nullable_trait_reborrow_contracts': None,
    'native_source_interface_array_identity_contracts': None,
    'native_spliterator_reassignment_contracts': None,
    **COHORTS['native-rng-stream-iterator'],
}
UNIT_CONTRACTS['native-rng-stream-physical-slots'] = [
    *UNIT_CONTRACTS['native-rng-stream-iterator'],
    'lower::reference_identity::source_interface_array_identity_contracts::original_non_sam_interface_array_identity_stages_headers_and_effects',
    'lower::reference_identity::source_interface_array_identity_contracts::current_non_sam_interface_header_refuses_unproved_domains_and_authority',
    'lower::nullable_trait_reborrow_tests::original_nullable_trait_local_reports_committed_carrier_and_reborrows_arguments',
    'lower::nullable_trait_reborrow_tests::original_nullable_source_formal_forwarding_reborrows_without_relabeling_carrier',
    'lower::nullable_trait_reborrow_tests::guarded_nullable_source_conversion_copies_the_physical_optional_header',
    'lower::source_interface_local_storage::contracts::original_conditional_class_headers_select_owned_interface_local_storage',
]
UNIT_ONLY_COHORTS.add('native-rng-stream-physical-slots-focused')
COHORTS['native-rng-stream-physical-slots-focused'] = {}
UNIT_CONTRACTS['native-rng-stream-physical-slots-focused'] = [
    name for name in UNIT_CONTRACTS['native-rng-stream-physical-slots']
    if name not in UNIT_CONTRACTS['native-rng-stream-iterator']
]
COHORTS['native-codec-binary-contracts'] = {
    'throwable_cause_initialization_contracts': None,
    'throwable_runtime_identity_contracts': None,
    'native_source_throwable_birth_contracts': None,
    'native_throwable_cast_contracts': None,
    'source_throwable_owner_contracts': None,
}
# Replay only the original-analysis recipe repair against the same normal
# producer. This host-only cohort does not relabel a failed full batch or
# replace its independently retained compiler/native preservation evidence.
COHORTS['native-source-throwable-owner-original-analysis'] = {
    'source_throwable_owner_contracts': None,
}
COHORTS['native-codec-inherited-throwable-display'] = {
    'native_source_throwable_display_contracts': None,
    'source_throwable_owner_contracts': None,
    'native_source_throwable_birth_contracts': None,
    'native_throwable_cast_contracts': None,
}
COHORTS['native-codec-hex-native-boundaries'] = {
    'native_string_guarded_cast_contracts': None,
    'native_string_byte_factory_contracts': None,
    'native_byte_buffer_views_contracts': None,
    'native_character_digit_contracts': None,
    'buffer_wrap_constructor_contracts': [
        'byte_buffer_wrap_keeps_header_backing_range_state_and_exception_contracts',
        'byte_buffer_wrap_propagates_canonical_backing_through_fields_parameters_and_fresh_arrays',
    ],
}
UNIT_CONTRACTS['native-codec-hex-native-boundaries'] = [
    'call_plan::character_digit_contracts::' + name for name in (
        'native_character_digit_char_selects_exact_int_result_and_evaluates_operands_once',
        'native_character_digit_char_refuses_code_point_overload_and_wrong_member_receipts',
        'native_character_digit_char_requires_current_original_type_and_default_member_backend',
    )
] + [
    'call_plan::native_string_factory_contracts::' + name for name in (
        'native_string_byte_factories_publish_header_results_for_both_original_overloads',
        'qualified_string_factory_contracts_are_exact_and_do_not_escape_to_source_or_mapped_owners',
    )
]
# Continue diagnostic coverage on the same authenticated normal producer after
# a failed earlier host. This subset never replaces the complete batch result.
COHORTS['native-codec-hex-owning-contracts'] = {
    'native_string_byte_factory_contracts': None,
    'native_field_array_snapshot_contracts': None,
    'native_object_super_text_contracts': None,
    **COHORTS['native-codec-hex-native-boundaries'],
}
# Same native checks after a separately guarded compiler-only checkpoint.
# This cohort makes no compiler-unit acceptance claim of its own.
COHORTS['native-codec-hex-owning-runtime'] = dict(COHORTS['native-codec-hex-owning-contracts'])
UNIT_CONTRACTS['native-codec-hex-owning-contracts'] = [
    *UNIT_CONTRACTS['native-codec-hex-native-boundaries'],
    *('signature::native_field_array_snapshot_contracts::' + name for name in (
        'primitive_array_field_snapshot_ownership_covers_all_eight_header_payloads',
        'primitive_array_field_alias_locals_retain_owners_after_reference_replacement',
    )),
    *('resolve::native_object_text::tests::' + name for name in (
        'implicit_and_qualified_object_roots_publish_real_invocations',
        'source_ancestor_override_wins_but_inherited_body_retains_lexical_owner',
        'ordinary_snake_method_and_varargs_overload_do_not_mask_exact_java_member',
        'actual_source_root_and_unknown_external_parent_never_supply_native_authority',
        'package_binder_and_replacement_backends_veto_lookup_and_replay',
        'replay_rejects_missing_inconsistent_or_wrong_declaration_receipts',
        'replay_rechecks_current_parent_override_and_unique_source_identity',
        'normal_resolver_selects_only_actual_super_text_with_original_java_name',
        'receipt_demand_is_separate_from_current_lexical_execution_permission',
    )),
    *('original_java_authority::source_constants::tests::' + name for name in (
        'source_constant_census_keeps_unreferenced_imported_runtime_and_raw_values_separate',
        'source_constant_epoch_rejects_missing_duplicate_wrong_counts_and_type_payloads',
        'source_constant_census_retains_unjoined_record_local_and_anonymous_scope_rows',
    )),
    'stdlib::source_hash_name_contracts::virtual_object_hash_uses_exact_java_name_with_or_without_snake_collision',
    'stdlib::source_object_text_consumer_contracts::erased_source_interface_text_uses_the_selected_virtual_slot',
    'stdlib::source_object_text_consumer_contracts::ordinary_snake_method_is_not_an_interface_java_text_slot',
    'representation_lowering::type_emission_tests::source_hierarchy_display_keeps_the_owning_header_for_virtual_text',
    'exception_plan::field_object_dispatch_contracts::virtual_object_field_effects_reach_implicit_explicit_and_transitive_constructors',
    'lower::source_number_access::tests::unresolved_inherited_call_retains_the_concrete_companion_owner',
    'lower::source_number_access::tests::prepared_inherited_text_call_uses_the_actual_owning_companion',
    'java_hash_plan::tests::ordinary_java_snake_name_never_selects_the_object_hash_protocol',
    'java_hash_plan::tests::hash_planning_distinguishes_value_carriers_and_preserves_source_precedence',
    'original_java_authority::source_constants::tests::source_constant_census_joins_ranking_enum_shapes_as_exact_nonconstants',
    'original_java_authority::source_constants::tests::source_constant_census_distinguishes_member_enum_constants_from_alias_and_scalar_fields',
]
COHORTS['native-codec-hex-native-boundaries-tail-diagnostic'] = {
    name: COHORTS['native-codec-hex-native-boundaries'][name]
    for name in ('native_character_digit_contracts', 'buffer_wrap_constructor_contracts')
}
COHORTS['native-codec-hex-constant-assignment'] = {
    'native_primitive_array_cast_assignment_contracts': None,
    **COHORTS['native-codec-hex-owning-contracts'],
}
UNIT_CONTRACTS['native-codec-hex-constant-assignment'] = [
    *UNIT_CONTRACTS['native-codec-hex-owning-contracts'],
    'lower::native_array_assignment_contracts::original_checked_array_cast_keeps_its_header_through_local_assignment',
    'lower::native_array_assignment_contracts::clearing_optional_result_projection_retains_the_completed_physical_slot',
    'original_java_authority::initializer_types::transport::constant_fields::tests::constant_current_view_joins_explicit_values_through_preparation_merge_and_zero_field_units',
    'original_java_authority::initializer_types::transport::constant_fields::tests::constant_current_view_rejects_same_id_mutations_and_foreign_owned_execution',
]
COHORTS['native-codec-hex-constant-consumers'] = {
    'native_constant_initialization_contracts': None,
    **COHORTS['native-codec-hex-constant-assignment'],
}
UNIT_CONTRACTS['native-codec-hex-constant-consumers'] = [
    *UNIT_CONTRACTS['native-codec-hex-constant-assignment'],
    'class_initialization::tests::settled_copy_layout_survives_runtime_initializer_becoming_rust_const_syntax',
    'class_initialization::tests::settled_copy_layout_rejects_replaced_field_declaration_without_partial_refresh',
    'class_initialization::tests::layout_catalog_includes_nested_and_local_types_and_rejects_clones',
    'class_initialization::constant_tests::owned_runtime_alias_is_initialized_and_failed_frame_does_not_partially_materialize',
    'item_assembly::source_constant_materialization_contracts::owned_metadata_controls_materialization_without_initializer_guesses',
    'item_assembly::source_constant_materialization_contracts::explicit_unowned_compatibility_keeps_legacy_overrides',
    'signature::source_constant_contracts::owned_constant_contracts_drive_storage_nullability_and_shape_environment',
    'signature::source_constant_contracts::owned_constant_pending_is_a_signature_diagnostic',
    'usage::class_initialization_effects::owned_constant_tests::owned_constant_graph_runtime_alias_triggers_and_true_constant_does_not',
    'lower::constant_initialization_contracts::owned_nonconstant_boxed_initializer_executes_its_original_field_store',
]
COHORTS['native-codec-hex-constant-consumers-runtime'] = dict(COHORTS['native-codec-hex-constant-consumers'])
COHORTS['native-codec-hex-nullable-plain'] = {
    'native_sam_completion_contracts': None,
    'native_plain_facade_receiver_contracts': None,
    'native_nullable_sam_contracts': None,
    'null_diagnostic_contracts': None,
    'native_charset_contracts': [
        'native_charset_factories_names_identity_errors_and_escaping_handles_match_java',
        'source_charset_short_name_keeps_precedence_over_the_native_qualified_owner',
    ],
}
COHORTS['native-codec-hex-native-value-origins'] = {
    'native_invalid_value_origin_contracts': None,
    'native_charset_contracts': [
        'native_charset_factories_names_identity_errors_and_escaping_handles_match_java',
        'source_charset_short_name_keeps_precedence_over_the_native_qualified_owner',
    ],
    'native_byte_buffer_original_contracts': None,
    'native_implicit_cast_origin_contracts': None,
}
UNIT_CONTRACTS['native-codec-hex-native-value-origins'] = [
    'lower::reference_identity::native_provider_snapshot_contracts::current_native_provider_aliases_retain_owning_slots_and_refuse_replacements',
    'lower::reference_identity::native_provider_snapshot_contracts::original_native_provider_identity_snapshots_precede_rhs_reference_mutation',
    'native_charset_class_metadata::tests::exact_original_packet_retains_profiles_origins_ancestry_and_provenance',
    'native_charset_class_metadata::tests::packet_rejects_duplicate_missing_malformed_and_unproven_profiles',
] + [
    'native_charset_original_provider::tests::' + name for name in (
        'native_charset_provider_uses_complete_original_and_cached_logical_text_contracts',
        'charset_provider_requires_current_executable_abi_and_identity_layout',
        'charset_provider_rejects_replaced_profile_ancestry_and_operations',
        'owning_charset_selection_replays_lexical_and_source_identity',
    )
] + [
    'runtime_class_origin::native_value_contracts::observed_native_value_origins_require_current_carriers_and_providers',
    'runtime_class_origin::native_value_contracts::observed_roles_do_not_infer_unrecorded_module_or_loader_origins',
]
COHORTS['native-codec-hex-buffer-originals'] = {
    'native_byte_buffer_original_contracts': None,
    'native_byte_buffer_views_contracts': None,
    'native_implicit_cast_origin_contracts': None,
}
UNIT_CONTRACTS['native-codec-hex-buffer-originals'] = [
    'native_byte_buffer_original_provider::tests::' + name for name in (
        'native_buffer_provider_has_complete_operations_and_finite_actual_classes',
        'buffer_provider_refuses_missing_executable_and_selected_operation_authority',
        'owning_buffer_provider_selection_respects_lexical_and_source_namespaces',
    )
] + [
    'external_original_reference_runtime::byte_buffer_contracts::finite_buffer_provider_owns_class_checks_and_platform_registries',
]
COHORTS['native-codec-hex-cast-origins'] = {
    'native_implicit_cast_origin_contracts': None,
    'native_primitive_array_cast_assignment_contracts': None,
    'native_primitive_array_policy_alias_contracts': None,
    'native_erased_array_argument_contracts': None,
    'source_array_header_retention_contracts': [
        'reference_array_typed_clone_runtime',
        'reference_array_clone_cast_standalone',
        'reference_array_clone_cast_production',
    ],
    'array_object_reference_contracts': [
        'erased_array_object_headers_preserve_aliases_nulls_casts_and_operand_order',
    ],
    'synchronized_object_contracts': [
        'erased_array_headers_keep_live_cast_facets_and_checked_stores',
    ],
}
UNIT_CONTRACTS['native-codec-hex-cast-origins'] = [
    'source_origin_membership::tests::' + name for name in (
        'membership_uses_exact_emission_and_original_nested_binary_names_without_constructor_authority',
        'membership_rejects_omitted_duplicate_changed_and_transplanted_namespace_owners',
        'selected_foreign_backends_gain_no_source_membership_and_do_not_veto_other_owners',
        'named_java_package_membership_is_not_an_app_loader_or_native_jdk_origin_receipt',
        'final_facts_revoke_only_the_owner_with_an_authenticated_selected_backend_alias',
        'owning_single_and_batch_entries_preserve_origin_before_local_capture_augmentation',
    )
] + [
    'runtime_class_origin::contracts::' + name for name in (
        'finite_native_origin_rows_require_current_native_backend_authority',
        'boxed_origin_rows_require_builtin_descriptors_and_reject_source_owner_replacement',
        'exact_source_origin_rendering_never_grants_prohibited_package_bootstrap_fallback',
    )
] + [
    'native_byte_buffer_class_evidence::tests::' + name for name in (
        'current_native_buffer_class_read_requires_the_actual_platform_recipe',
        'buffer_class_read_refuses_missing_or_nonexecutable_abi_authority',
        'buffer_class_read_refuses_source_and_selected_foreign_backends',
    )
] + [
    'native_primitive_array_cast_plan::contracts::' + name for name in (
        'original_cast_packet_selects_all_eight_checked_owner_and_nullable_result_contracts',
        'declaration_only_arrays_and_jvm_layout_never_select_the_native_operation',
        'source_object_foreign_operands_and_other_cast_families_do_not_borrow_the_operation',
    )
] + [
    'lower::native_array_cast_effect_contracts::' + name for name in (
        'original_cast_only_array_methods_own_result_boundaries_before_lowering',
        'original_array_cast_effects_reach_forwarders_and_respect_scoped_handlers',
        'original_null_identity_and_numeric_casts_do_not_gain_class_cast_effects',
    )
]
# Supplemental preservation only. The broader cast-origin cohort remains
# unchanged: its old ReferenceArrayCloneCastProbe standalone/production cases
# expose the same Object->Integer[] allocation refusal on the verified
# pre-batch producer and on R5. Keep that FAIL_PRESERVED evidence; this cohort
# finishes the remaining applicable cases, never reclassifies those failures.
COHORTS['native-codec-hex-cast-origin-preservation'] = {
    'source_array_header_retention_contracts': ['reference_array_typed_clone_runtime'],
    'array_object_reference_contracts': [
        'erased_array_object_headers_preserve_aliases_nulls_casts_and_operand_order',
    ],
    'synchronized_object_contracts': [
        'erased_array_headers_keep_live_cast_facets_and_checked_stores',
    ],
}
# The focused implemented Hex cast contract. This is separate from the
# exploratory broader reference-array cohorts above, whose baseline failures
# remain FAIL_PRESERVED and are recorded as open work, never waived or passed.
COHORTS['native-codec-hex-cast-origin-core'] = {
    'native_implicit_cast_origin_contracts': None,
    'native_primitive_array_cast_assignment_contracts': None,
    'native_primitive_array_policy_alias_contracts': None,
    'native_erased_array_argument_contracts': None,
    'source_array_header_retention_contracts': ['reference_array_typed_clone_runtime'],
}
COHORTS['native-codec-hex-factory-diagnostics'] = {
    'native_fresh_array_diagnostic_contracts': None,
    'null_diagnostic_contracts': None,
    'native_array_load_diagnostic_contracts': None,
}
UNIT_CONTRACTS['native-codec-hex-factory-diagnostics'] = [
    'lower::native_primitive_array_cast::factory_null_contracts::direct_factory_arguments_rebind_parameter_local_and_field_invocation_origin',
    'lower::native_primitive_array_cast::factory_null_contracts::factory_children_clear_parent_provenance_and_keep_disabled_diagnostics_disabled',
    'coercion::tests::receiver_failure_override_preserves_operand_and_argument_failures',
    'conversion_lowering::tests::explicit_receiver_failure_keeps_slot_metadata_and_existing_operand_check',
]
COHORTS['native-codec-hex-exception-contracts'] = {
    'native_charset_exception_contracts': None,
    'native_array_load_diagnostic_contracts': None,
    'null_diagnostic_contracts': None,
    'native_charset_contracts': [
        'native_charset_factories_names_identity_errors_and_escaping_handles_match_java',
        'source_charset_short_name_keeps_precedence_over_the_native_qualified_owner',
    ],
}
UNIT_CONTRACTS['native-codec-hex-exception-contracts'] = [
    'resolve::qualified_exception_catch_contracts::qualified_only_exception_catches_follow_positive_import_scope',
    'resolve::qualified_exception_catch_contracts::qualified_only_exception_catches_never_infer_unregistered_short_names',
    'lower::charset_exception_contracts::actual_charset_source_shadow_birth_allocates_before_native_throwable_upcast',
    'lower::charset_exception_contracts::illegal_state_empty_initializer_and_text_contract_keep_backend_authority',
    'stdlib::charset_exception_contracts::qualified_charset_exceptions_keep_binary_names_and_transitive_parent_closure',
    'stdlib::charset_exception_contracts::native_charset_factories_and_effects_keep_qualified_exception_identity_and_raw_message_producer',
    'stdlib::charset_exception_contracts::source_charset_exception_lookalikes_keep_source_binary_identity_and_checked_parent',
    'instantiated_native_ancestry::jdk_member_type_names::charset_exception_member_contracts::charset_exception_member_types_require_exact_qualified_owner_and_visibility',
    'lower::array_load_null_contracts::original_array_load_checks_keep_parameter_opcode_and_nested_index_provenance',
    'lower::array_load_null_contracts::original_array_load_opcode_families_use_source_descriptors',
    'coercion::tests::receiver_failure_override_preserves_operand_and_argument_failures',
    'conversion_lowering::tests::explicit_receiver_failure_keeps_slot_metadata_and_existing_operand_check',
]
COHORTS['native-codec-hex-carrier-borrow'] = {
    'native_facade_borrow_contracts': None,
    'native_byte_buffer_views_contracts': None,
    'native_plain_facade_receiver_contracts': None,
}
UNIT_CONTRACTS['native-codec-hex-carrier-borrow'] = [
    'conversion_plan::native_shared_carrier_alias_contracts::' + name for name in (
        'selected_native_carrier_alias_preserves_owned_temporary_and_nullable_borrows',
        'native_alias_redundant_nominal_matrix_preserves_required_and_nullable_borrows',
        'actual_solved_facade_formal_and_factory_keep_same_native_owner_with_nominal_receipt',
        'native_carrier_alias_requires_current_typed_native_authority_and_exact_storage',
        'native_alias_witness_requires_executable_instance_receiver_not_static_key',
        'admitted_native_alias_family_requires_real_source_binder_alpha_hygiene',
        'synthetic_unit_facade_conversion_remains_a_distinct_contract',
    )
] + [
    'conversion_plan::mapped_numeric_nominal_abi_contracts::' + name for name in (
        'mapped_numeric_nominal_abi_keeps_selected_short_and_qualified_values',
        'mapped_numeric_nominal_abi_denies_source_and_distinct_java_mapping_owners',
        'mapped_numeric_nominal_abi_requires_generic_args_and_complete_value_carrier',
        'mapped_numeric_nominal_abi_requires_positive_selected_type_mapping',
        'mapped_numeric_nominal_abi_borrowed_element_keeps_checked_value',
        'mapped_numeric_nominal_abi_source_element_never_claims_mapped_policy',
        'mapped_numeric_nominal_abi_preserves_legacy_nonmapped_source_alias_proof',
    )
] + [
    'conversion_plan::stream_alias_contracts::' + name for name in (
        'native_stream_alias_reborrows_the_actual_value_without_a_facade_marker',
        'native_stream_alias_preserves_item_storage_and_independent_null_adapters',
        'native_stream_alias_refuses_source_raw_binder_foreign_and_replaced_owners',
    )

] + [
    'slot_render::native_byte_buffer_alias_render_contracts::default_byte_buffer_qualified_owner_renders_same_carrier_and_null_borrow_slots',
    'slot_render::native_byte_buffer_alias_render_contracts::byte_buffer_alias_render_respects_source_foreign_and_selected_backends',
    'scoped_type_parameters::tests::native_bytebuffer_binders_keep_original_scoped_identity',
    'scoped_type_parameters::tests::imported_native_bytebuffer_without_binders_is_unchanged',
    'lower::native_facade_borrow_contracts::original_native_facade_arguments_borrow_their_completed_temporary_headers',
    'lower::native_facade_borrow_contracts::original_native_getter_argument_retains_checked_borrowed_header',
    'coercion::native_borrowed_element_identity_contracts::native_alias_element_identity_keeps_required_check_and_nullable_carrier',
    'coercion::native_borrowed_element_identity_contracts::actual_source_map_getter_and_solved_formal_preserve_selected_reference',
    'coercion::native_borrowed_element_identity_contracts::native_element_identity_refuses_source_binder_backend_and_physical_changes',
    'coercion::native_borrowed_element_identity_contracts::mapped_element_identity_retains_its_separate_selected_policy',
    'coercion::tests::borrow_producers_record_borrow_shapes_for_idempotence',
]
COHORTS['native-codec-hex-nullable-plain-tail'] = {name: COHORTS['native-codec-hex-nullable-plain'][name] for name in ('null_diagnostic_contracts', 'native_charset_contracts')}
COHORTS['native-codec-hex-nullable-plain-charset-tail'] = {'native_charset_contracts': COHORTS['native-codec-hex-nullable-plain']['native_charset_contracts']}
UNIT_CONTRACTS['native-codec-hex-nullable-plain'] = [
    'lower::nullable_plain_contracts::actual_sam_factory_return_keeps_plain_completion_after_constructor_check',
    'class_initialization::plan::tests::selected_appendable_and_int_supplier_descriptors_preserve_char_sequence_defaults',
    'class_initialization::plan::tests::selected_no_default_descriptors_do_not_erase_source_shadow_initializers',
    'class_initialization::plan::tests::selected_text_and_supplier_descriptors_refuse_unproved_names_scopes_and_backends',
    'resolve::structured_capture_contracts::structured_lambda_operands_retain_actual_outer_binding_ids',
    'resolve::structured_capture_contracts::structured_scope_locals_do_not_become_creator_captures',
    'resolve::structured_capture_contracts::try_resources_do_not_leak_into_catch_finally_or_following_scope',
    'resolve::structured_capture_contracts::constructor_arguments_keep_enclosing_capture_and_nested_owner',
    'resolve::structured_capture_contracts::catch_parameter_binding_is_preserved_for_a_nested_callback',
    'lower::nullable_plain_contracts::native_sam_converted_slot_survives_initialization_and_repeated_assignment',
    'lower::nullable_plain_contracts::actual_escaping_charset_lambdas_capture_owned_parameter_slots',

    'usage::class_initialization_effects::owned_constant_tests::owned_camel_case_active_uses_keep_selected_declaration_key_and_reject_storage_collision',
    'call_plan::typed_receiver_facade_contracts::solved_receiver_type_selects_plain_facade_without_fabricating_invocation',
    'call_plan::typed_receiver_facade_contracts::solved_receiver_type_refuses_source_binder_unknown_and_mapped_backends',
    'coercion::tests::receiver_failure_override_preserves_operand_and_argument_failures',
    'conversion_lowering::tests::explicit_receiver_failure_keeps_slot_metadata_and_existing_operand_check',
    'lower::nullable_plain_contracts::plain_facade_receiver_check_has_exact_field_origin_and_callback_permission',
    'lower::nullable_plain_contracts::retained_plain_receiver_is_captured_before_rebinding_arguments',
    'lower::nullable_plain_contracts::full_native_receiver_owner_keeps_its_static_initialization_plan',
]

UNIT_CONTRACTS['native-codec-inherited-throwable-display'] = [
    'lower::source_throwable_display::contracts::' + name for name in (
        'inherited_throwable_text_uses_original_owner_and_logical_native_base',
        'inherited_throwable_text_refuses_exact_source_virtual_getter_callbacks',
        'inherited_throwable_text_requires_current_authority_and_audited_native_text',
    )
] + [
    'lower::source_default_object_string_shape_contracts::source_inherited_throwable_string_publishes_one_required_header_before_equals',
    'lower::source_default_object_string_shape_contracts::source_default_string_plan_preserves_nullable_override_and_java_snake_method',
    'stdlib::source_object_string_collision_contracts::ordinary_java_snake_display_uses_exact_shared_header_or_requires_repair',
    'lower::source_default_object_string_shape_contracts::borrowed_throwable_formatter_does_not_invoke_ordinary_java_snake_method',
    'lower::source_default_object_string_shape_contracts::borrowed_object_snake_formatter_refuses_missing_header_without_poisoning_java_protocol',
    'aliasing::source_object_erasure_contracts::source_object_erasure_keeps_immutable_headers_under_conservative_virtual_effects',
    'aliasing::source_object_erasure_contracts::source_object_erasure_requires_current_slots_complete_variants_and_native_transport',
]
UNIT_CONTRACTS['native-codec-binary-contracts'] = [
    *('call_plan::source_abi_contracts::' + name for name in (
        'source_implicit_constructor_keeps_abi_despite_external_same_leaf_arities',
        'genuine_external_constructor_arity_survives_source_leaf_collision',
        'source_overloaded_constructor_keeps_its_selected_member_name',
        'inherited_abstract_interface_overloads_keep_actual_parent_abi',
        'inherited_contract_context_naming_is_idempotent_and_order_independent',
        'declared_interface_override_does_not_borrow_ancestor_abi',
    )),
    *('lower::native_throwable_init_cause::contracts::' + name for name in (
        'native_init_cause_stages_argument_before_null_check_and_returns_exact_envelope',
        'init_cause_original_receiver_diagnostic_survives_owning_capture',
        'init_cause_shape_publication_requires_both_representable_captures',
        'init_cause_missing_source_virtual_text_projection_is_explicit_repair',
        'source_child_cause_inherited_text_and_native_cast_keep_known_callback_domain',
        'null_cause_does_not_require_virtual_text_projection_even_with_known_overrides',
        'unrelated_text_methods_and_disjoint_throwable_domain_do_not_block_codec_shape',
        'init_cause_unknown_source_ancestry_never_proves_callback_absence',
        'source_init_cause_exports_existing_owner_before_calling_native_state',
        'source_init_cause_override_and_foreign_mapping_keep_their_selected_contract',
        'super_init_cause_preserves_intervening_source_override_with_or_without_resolution',
        'throwable_constructor_overload_not_runtime_null_decides_initialization_state',
        'implicit_source_throwable_birth_and_inherited_text_keep_dynamic_class',
    )),
]
COHORTS['native-codec-canonical-primitive-arrays'] = {
    'native_primitive_array_policy_alias_contracts': None,
    'native_primitive_array_policy_factory_contracts': None,
    'native_erased_array_argument_contracts': None,
    **COHORTS['native-codec-binary-contracts'],
}
COHORTS['native-codec-canonical-primitive-arrays-runtime'] = {
    **COHORTS['native-codec-canonical-primitive-arrays'],
}
COHORTS['native-codec-canonical-primitive-arrays-runtime-tail'] = {
    name: selection for name, selection in COHORTS['native-codec-canonical-primitive-arrays-runtime'].items()
    if name != 'native_erased_array_argument_contracts'
}
COHORTS['native-codec-canonical-primitive-array-factory-diagnostic'] = {
    'native_primitive_array_policy_factory_contracts': None,
}
UNIT_CONTRACTS['native-codec-canonical-primitive-arrays'] = [
    *UNIT_CONTRACTS['native-codec-binary-contracts'],
    'lower::native_primitive_array_cast::contracts::escaping_dense_matrix_rows_require_a_retained_row_representation',
    'lower::native_primitive_array_cast::contracts::dimensioned_primitive_array_erasure_binds_all_eight_exact_payloads_once',
    'conversion_plan::native_string_instanceof_contracts::qualified_native_string_instanceof_uses_the_selected_owning_header_for_both_null_shells',
    'conversion_plan::native_string_instanceof_contracts::qualified_native_string_instanceof_does_not_override_source_layout_or_backend_guards',
    'lower::native_string_instanceof_contracts::original_qualified_string_instanceof_keeps_its_header_after_null_refinement_and_source_shadowing',
    'lower::reference_identity::primitive_array_contracts::canonical_primitive_array_identity_captures_actual_cast_headers_in_java_order',
    'lower::reference_identity::primitive_array_contracts::canonical_primitive_array_identity_declines_unproved_layout_views_and_worlds',
    'original_java_authority::executable_selection::tests::owned_array_clone_keeps_type_operands_without_inventing_executable_class_owner',
    *('native_primitive_array_policy::tests::' + name for name in (
        'actual_primitive_casts_select_exact_classes_without_unrelated_arrays',
        'inline_erasure_births_fields_returns_locals_and_actual_call_arguments_select_policy',
        'aliases_and_shadowed_local_types_select_actual_array_class',
        'conditional_fresh_values_and_native_object_suppliers_keep_erasure_context',
        'actual_source_callback_descriptor_selects_erased_array_result_only',
        'descriptor_boundary_accepts_all_eight_primitive_classes_and_only_outer_nullable',
        'source_object_shadow_and_declaration_only_arrays_do_not_mint_native_erasure',
        'selected_native_descriptor_cannot_select_jvm_reference_layout',
    )),
    *('signature::canonical_primitive_array_contracts::' + name for name in (
        'source_array_storage_contract_is_seeded_before_graph_in_every_declared_slot',
        'read_mutate_and_varargs_source_formals_preserve_the_same_canonical_array_header',
        'actual_source_mutation_constraints_normalize_cell_borrow_before_final_owning_abi',
        'nullable_source_array_projection_and_weak_native_producers_are_distinct_contracts',
        'canonical_arrays_project_only_actual_native_stored_children_not_phantom_or_matrix_rows',
        'source_array_child_policy_respects_provider_overrides_and_source_shadows',
        'source_canonical_array_projection_preserves_the_non_native_world_contract',
    )),
]
UNIT_CONTRACTS['native-ranking-operation-surfaces'] = [
    *('stdlib::native_operation_surface_contracts::' + name for name in (
        'original_native_defaults_and_callback_definitions_do_not_receive_global_name_stubs',
        'source_composition_surface_requires_current_original_default_and_backend',
        'callback_object_surface_suppression_requires_admitted_current_definition_and_operation',
        'actual_native_callback_equals_is_explicitly_refused_without_stealing_source_override',
    )),
    *('lower::native_functional_equals_contracts::' + name for name in (
        'native_functional_equals_refuses_identity_without_original_virtual_dispatch',
        'native_functional_equals_refusal_preserves_reference_operator_and_source_override',
    )),
    *('stdlib::current_native_functional_definition_contracts::' + name for name in (
        'current_native_definition_requires_descriptor_scope_and_physical_carrier_agreement',
        'declaration_only_native_requests_keep_exact_scopes_and_runtime_dependencies_without_string_identity',
    )),
    *('lower::source_native_generic_composition_contracts::' + name for name in (
        'callable_planning_retains_owned_symbols_without_promoting_legacy_replay',
        'source_default_generic_composition_uses_solved_managed_input_and_result_domains',
        'source_default_literal_null_creation_stages_original_owner_without_native_placeholder',
        'source_composition_completes_getter_and_constructor_before_owner_capture_once',
        'source_generic_composition_declines_declaring_parent_backend_replacements',
    )),
]
COHORTS['native-cli-property-preservation'] = {
    'native_system_property_contracts': None,
    **COHORTS['native-cli-character-capture-preservation'],
}
UNIT_CONTRACTS['native-completed-parent-reflection'] = [
    'completed_source_publication::contracts::completed_publication_replays_hidden_cells_and_native_empty_list',
    'completed_source_publication::contracts::completed_publication_rejects_backend_and_constructor_body_drift',
    'completed_source_publication::contracts::completed_publication_does_not_admit_arbitrary_initializers_or_early_escape',
    'completed_source_publication::contracts::completed_publication_rejects_stale_final_child_slot_and_forged_noarg_origin',
    'lower::source_parent_class_projection::contracts::original_parent_projection_requires_actual_emitted_owning_header_conversion',
    'lower::source_parent_class_projection::contracts::original_parent_projection_rejects_stale_body_missing_emission_and_backend_override',
    'lower::parent_interface_projection::contracts::original_parent_carrier_interface_conversion_reuses_every_owning_leaf_adapter',
    'lower::parent_interface_projection::contracts::original_parent_carrier_interface_conversion_refuses_stale_catalogue_and_missing_variant',
    'lower::parent_interface_projection::contracts::original_parent_interface_cast_preserves_nullable_fallible_source_completion_once',
    *UNIT_CONTRACTS['native-late-empty-header'],
]


UNIT_ONLY_COHORTS.add('native-cli-value-producer-contracts')
COHORTS['native-cli-value-producer-contracts'] = {}
UNIT_CONTRACTS['native-cli-value-producer-contracts'] = [
    'lower::static_import_original_contracts::mixed_package_original_static_array_uses_selected_source_field_producer',
    'lower::static_import_original_contracts::selected_source_static_constants_keep_dedicated_producers_and_arrays_require_emission',
    *('lower::native_path::trace_contracts::' + name for name in (
        'original_path_factory_slots_consume_the_selected_native_producer',
        'original_path_local_declaration_uses_native_factory_in_actual_method_body',
        'original_path_factory_slot_keeps_null_input_and_declines_uri_or_source_owner',
    )),
    'lower::nullable_array_result_contracts::original_nullable_array_child_ternary_full_method_diagnostic',
    *UNIT_CONTRACTS['native-cli-primary-selection-diagnostics'],
]


COHORTS['native-cli-value-producer-runtime'] = {
    'source_static_imports': [
        'mixed_package_static_array_import_preserves_initialization_and_live_headers',
        'assembled_static_imports_execute_source_bodies_instead_of_facades',
    ],
    'native_path_original_contracts': [
        'original_qualified_paths_sam_preserves_native_path_behavior',
    ],
    'native_nullable_array_child_contracts': None,
}

COHORTS['native-cli-nullable-array-runtime'] = {'native_nullable_array_child_contracts': None}

UNIT_ONLY_COHORTS.add('native-cli-provider-display-contracts')
COHORTS['native-cli-provider-display-contracts'] = {}
UNIT_CONTRACTS['native-cli-provider-display-contracts'] = [
    'stdlib::external_facade_generic_carrier_tests::selected_original_path_text_excludes_nominal_aliases_only_in_its_emission_domain',
    'stdlib::external_facade_generic_carrier_tests::original_text_registry_exclusion_rechecks_source_and_same_path_backend_override',
    'stdlib::external_facade_generic_carrier_tests::original_text_registry_exclusion_requires_unambiguous_physical_provider_inventory',
    'stdlib::external_facade_generic_carrier_tests::mapped_display_downcasts_reuse_the_canonical_runtime_carrier',
    'stdlib::external_facade_generic_carrier_tests::native_class_display_uses_original_token_registry_without_nominal_facade',
    'stdlib::native_date_facade_contracts::selected_native_date_text_uses_original_registry_without_nominal_display',
    'stdlib::field_source_identity_contracts::canonical_source_display_uses_owned_protocol_not_external_facade',
]



UNIT_CONTRACTS['native-codec-hex-buffer-originals'] += UNIT_CONTRACTS['native-cli-provider-display-contracts']
UNIT_CONTRACTS['native-codec-hex-native-value-origins'] += UNIT_CONTRACTS['native-codec-hex-buffer-originals']

# Declaration-authority prerequisite only: these checks do not grant native
# constructor effects, Source callbacks or whole-Hex acceptance.
UNIT_ONLY_COHORTS.add('native-constructor-selection-preparation')
COHORTS['native-constructor-selection-preparation'] = {}
UNIT_CONTRACTS['native-constructor-selection-preparation'] = [
    'original_java_authority::constructor_selection::tests::owned_javac_edges_keep_declared_erasure_private_nests_and_implicit_anchors',
    'original_java_authority::constructor_selection::tests::malformed_constructor_records_reject_descriptors_spans_origins_and_implicit_sites',
    'original_java_authority::constructor_selection::prepared_tests::prepared_constructor_selections_retain_exact_overloads_contexts_and_chain_sites',
    'original_java_authority::constructor_selection::prepared_tests::prepared_constructor_selections_refuse_stale_and_nonmatching_raw_census',
]

COHORTS['native-source-throwable-cause-text'] = {
    'native_source_throwable_virtual_text_contracts': None,
}
COHORTS['native-source-throwable-getter-super'] = {
    'native_source_throwable_getter_super_contracts': None,
}
# Targeted unchanged Codec string, Ranking callback/array and RNG default-view
# boundaries. Host-only reuse does not replace full corpus acceptance receipts.
COHORTS['native-codec-throwable-boundary-preservation'] = {
    'codec_string_producer_contracts': ['codec_string_producers_production_contract'],
    'statistics_lowering_contracts': [
        'native_functional_parent_views_preserve_identity_nulls_and_array_domains',
        'functional_array_domains_preserve_source_inputs_results_and_retained_aliases',
    ],
    'source_interface_self_view_contracts': ['inherited_defaults_keep_their_contract_in_production_assembly'],
}
# Keep the failed Codec boundary visible while independently measuring the
# remaining unchanged contracts. This tail cannot pass the full cohort.
COHORTS['native-codec-throwable-boundary-preservation-tail'] = {
    name: tests for name, tests in COHORTS['native-codec-throwable-boundary-preservation'].items()
    if name != 'codec_string_producer_contracts'
}
UNIT_CONTRACTS['native-source-throwable-cause-text'] = [
    *UNIT_CONTRACTS['native-constructor-selection-preparation'],
    'resolve::value_field_staticness_contracts::exact_lexical_value_fields_exclude_type_selectors_before_hiding',
    'usage::class_initialization_effects::tests::ordinary_constructor_parameters_and_locals_shadow_static_initialization_fields',
    'lower::source_throwable_native_base_contracts::qualified_source_field_receiver_uses_its_declared_native_base_without_field_donation',
    *('lower::native_throwable_init_cause::contracts::' + name for name in (
        'native_init_cause_stages_argument_before_null_check_and_returns_exact_envelope',
        'init_cause_original_receiver_diagnostic_survives_owning_capture',
        'init_cause_shape_publication_requires_both_representable_captures',
        'source_init_cause_exports_existing_owner_before_calling_native_state',
        'source_init_cause_override_and_foreign_mapping_keep_their_selected_contract',
        'super_init_cause_preserves_intervening_source_override_with_or_without_resolution',
        'throwable_constructor_overload_not_runtime_null_decides_initialization_state',
        'implicit_source_throwable_birth_and_inherited_text_keep_dynamic_class',
        'init_cause_missing_source_virtual_text_projection_is_explicit_repair',
        'source_child_cause_inherited_text_and_native_cast_keep_known_callback_domain',
        'init_cause_current_text_contract_still_requires_later_exact_companion_emission',
        'init_cause_current_text_contract_rejects_replaced_native_getter_backend',
        'null_cause_does_not_require_virtual_text_projection_even_with_known_overrides',
        'unrelated_text_methods_and_disjoint_throwable_domain_do_not_block_codec_shape',
        'init_cause_unknown_source_ancestry_never_proves_callback_absence',
        'init_cause_callback_effect_survives_validation_catches_but_not_throwable_catch',
    )),
    *('native_throwable_constructor_operation::tests::' + name for name in (
        'exact_original_native_descriptors_select_four_distinct_state_roles',
        'current_backend_replacements_and_jvm_world_cannot_borrow_native_state_roles',
        'source_targets_and_assertion_object_detail_do_not_become_cause_state_operations',
        'source_super_constructor_state_checks_override_sensitive_receiver_paths',
    )),
    *('lower::source_throwable_virtual_text::contracts::' + name for name in (
        'exact_companion_text_normalization_preserves_nullable_and_result_channels',
        'original_text_census_requires_direct_declarations_and_rejects_signature_donation',
        'native_fallback_exports_original_owner_and_bypasses_only_selected_slot',
    )),
]

# One coherent getter/super batch, retaining constructor and boundary coverage.
COHORTS['native-source-throwable-getter-super'].update({
    'native_source_throwable_virtual_text_contracts': None,
    **COHORTS['native-codec-throwable-boundary-preservation'],
})
UNIT_CONTRACTS['native-source-throwable-getter-super'] = [
    'lower::native_throwable_init_cause::contracts::source_capture_materializes_fallible_birth_before_exporting_its_original_owner',
    'lower::native_throwable_init_cause::contracts::source_capture_keeps_existing_header_alias_without_a_second_allocation',
    'lower::native_throwable_init_cause::contracts::source_capture_does_not_wrap_a_constructor_that_already_owns_its_header',
    'lower::native_throwable_text::contracts::native_text_common_shape_precedes_facade_required_summary',
    'lower::native_throwable_text::contracts::native_text_actual_nullable_argument_does_not_add_second_option_shell',
    'lower::native_throwable_text::contracts::native_text_common_shape_keeps_lexical_required_and_source_selected_contracts',
    'usage::native_throwable_text_contracts::selected_nullable_text_results_flow_into_source_argument_signatures',
    *UNIT_CONTRACTS['native-source-throwable-cause-text'],
    *('original_java_authority::prepared_method_selection::tests::' + name for name in (
        'prepared_method_catalogue_retains_actual_super_source_overload_and_initializer_selections',
        'prepared_method_catalogue_refuses_duplicate_rows_and_missing_authority_never_guesses',
    )),
    *('resolve::native_throwable_text::tests::' + name for name in (
        'original_native_throwable_text_resolution_preserves_lexical_virtual_and_source_selection',
        'native_throwable_text_logical_annotation_requires_origin_exact_receipt_and_backend',
    )),
    *('lower::source_throwable_display::contracts::' + name for name in (
        'inherited_throwable_text_uses_original_owner_and_logical_native_base',
        'inherited_throwable_text_uses_checked_owning_source_virtual_getters',
        'inherited_throwable_text_requires_current_authority_and_audited_native_text',
        'owning_text_rejects_replaced_native_backend_and_header',
        'owning_text_reconciles_exact_primary_and_namespace_declaration_copies',
    )),
    *('lower::native_throwable_text::contracts::' + name for name in (
        'native_envelope_getter_uses_nullable_checked_owner_capture_and_callback_effect',
        'lexical_super_keeps_nullable_base_message_and_requires_original_owning_header',
        'text_callback_error_is_not_absorbed_by_exception_catch',
        'text_call_cannot_borrow_another_current_field_initializer_frame',
        'text_call_cannot_borrow_another_current_instance_initializer_block',
    )),
    'usage::native_throwable_text_contracts::selected_text_markers_keep_actual_deferred_nullable_void_and_native_lambda_keys',
    'usage::native_throwable_text_contracts::selected_nullable_text_results_flow_through_native_callback_signatures_and_storage',
    'usage::native_throwable_text_contracts::callback_root_catch_requires_native_owner_and_rejects_narrow_shadow_and_backend',
    *('native_operation_backend::tests::' + name for name in (
        'source_namespaces_do_not_veto_unrelated_qualified_native_owners',
        'external_alias_and_same_rust_backend_replacements_still_veto_native_owners',
        'source_member_rows_and_selected_lookup_tails_use_exact_source_namespaces',
    )),
    'native_throwable_text_operation::tests::native_body_and_virtual_slot_have_distinct_nullability_and_dispatch',
    'signature::super_return_nullability_contracts::lexical_super_return_does_not_borrow_current_override_nullability',
]

# Owned superclass selection is TYPE-only; native readiness and executable
# initialization gates remain independent. Run new guards before longer tests.
COHORTS['native-owned-initialization-hierarchy'] = dict(COHORTS['native-source-throwable-getter-super'])
OWNED_INITIALIZATION_ENTRY_CONTRACTS = [
    'class_initialization::plan::tests::owned_recursive_header_transport_preserves_default_interface_dependency',
    'class_initialization::plan::tests::owned_recursive_header_transport_accepts_source_bound_without_initializing_it',
    'class_initialization::plan::tests::owned_recursive_header_transport_qualifies_source_arguments_and_preserves_shape',
    'class_initialization::plan::tests::owned_recursive_header_transport_keeps_interface_order_binders_and_native_names',
    'class_initialization::plan::tests::owned_superclass_accepts_actual_published_nested_source_qualification',
    'class_initialization::plan::tests::owned_superclass_qualification_keeps_original_parent_above_child_member_shadow',
    'class_initialization::plan::tests::owned_superclass_qualification_preserves_generic_arguments_and_rejects_wire_collision',
    'class_initialization::plan::tests::owned_superclass_qualification_requires_real_resolver_publication_and_source_target',
    'class_initialization::plan::tests::owned_javac_wildcard_charset_superclass_is_only_external_dependency_metadata',
    'class_initialization::plan::tests::owned_superclass_plan_rejects_foreign_copied_stale_or_changed_inputs',
    'class_initialization::plan::tests::owned_superclass_preserves_source_order_and_rejects_nested_owner_relocation',
    'class_initialization::plan::tests::supplied_unowned_superclass_replay_never_retries_raw_compatibility',
    'usage::native_throwable_text_contracts::owned_initialization_keeps_selected_external_superclass_separate_from_native_readiness',
]
UNIT_CONTRACTS['native-owned-initialization-hierarchy'] = list(dict.fromkeys([
    *OWNED_INITIALIZATION_ENTRY_CONTRACTS,
    *UNIT_CONTRACTS['native-source-throwable-getter-super'],
    'class_initialization::plan::tests::superclass_then_default_interface_dfs_left_to_right_deduplicates_diamonds',
    'class_initialization::plan::tests::interface_own_initialization_excludes_supers_and_static_private_abstract_methods',
    'class_initialization::plan::tests::unknown_external_interfaces_require_complete_descriptor_receipts',
    'class_initialization::plan::tests::stale_hierarchy_and_interface_cycle_do_not_publish_a_plan',
    'class_initialization::plan::tests::exact_original_owner_selection_preserves_nested_same_leaf_interfaces',
    'class_initialization::plan::tests::field_only_materialization_keeps_original_expression_and_callback_identity',
    'class_initialization::plan::tests::measured_native_number_and_char_sequence_prerequisites_are_exact',
    'class_initialization::plan::tests::binding_and_resolution_reuse_each_canonical_field_lambda',
    'class_initialization::plan::tests::field_copy_refresh_rejects_mutated_or_stale_execution_steps',
    'class_initialization::plan::tests::field_copy_refresh_requires_one_unchanged_owner_and_initializer_header',
    'class_initialization::plan::tests::cli_builder_supplier_has_no_default_initialization_dependency',
    'class_initialization::plan::tests::native_consumer_empty_initialization_retains_its_default_interface_dependency',
    'class_initialization::plan::tests::source_consumer_cannot_borrow_the_native_empty_initialization_proof',
    'class_initialization::plan::tests::source_default_interface_after_native_consumer_keeps_order_and_own_initialization',
    'class_initialization::plan::tests::static_copy_capture_requires_exact_source_and_synthetic_endpoints',
    'class_initialization::plan::tests::static_copy_refresh_preserves_binding_identity_and_source_positions',
    'class_initialization::plan::tests::static_copy_refresh_rejects_stale_original_reordering_and_duplicate_headers_atomically',
    'class_initialization::plan::tests::native_unary_operator_traverses_function_declared_defaults_with_empty_initialization',
    'class_initialization::plan::tests::native_function_empty_prerequisite_preserves_source_default_marker_order_and_body',
    'class_initialization::plan::tests::function_initialization_refuses_source_foreign_stale_and_replaced_backends',
    'class_initialization::plan::tests::spliterator_initialization_keeps_transitive_default_interfaces_and_source_effects',
    'class_initialization::plan::tests::spliterator_initialization_refuses_foreign_stale_and_replaced_ancestors',
    'class_initialization::plan::tests::selected_appendable_and_int_supplier_descriptors_preserve_char_sequence_defaults',
    'class_initialization::plan::tests::selected_no_default_descriptors_do_not_erase_source_shadow_initializers',
    'class_initialization::plan::tests::selected_text_and_supplier_descriptors_refuse_unproved_names_scopes_and_backends',
    'class_initialization::plan::tests::owned_javac_wildcard_charset_superclass_is_only_external_dependency_metadata',
    'class_initialization::plan::tests::owned_superclass_plan_rejects_foreign_copied_stale_or_changed_inputs',
    'class_initialization::plan::tests::owned_superclass_preserves_source_order_and_rejects_nested_owner_relocation',
    'class_initialization::plan::tests::supplied_unowned_superclass_replay_never_retries_raw_compatibility',
]))

# Retained targeted namespace/catch diagnostic recipe from R4. It does not
# replace the complete getter/super cohort or its full unit census.
COHORTS['native-source-throwable-getter-super-recipe-repair'] = dict(
    COHORTS['native-source-throwable-getter-super'])
UNIT_CONTRACTS['native-source-throwable-getter-super-recipe-repair'] = [
    'usage::native_throwable_text_contracts::callback_root_catch_requires_native_owner_and_rejects_narrow_shadow_and_backend',
]

UNIT_ONLY_COHORTS.add('diagnostic-output-selection')
COHORTS['diagnostic-output-selection'] = {}
UNIT_CONTRACTS['diagnostic-output-selection'] = [
    'diagnostic_output_contracts::diagnostic_inventory_equals_full_while_legacy_emission_stays_restricted',
    'diagnostic_output_contracts::diagnostic_selected_body_matches_fresh_full_context_serial_and_parallel',
    'diagnostic_output_contracts::diagnostic_invalid_selection_and_all_inputs_never_erase_scope',
]
COHORTS['diagnostic-output-cli'] = {}
COHORTS['native-cli-static-field-trace'] = {'native_nullable_source_converter_contracts': None}
CLI_UNIT_CONTRACTS = {
    'diagnostic-output-cli': [
        'diagnostic_output_contracts::diagnostic_output_cli_rejects_deployment_filter_combination',
        'diagnostic_output_contracts::diagnostic_marker_is_ineligible_even_when_every_input_is_selected',
    ],
}


# Constructor effects only; selected metadata grants no Charset base execution.
COHORTS['native-charset-constructor-effects'] = dict(COHORTS['native-source-throwable-getter-super'])
UNIT_CONTRACTS['native-charset-constructor-effects'] = [
    'lower::native_path_original_contracts::owned_native_charset_constructor_keeps_result_and_initializer_phase_order',
    *('call_plan::native_string_factory_contracts::' + name for name in (
        'native_string_charset_constructor_plans_select_exact_short_and_qualified_provider',
        'native_string_charset_constructor_plans_reject_foreign_source_binder_and_replacement_backends',
        'owned_resolved_charset_getter_keeps_native_string_array_constructor_and_retained_array',
    )),
    *('original_string_type_binding::raw_merge_image_contracts::' + name for name in (
        'raw_images_replay_actual_colliding_root_merge_in_both_namespace_modes',
        'raw_images_reject_arbitrary_names_bodies_headers_and_incomplete_retained_units',
    )),
    *('original_string_type_binding::member_type_transport::tests::' + name for name in (
        'owned_class_member_transport_retains_exact_declared_graph_and_fresh_entry',
        'source_canonical_looking_string_never_receives_class_name_transport',
    )),
    *('resolve::unit_imports::tests::' + name for name in (
        'owned_class_formals_survive_unproved_native_parent_without_lexical_bypass',
        'owned_class_formal_masks_refuse_changed_copied_and_cross_member_schemas',
        'signature_imports_original_a170_raw_and_prepared_owner_identity',
        'signature_imports_prepared_mismatch_and_stale_legacy_have_no_authority',
        'scoped_formals_nearest_ambiguous_member_blocks_import_fallback',
        'scoped_formals_class_method_and_enclosing_binders_keep_identity',
        'scoped_formals_recurse_arrays_generic_arguments_and_constructor_params',
        'scoped_formals_inherited_member_shadows_outer_binder_only_in_body',
    )),
    *('native_charset_constructor_effect::tests::' + name for name in (
        'owned_charset_super_selection_publishes_only_possible_validation_effects',
        'charset_effect_requires_fresh_unchanged_owned_constructor_body_and_header',
        'source_charset_shadow_and_new_expression_cannot_borrow_native_super_effects',
    )),
    *('exception_plan::native_charset_constructor::tests::' + name for name in (
        'owned_charset_super_validation_is_seeded_outside_constructor_body_catches',
        'charset_validation_result_propagates_through_source_super_this_new_and_callers',
        'charset_validation_seeds_refuse_unowned_changed_source_and_replaced_backends',
    )),
    'native_throwable_constructor_operation::tests::exact_original_native_descriptors_select_four_distinct_state_roles',
    'native_throwable_constructor_operation::tests::current_backend_replacements_and_jvm_world_cannot_borrow_native_state_roles',
    'native_throwable_constructor_operation::tests::source_targets_and_assertion_object_detail_do_not_become_cause_state_operations',
    'usage::native_throwable_text_contracts::owned_initialization_keeps_selected_external_superclass_separate_from_native_readiness',
]



# Preparation only: owned Charset base layouts and constructor proof transport.
# This gate does not establish emitted-runtime or whole-Hex acceptance.
UNIT_ONLY_COHORTS.add('native-charset-base-layout')
COHORTS['native-charset-base-layout'] = {}
UNIT_CONTRACTS['native-charset-base-layout'] = [
    'lower::native_path_original_contracts::owned_native_charset_constructor_keeps_result_and_initializer_phase_order',
    *('resolve::unit_imports::tests::' + name for name in (
        'owned_constructor_class_atoms_reach_new_chain_and_generic_refresh',
        'owned_constructor_class_atom_receipt_loss_is_conservative',
        'owned_constructor_class_atoms_use_real_enclosing_types_not_package_prefixes',
        'owned_class_formals_survive_unproved_native_parent_without_lexical_bypass',
        'owned_class_formal_masks_refuse_changed_copied_and_cross_member_schemas',
    )),
    *('lower::native_path_original_contracts::charset_initialization_contracts::' + name for name in (
        'owned_charset_bootstrap_precedes_source_default_interface_and_own_initializer',
        'owned_charset_bootstrap_does_not_discharge_a_missing_raw_source_initializer',
    )),
    *('native_charset_base_layout::tests::' + name for name in (
        'owned_charset_layout_reaches_signatures_and_fields_without_reference_exports',
        'owned_charset_layout_rejects_changed_shadowed_collision_and_backend_frames',
        'charset_layout_merge_keeps_plain_rows_and_rejects_conflicting_packets',
        'raw_preparation_declines_native_layout_without_rejecting_unrelated_translation',
    )),
    *('native_charset_constructor_effect::tests::' + name for name in (
        'owned_charset_super_selection_publishes_only_possible_validation_effects',
        'charset_effect_requires_fresh_unchanged_owned_constructor_body_and_header',
        'source_charset_shadow_and_new_expression_cannot_borrow_native_super_effects',
    )),
]

# Native policy state and bulk membership across local/synchronized headers.
COHORTS['native-charset-base-construction-diagnostic'] = {
    'native_charset_exception_contracts': None,
    'native_charset_base_construction_contracts': None,
    **COHORTS['native-source-throwable-getter-super'],
}
# Diagnose the remaining fixture after an exception-host failure. This does
# not turn the failed full cohort into a pass; compiled producer equality is
# still mandatory when replaying the normal pair.
COHORTS['native-charset-base-construction-runtime-tail'] = {
    'native_charset_base_construction_contracts': None,
}

UNIT_ONLY_COHORTS.add('native-charset-exception-admission')
COHORTS['native-charset-exception-admission'] = {}
UNIT_CONTRACTS['native-charset-exception-admission'] = [
    *UNIT_CONTRACTS['native-charset-base-layout'],
    *('lower::native_path_original_contracts::native_text_identity_refinement_contracts::' + name for name in (
        'owned_native_text_identity_refines_local_reads_but_keeps_field_shells',
        'owned_native_text_identity_completes_checked_operands_once_left_to_right',
    )),
    *('lower::native_path_original_contracts::source_throwable_upcast_contracts::' + name for name in (
        'owned_source_throwable_upcast_retains_owner_at_return_and_borrow_boundaries',
        'owned_source_throwable_upcast_requires_native_target_and_positive_ancestry',
    )),
    *('native_throwable_constructor_operation::tests::' + name for name in (
        'native_icne_constructor_keeps_nullable_name_role_and_current_backend_dependencies',
        'native_icne_source_super_refuses_known_fill_in_stack_trace_overrides_and_stale_bodies',
    )),
    *('lower::source_throwable_virtual_text::icne_contracts::' + name for name in (
        'native_icne_source_text_contract_preserves_ordinary_slots_and_vetoes_stale_or_replaced_inputs',
        'native_icne_source_get_charset_name_override_and_inherited_override_require_dispatch_repair',
    )),
    'class_initialization::tests::native_icne_empty_initializer_is_facts_aware_and_not_startup_readiness',
    *('lower::native_throwable_init_cause::contracts::' + name for name in (
        'source_capture_materializes_fallible_birth_before_exporting_its_original_owner',
        'source_capture_keeps_existing_header_alias_without_a_second_allocation',
        'source_capture_does_not_wrap_a_constructor_that_already_owns_its_header',
    )),
]

COHORTS['native-unmodifiable-membership'] = {
    'native_unmodifiable_collection_contracts': None,
    **COHORTS['native-source-throwable-getter-super'],
}

# Final SOURCE Charset accessors and inherited text. These do not admit owning
# Charset widening, coder factories or the unfinished name-based equals/hash.
COHORTS['native-charset-text-diagnostic'] = {
    'native_charset_accessor_contracts': None,
    **COHORTS['native-charset-base-construction-diagnostic'],
}
COHORTS['native-charset-deferred-conversion'] = {
    'native_charset_deferred_conversion_contracts': None,
    'string_byte_constructor_contracts': None,
    'string_charset_contracts': [
        'charset_encoding_preserves_raw_units_replacements_aliases_errors_and_escaping_results',
        'charset_dependency_and_runtime_survive_production_package_assembly',
        'named_string_encoder_bridge_matches_every_pinned_jdk_provider_case',
    ],
    'native_charset_contracts': None,
    'native_writer_contracts': [
        'output_stream_writer_uses_selected_charset_and_replaces_unmappable_input',
        'output_stream_writer_buffers_bytes_retains_surrogate_and_flushes_through_writer_view',
        'output_stream_writer_grows_its_encoder_buffer_and_commits_prior_bytes_before_more_input',
    ],
    'codec_string_producer_contracts': None,
    'statistics_lowering_contracts': [
        'native_functional_parent_views_preserve_identity_nulls_and_array_domains',
        'functional_array_domains_preserve_source_inputs_results_and_retained_aliases',
    ],
    'source_interface_self_view_contracts': ['inherited_defaults_keep_their_contract_in_production_assembly'],
}
UNIT_ONLY_COHORTS.add('native-charset-text-admission')
COHORTS['native-charset-text-admission'] = {}
UNIT_CONTRACTS['native-charset-text-admission'] = [
    *('lower::native_charset_text::contracts::' + name for name in (
        'original_source_charset_final_accessors_project_retained_name_header',
        'original_source_charset_accessor_completes_fallible_receiver_once_before_null_check',
        'source_charset_accessor_rejects_changed_body_emitting_frame_and_backend',
        'source_charset_text_does_not_publish_default_object_equals_or_hash',
        'source_charset_erased_text_registries_use_checked_unshared_header_projection',
        'source_charset_facade_discovery_does_not_invent_native_text_stubs',
    )),
    *('lower::source_throwable_display::contracts::' + name for name in (
        'inherited_throwable_text_uses_original_owner_and_logical_native_base',
        'inherited_throwable_text_uses_checked_owning_source_virtual_getters',
    )),
    'lower::source_producer_object_factory::tests::named_factory_retains_current_header_class_and_checked_deferred_object_operations',
]
# Retained FIELD metadata, physical builtin producer evidence and owning runtime
# preparation. This does not claim SOURCE root/factory/coder admission.
UNIT_ONLY_COHORTS.add('native-charset-reference-preparation')
COHORTS['native-charset-reference-preparation'] = {}
UNIT_CONTRACTS['native-charset-reference-preparation'] = [
    *('parser::value_origin_policy_contracts::' + name for name in (
        'native_self_remove_all_keeps_original_same_expression_equality',
        'native_field_syntax_is_retained_without_value_origin_or_value_equality_changes',
        'jvm_mentions_retain_distinct_sites_and_foreign_rebind_revokes_origin',
        'nested_parser_modes_restore_after_return_and_unwind',
        'raw_body_type_census_uses_originating_index_policy',
        'exact_raw_policy_selection_does_not_launder_changed_body',
    )),
    'original_java_authority::field_selection::prepared_tests::prepared_field_catalogue_retains_native_source_and_initializer_selections',
    'original_java_authority::field_selection::prepared_tests::prepared_field_catalogue_refuses_duplicate_missing_and_raw_authority',
    'original_java_authority::field_selection::prepared_tests::native_statement_switch_field_labels_require_exact_metadata_images',
    'original_java_authority::initializer_types::transport::field_selection_context_contracts::original_field_sites_require_their_exact_current_instance_initializer',
    *('lower::native_charset_builtin::tests::' + name for name in (
        'exact_native_charset_producers_publish_leaf_shapes_independent_of_root_slots',
        'native_charset_leaf_proof_rejects_foreign_emitting_frames_body_edits_and_replacements',
        'native_charset_field_initializer_proof_joins_the_actual_emitting_field',
        'native_charset_leaf_schema_rejects_retagged_dispatch_storage_and_execution_world',
    )),
    *UNIT_CONTRACTS['native-charset-text-admission'],
]
UNIT_ONLY_COHORTS.add('native-charset-builtin-borrow')
COHORTS['native-charset-builtin-borrow'] = {}
UNIT_CONTRACTS['native-charset-builtin-borrow'] = [
    'lower::native_charset_builtin::tests::native_charset_builtin_direct_encoding_argument_borrows_the_actual_leaf_once',
    *('conversion_plan::native_shared_carrier_alias_contracts::' + name for name in (
        'certified_charset_leaf_alias_preserves_nullable_borrowed_argument_value',
        'certified_charset_leaf_alias_rechecks_backend_nominal_and_physical_storage',
        'selected_native_carrier_alias_preserves_owned_temporary_and_nullable_borrows',
        'native_alias_redundant_nominal_matrix_preserves_required_and_nullable_borrows',
        'actual_solved_facade_formal_and_factory_keep_same_native_owner_with_nominal_receipt',
        'native_carrier_alias_requires_current_typed_native_authority_and_exact_storage',
        'native_alias_witness_requires_executable_instance_receiver_not_static_key',
        'admitted_native_alias_family_requires_real_source_binder_alpha_hygiene',
        'synthetic_unit_facade_conversion_remains_a_distinct_contract',
    )),
]
COHORTS['native-charset-reference-runtime'] = {
    'native_charset_reference_runtime_contracts': None,
    **COHORTS['native-charset-deferred-conversion'],
}
UNIT_ONLY_COHORTS.add('native-buffer-scalar-compiler')
COHORTS['native-buffer-scalar-compiler'] = {}
UNIT_CONTRACTS['native-buffer-scalar-compiler'] = [
    'inherited_members::tests::wildcard_method_borrowing_keeps_unchanged_identity_and_real_synthesis_owned',
    'lower::source_constructor_storage::tests::actual_local_and_lowercase_source_emission_allocates_one_canonical_handle',
    'lower::source_constructor_storage::tests::source_payload_storage_is_owner_checked_idempotent_and_preserves_completion',
    'call_plan::native_buffer_scalar_dispatch_contracts::exact_scalar_and_bulk_buffer_descriptors_select_distinct_real_runtime_calls',
    'call_plan::native_buffer_scalar_dispatch_contracts::unimplemented_buffer_overloads_fail_closed_without_claiming_source_or_foreign_receivers',
    'call_plan::native_buffer_scalar_dispatch_contracts::scalar_buffer_recipe_rejects_foreign_or_stale_resolved_metadata',
    *('slot_render::native_byte_buffer_alias_render_contracts::' + name for name in (
        'default_byte_buffer_qualified_owner_renders_same_carrier_and_null_borrow_slots',
        'byte_buffer_alias_render_respects_source_foreign_and_selected_backends',
        'intrinsic_byte_buffer_rendering_covers_generic_nullable_and_parameter_paths',
        'source_byte_buffer_shadow_coexists_with_exact_native_qualified_carrier',
    )),
    'stdlib::native_byte_buffer_runtime_alias_contracts::optional_buffer_alias_preserves_legacy_runtime_and_canonical_carrier',
    *('conversion_plan::native_shared_carrier_alias_contracts::' + name for name in (
        'selected_native_carrier_alias_preserves_owned_temporary_and_nullable_borrows',
        'native_alias_redundant_nominal_matrix_preserves_required_and_nullable_borrows',
        'actual_solved_facade_formal_and_factory_keep_same_native_owner_with_nominal_receipt',
        'native_carrier_alias_requires_current_typed_native_authority_and_exact_storage',
        'native_alias_witness_requires_executable_instance_receiver_not_static_key',
        'admitted_native_alias_family_requires_real_source_binder_alpha_hygiene',
        'synthetic_unit_facade_conversion_remains_a_distinct_contract',
    )),
    *('original_java_authority::source_constants::tests::' + name for name in (
        'source_constant_census_keeps_unreferenced_imported_runtime_and_raw_values_separate',
        'source_constant_epoch_rejects_missing_duplicate_wrong_counts_and_type_payloads',
        'source_constant_census_retains_unjoined_record_and_anonymous_scope_rows',
        'source_constant_census_joins_ranking_enum_shapes_as_exact_nonconstants',
        'source_constant_census_distinguishes_member_enum_constants_from_alias_and_scalar_fields',
        'source_constant_census_joins_exact_local_class_fields_across_executable_scopes',
    )),
    *('original_java_authority::initializer_types::transport::constant_fields::tests::' + name for name in (
        'constant_current_view_joins_explicit_values_through_preparation_merge_and_zero_field_units',
        'constant_current_view_rejects_same_id_mutations_and_foreign_owned_execution',
        'local_constant_fields_keep_exact_current_pointers_through_capture_publication',
    )),
    'original_java_authority::prepared_method_selection::tests::prepared_method_catalogue_retains_actual_super_source_overload_and_initializer_selections',
    'original_java_authority::constructor_selection::prepared_tests::prepared_constructor_selections_retain_exact_overloads_contexts_and_chain_sites',
    'original_java_authority::field_selection::prepared_tests::prepared_field_catalogue_retains_native_source_and_initializer_selections',
    'original_java_authority::local_hierarchy::tests::owned_local_headers_keep_fieldless_identity_parents_and_written_selections',
    'lower::native_throwable_constructor::emitting_program_contracts::native_throwable_new_uses_exact_emitting_program_when_capture_support_is_unpublished',
    'resolve::local_wire_contracts::local_source_wire_binding_is_lexical_and_preserves_imported_native_owner',
    *('lower::native_byte_buffer_static::tests::' + name for name in (
        'actual_buffer_scalar_batch_preserves_native_factories_and_source_local_signature',
        'imported_native_factory_outside_local_shadow_keeps_exact_owner_and_frame',
        'native_factory_joins_actual_instance_initializer_frame_and_rejects_edits',
    )),
    *('class_initialization::plan::capture_projection_tests::' + name for name in (
        'scalar_fixture_capture_projection_preserves_named_and_local_initialization_headers',
        'fieldless_capture_headers_require_actual_sealed_roots_and_exact_current_image',
    )),
]
COHORTS['native-buffer-scalar-runtime'] = {
    'native_buffer_scalar_contracts': None,
    'native_byte_buffer_original_contracts': None,
    'native_byte_buffer_views_contracts': None,
    **COHORTS['native-charset-reference-runtime'],
}
UNIT_ONLY_COHORTS.add('native-buffer-marks-compiler')
COHORTS['native-buffer-marks-compiler'] = {}
UNIT_CONTRACTS['native-buffer-marks-compiler'] = [
    'stdlib::buffer_marks_contracts::mark_cursor_contracts_retain_fluent_headers_and_reset_completion',
    'stdlib::buffer_marks_contracts::cursor_models_cannot_claim_foreign_source_or_binder_owners_and_keep_providers',
    'stdlib::buffer_marks_contracts::marked_reset_and_caught_message_use_the_real_emitting_method',
    'original_string_type_binding::owned_named_local_type_contracts::qualified_only_throwable_type_receipts_bind_slots_locals_and_generic_children',
    'original_string_type_binding::owned_named_local_type_contracts::qualified_only_throwable_projection_preserves_source_and_lexical_binders',
    'original_java_authority::initializer_types::binding::date_platform_module_contracts::original_date_class_graph_requires_its_actual_java_base_module',
    *('slot_render::qualified_throwable_contracts::' + name for name in (
        'qualified_throwable_native_carrier_covers_slots_nullable_and_generic_children',
        'qualified_throwable_backend_veto_never_reselects_the_native_carrier',
        'qualified_throwable_source_declaration_retains_its_own_physical_type',
    )),
    'native_charset_class_metadata::tests::exact_original_packet_retains_profiles_origins_ancestry_and_provenance',
    'native_charset_class_metadata::tests::packet_rejects_duplicate_missing_malformed_and_unproven_profiles',
    *('call_plan::native_buffer_scalar_dispatch_contracts::' + name for name in (
        'exact_scalar_and_bulk_buffer_descriptors_select_distinct_real_runtime_calls',
        'unimplemented_buffer_overloads_fail_closed_without_claiming_source_or_foreign_receivers',
        'scalar_buffer_recipe_rejects_foreign_or_stale_resolved_metadata',
    )),
]
COHORTS['native-buffer-marks-runtime'] = {
    'native_buffer_marks_contracts': None,
    **COHORTS['native-buffer-scalar-runtime'],
}
UNIT_ONLY_COHORTS.add('native-buffer-nested-index-compiler')
COHORTS['native-buffer-nested-index-compiler'] = {}
UNIT_CONTRACTS['native-buffer-nested-index-compiler'] = [
    *UNIT_CONTRACTS['native-buffer-marks-compiler'],
    *('call_plan::native_buffer_scalar_dispatch_contracts::' + name for name in (
        'nested_buffer_argument_types_use_current_effects_and_preserve_expression_structure',
        'nested_buffer_argument_types_reject_stale_metadata_and_changed_provider_results',
        'nested_buffer_argument_types_preserve_source_namespace_and_binder_boundaries',
    )),
]
COHORTS['native-buffer-nested-index-runtime'] = {
    'native_buffer_nested_index_contracts': None,
    'native_buffer_scalar_contracts': None,
    'native_buffer_marks_contracts': None,
}
UNIT_ONLY_COHORTS.add('native-buffer-fresh-clone-compiler')
COHORTS['native-buffer-fresh-clone-compiler'] = {}
UNIT_CONTRACTS['native-buffer-fresh-clone-compiler'] = [
    *UNIT_CONTRACTS['native-buffer-nested-index-compiler'],
    *('lower::native_array_clone_staging_contracts::' + name for name in (
        'fresh_array_clone_argument_stages_new_sync_owner_before_bulk_borrow',
        'fresh_array_clone_staging_preserves_checked_nullable_receiver_once',
        'fresh_array_clone_demand_rejects_source_clone_and_keeps_alias_and_reference_view_boundaries',
    )),
]
COHORTS['native-buffer-fresh-clone-runtime'] = dict(COHORTS['native-buffer-nested-index-runtime'])
UNIT_ONLY_COHORTS.add('native-source-receiver-staging-compiler')
COHORTS['native-source-receiver-staging-compiler'] = {}
UNIT_CONTRACTS['native-source-receiver-staging-compiler'] = [
    *UNIT_CONTRACTS['native-buffer-fresh-clone-compiler'],
    *('lower::source_receiver_staging_contracts::' + name for name in (
        'required_source_receiver_arguments_complete_before_late_payload_loan',
        'checked_source_receiver_argument_propagates_once_before_outer_invocation',
        'nullable_and_retained_source_receiver_staging_preserves_reference_protocols',
    )),
]
COHORTS['native-source-receiver-staging-runtime'] = dict(COHORTS['native-buffer-fresh-clone-runtime'])
UNIT_ONLY_COHORTS.add('native-coder-values-compiler')
COHORTS['native-coder-values-compiler'] = {}
UNIT_CONTRACTS['native-coder-values-compiler'] = [
    *UNIT_CONTRACTS['native-source-receiver-staging-compiler'],
    *('lower::native_coder_values::contracts::' + name for name in (
        'original_coder_constants_and_factories_require_current_field_method_and_provider',
        'native_coder_slots_and_object_inventory_keep_reference_carriers',
        'coder_original_type_projection_preserves_lexical_source_and_binder_names',
    )),
]
COHORTS['native-coder-values-runtime'] = {
    'native_coder_values_contracts': None,
    **COHORTS['native-source-receiver-staging-runtime'],
}
UNIT_ONLY_COHORTS.add('native-coder-type-sites-compiler')
COHORTS['native-coder-type-sites-compiler'] = {}
UNIT_CONTRACTS['native-coder-type-sites-compiler'] = [
    *UNIT_CONTRACTS['native-coder-values-compiler'],
    *('original_string_type_binding::platform_callable_type_contracts::' + name for name in (
        'wildcard_platform_body_types_use_exact_cast_instanceof_and_catch_sites',
        'platform_body_projection_refuses_wrong_frames_edits_and_preserves_source_binders',
    )),
    *('original_java_authority::catch_types::contracts::' + name for name in (
        'platform_catch_type_uses_its_exact_exception_parameter_row_and_current_body',
        'platform_catch_type_preserves_source_same_leaf_and_refuses_missing_observation',
    )),
]
COHORTS['native-coder-type-sites-runtime'] = dict(COHORTS['native-coder-values-runtime'])
# Recheck the repaired TYPE join, intrinsic identity support and existing String
# contracts after the preserved 28/30 run; unrelated clone/receiver gates retain
# their recorded evidence and are exercised by the native preservation hosts.
UNIT_ONLY_COHORTS.add('native-coder-type-sites-repair-compiler')
COHORTS['native-coder-type-sites-repair-compiler'] = {}
UNIT_CONTRACTS['native-coder-type-sites-repair-compiler'] = [
    *UNIT_CONTRACTS['native-coder-type-sites-compiler'][-7:],
    *('original_java_authority::callable_types::contracts::' + name for name in (
        'exact_owned_named_method_constructor_and_lambda_sites_close_open_import_string_body',
        'value_qualifier_and_source_string_and_type_binder_cannot_borrow_native_selection',
        'missing_duplicate_wrong_site_and_foreign_module_rows_keep_body_pending',
        'copied_origin_or_edited_body_cannot_reuse_original_callable_selection',
        'local_class_body_or_shadow_never_borrows_enclosing_native_string_coverage',
    )),
]
UNIT_ONLY_COHORTS.add('native-coder-type-sites-diagnostic')
COHORTS['native-coder-type-sites-diagnostic'] = {}
UNIT_CONTRACTS['native-coder-type-sites-diagnostic'] = [
    'original_string_type_binding::platform_callable_type_contracts::wildcard_platform_body_types_use_exact_cast_instanceof_and_catch_sites',
]
UNIT_ONLY_COHORTS.add('native-coder-reference-compiler')
COHORTS['native-coder-reference-compiler'] = {}
UNIT_CONTRACTS['native-coder-reference-compiler'] = [
    *UNIT_CONTRACTS['native-coder-type-sites-repair-compiler'],
    *('lower::external_original_reference::native_coder_contracts::' + name for name in (
        'native_coder_reference_operators_and_equals_use_actual_retained_headers',
        'native_coder_reference_header_requires_current_provider_and_physical_schema',
    )),
    *('stdlib::native_coder_facade_contracts::' + name for name in (
        'selected_native_coder_values_cannot_acquire_shadow_facades_or_constants',
        'coder_facade_suppression_requires_current_native_owner_and_field_recipe',
    )),
    *('conversion_plan::native_coder_instanceof_contracts::' + name for name in (
        'native_coder_type_tests_use_owning_headers_and_preserve_optional_evaluation',
        'native_coder_type_tests_refuse_forged_views_namespaces_and_replaced_providers',
    )),
]
COHORTS['native-coder-reference-runtime'] = dict(COHORTS['native-coder-type-sites-runtime'])
UNIT_ONLY_COHORTS.add('native-coder-equals-argument-compiler')
COHORTS['native-coder-equals-argument-compiler'] = {}
UNIT_CONTRACTS['native-coder-equals-argument-compiler'] = [
    'lower::external_original_reference::native_coder_contracts::native_coder_reference_operators_and_equals_use_actual_retained_headers',
]
UNIT_ONLY_COHORTS.add('native-coder-zero-catch-compiler')
COHORTS['native-coder-zero-catch-compiler'] = {}
UNIT_CONTRACTS['native-coder-zero-catch-compiler'] = [
    *('original_java_authority::callable_types::contracts::' + name for name in (
        'exact_owned_named_method_constructor_and_lambda_sites_close_open_import_string_body',
        'value_qualifier_and_source_string_and_type_binder_cannot_borrow_native_selection',
        'missing_duplicate_wrong_site_and_foreign_module_rows_keep_body_pending',
        'copied_origin_or_edited_body_cannot_reuse_original_callable_selection',
        'local_class_body_or_shadow_never_borrows_enclosing_native_string_coverage',
    )),
    *('original_string_type_binding::platform_callable_type_contracts::' + name for name in (
        'wildcard_platform_body_types_use_exact_cast_instanceof_and_catch_sites',
        'platform_body_projection_refuses_wrong_frames_edits_and_preserves_source_binders',
        'platform_zero_catch_normalization_preserves_prior_type_projections',
        'platform_zero_catch_normalization_preserves_current_frame_refusal',
    )),
    *('original_java_authority::catch_types::contracts::' + name for name in (
        'platform_catch_type_uses_its_exact_exception_parameter_row_and_current_body',
        'platform_catch_type_preserves_source_same_leaf_and_refuses_missing_observation',
    )),
    *UNIT_CONTRACTS['native-coder-equals-argument-compiler'],
]
COHORTS['native-coder-zero-catch-runtime'] = {
    'native_coder_values_contracts': None,
}
UNIT_ONLY_COHORTS.add('native-coder-selector-compiler')
COHORTS['native-coder-selector-compiler'] = {}
UNIT_CONTRACTS['native-coder-selector-compiler'] = [
    *UNIT_CONTRACTS['native-coder-zero-catch-compiler'],
    'original_java_authority::callable_types::contracts::callable_selector_keeps_exact_method_constructor_proofs_across_reparsed_indexes',
    'original_java_authority::catch_types::contracts::catch_owner_candidates_keep_exact_reparsed_context_and_unique_inventory',
]
COHORTS['native-coder-selector-runtime'] = dict(COHORTS['native-coder-zero-catch-runtime'])
UNIT_ONLY_COHORTS.add('native-charset-coders-compiler')
COHORTS['native-charset-coders-compiler'] = {}
UNIT_CONTRACTS['native-charset-coders-compiler'] = [
    'lower::native_throwable_constructor::assertion_string_detail_contracts::scoped_string_aggregate_producers_keep_return_local_field_and_constructor_headers',
    *('reference_aggregate_join::string_contracts::' + name for name in (
        'native_string_aggregate_joins_only_scoped_static_immutable_headers',
        'native_string_aggregate_keeps_typed_null_and_object_cast_boundaries',
    )),
    *('lower::native_throwable_constructor::assertion_string_detail_contracts::' + name for name in (
        'native_assertion_string_detail_uses_exact_constructor_and_retains_string_header_once',
        'native_assertion_string_detail_refuses_stale_frames_source_binders_and_replaced_headers',
    )),
    *('lower::native_charset_coders::contracts::' + name for name in (
        'original_coder_arguments_retain_distinct_headers_and_complete_in_order',
        'original_coder_result_shapes_and_checked_predicates_follow_result_abi',
        'original_coder_replacement_arrays_publish_required_birth_storage',
        'null_coder_arguments_resolve_only_unique_current_reference_descriptors',
        'null_sequence_arguments_keep_concrete_selected_slots_for_generic_runtime_inputs',
        'actual_coder_packet_null_predicate_resolves_before_physical_runtime_selection',
    )),
    *('original_java_authority::catch_types::contracts::' + name for name in (
        'qualified_catch_ancillary_fragments_require_the_complete_owned_type',
        'actual_builtin_coder_packet_qualified_catch_keeps_its_callable_lease',
    )),
    *('external_original_reference_runtime::charset_coder_contracts::' + name for name in (
        'builtin_coder_original_endpoints_retain_both_domains_without_local_sync_exports',
        'builtin_coder_original_membership_requires_current_provider_and_real_namespace',
    )),
    *('lower::external_original_reference::charset_coder_original_contracts::' + name for name in (
        'builtin_coder_actual_methods_publish_original_owner_casts_and_membership',
        'builtin_coder_headers_authenticate_domain_loans_nominal_owner_and_no_sync_promotion',
    )),
    *('conversion_plan::charset_coder_domain_contracts::' + name for name in (
        'builtin_coder_domains_localize_same_owner_but_never_promote_local',
        'builtin_coder_erased_type_tests_cover_both_domains_null_and_checked_receiver_once',
        'scoped_charset_access_converts_leaf_and_sync_views_without_object_or_leaf_export',
    )),
    'lower::reference_identity::native_provider_snapshot_contracts::charset_access_identity_snapshots_preserve_domain_without_object_provider_grants',
    *UNIT_CONTRACTS['native-coder-selector-compiler'],
    'effective_facts::type_fact_lookup_session_tests::native_charset_coder_shared_headers_require_current_root_and_lossless_profile',
    *('lower::native_charset_coders::contracts::' + name for name in (
        'builtin_coder_factories_require_current_standard_field_and_method_receipts',
        'builtin_coder_root_slots_and_origin_views_preserve_domain_and_namespace',
    )),
    'native_charset_class_metadata::tests::builtin_coder_metadata_requires_exact_edges_origins_and_complete_closure',
    'native_charset_class_metadata::tests::exact_original_packet_retains_profiles_origins_ancestry_and_provenance',
    'runtime_class_origin::native_value_contracts::observed_native_value_origins_require_current_carriers_and_providers',
    'stdlib::native_coder_facade_contracts::selected_native_charset_coder_roots_own_their_surface_without_shadow_shells',
]
COHORTS['native-charset-coders-runtime'] = {
    'native_charset_coders_contracts': None,
}
COHORTS['native-source-charset-coders'] = {
    **COHORTS['native-charset-coders-runtime'],
    'native_throwable_virtual_text_runtime': None,
}
UNIT_CONTRACTS['native-source-charset-coders'] = [
    'native_charset_base_layout::tests::coder_layout_requires_owned_hierarchy_and_preserves_a_distinct_physical_base',
    'native_charset_base_layout::tests::owned_imported_coder_callbacks_seed_nullable_owning_companions',
    'native_charset_base_layout::tests::coder_birth_uses_mutable_sync_header_and_sync_static_root',
    'lower::native_charset_coders::contracts::original_source_coder_calls_keep_current_receiver_and_ordered_arguments',
    'lower::native_charset_source_access::tests::compiled_charset_access_keeps_nullable_original_header',
    'lower::native_charset_source_callbacks::tests::nullable_callback_arguments_preserve_header_and_null',
    'lower::native_charset_source_callbacks::tests::encoder_default_legality_releases_the_source_receiver',
    'lower::native_charset_source_coder::tests::compiled_coder_ternary_retains_the_original_header_and_checked_birth',
    'lower::native_charset_source_coder::tests::compiled_charset_static_storage_is_synchronized_after_view_propagation',
    'lower::native_charset_source_factories::tests::compiled_charset_factories_join_saved_return_types_to_actual_companions',
    'lower::native_byte_buffer_static::tests::original_character_array_wrap_uses_the_retained_array_factory',
    'lower::native_byte_buffer_static::tests::unrelated_original_factories_do_not_enter_native_scope_proof',
    'lower::native_throwable_init_cause::contracts::original_charset_roots_are_disjoint_from_the_throwable_cause_domain',
    'lower::native_throwable_init_cause::contracts::init_cause_unknown_source_ancestry_never_proves_callback_absence',
]
UNIT_ONLY_COHORTS.add('native-charset-coder-seal-compiler')
COHORTS['native-charset-coder-seal-compiler'] = {}
UNIT_CONTRACTS['native-charset-coder-seal-compiler'] = [
    'external_original_reference_runtime::charset_coder_contracts::builtin_coder_original_endpoints_retain_both_domains_without_local_sync_exports',
    'external_original_reference_runtime::charset_coder_contracts::builtin_coder_original_membership_requires_current_provider_and_real_namespace',
]
UNIT_ONLY_COHORTS.add('native-charset-coder-logical-compiler')
COHORTS['native-charset-coder-logical-compiler'] = {}
UNIT_CONTRACTS['native-charset-coder-logical-compiler'] = [
    *('lower::native_charset_coders::contracts::' + name for name in (
        'actual_coder_packet_null_predicate_resolves_before_physical_runtime_selection',
        'null_coder_arguments_resolve_only_unique_current_reference_descriptors',
        'null_sequence_arguments_keep_concrete_selected_slots_for_generic_runtime_inputs',
        'builtin_coder_factories_require_current_standard_field_and_method_receipts',
        'builtin_coder_root_slots_and_origin_views_preserve_domain_and_namespace',
    )),
    'effective_facts::type_fact_lookup_session_tests::native_charset_coder_shared_headers_require_current_root_and_lossless_profile',
    'external_original_reference_runtime::charset_coder_contracts::builtin_coder_original_membership_requires_current_provider_and_real_namespace',
]
# Focused immutable lookup and original-call planning performance contracts.
UNIT_ONLY_COHORTS.add('native-original-planning-performance')
COHORTS['native-original-planning-performance'] = {}
UNIT_CONTRACTS['native-original-planning-performance'] = [
    *('native_operation_backend::tests::' + name for name in (
        'source_namespaces_do_not_veto_unrelated_qualified_native_owners',
        'external_alias_and_same_rust_backend_replacements_still_veto_native_owners',
        'source_member_rows_and_selected_lookup_tails_use_exact_source_namespaces',
    )),
    *('native_operation_backend::session_tests::' + name for name in (
        'native_backend_owner_session_preserves_override_and_exact_source_vetoes',
        'native_backend_owner_session_restarts_after_in_place_fact_mutations',
        'native_backend_owner_session_restores_nested_facts_after_unwinding',
        'native_backend_owner_sessions_are_thread_local',
        'native_backend_owner_memo_keeps_coder_lexical_and_physical_gates_live',
    )),
    *('original_java_authority::prepared_method_selection::tests::' + name for name in (
        'prepared_method_snapshot_candidate_filter_preserves_reparsed_site_and_duplicate_authority',
        'prepared_method_catalogue_retains_actual_super_source_overload_and_initializer_selections',
        'prepared_method_catalogue_refuses_duplicate_rows_and_missing_authority_never_guesses',
    )),
    *('lower::native_byte_buffer_static::tests::' + name for name in (
        'unrelated_original_factories_do_not_enter_native_scope_proof',
        'native_factory_candidates_keep_byte_freshness_with_restored_file_metadata',
        'actual_buffer_scalar_batch_preserves_native_factories_and_source_local_signature',
        'imported_native_factory_outside_local_shadow_keeps_exact_owner_and_frame',
        'native_factory_joins_actual_instance_initializer_frame_and_rejects_edits',
    )),
    'effective_facts::type_fact_lookup_session_tests::scoped_type_fact_index_restores_nested_sessions_and_does_not_cache_mutations',
]
# Unchanged compiled producer; test/recipe-only native replay after the unit gate.
COHORTS['native-unmodifiable-membership-runtime'] = dict(COHORTS['native-unmodifiable-membership'])
UNIT_CONTRACTS['native-unmodifiable-membership'] = [
    'lower::tests::' + name for name in (
        'native_bulk_string_child_copy_selects_intrinsic_and_qualified_original_owner',
        'native_bulk_string_child_copy_rejects_unproved_nominal_backend_and_shadowed_types',
        'native_bulk_add_all_preflight_requires_actual_native_shared_owner',
        'native_bulk_add_all_alias_emits_receiver_policy_before_source_access',
        'native_add_all_runtime_route_actual_fixed_policy_and_unshared_boundary',
        'native_bulk_null_source_keeps_complete_local_and_sync_child_schema',
        'native_bulk_null_source_declines_actual_values_and_non_bulk_operations',
        'native_bulk_null_source_requires_native_owner_and_full_binder_scope',
        'native_bulk_null_source_preserves_staging_and_existing_npe_path',
        'direct_unmodifiable_list_mutation_throws_unsupported_operation_exception',
        'direct_unmodifiable_clear_throws_unsupported_operation_exception',
        'immutable_collections_factories_throw_on_structural_mutation',
        'direct_arrays_as_list_add_throws_unsupported_operation_exception',
        'direct_arrays_as_list_clear_throws_unsupported_operation_exception',
        'aliased_unmodifiable_list_mutation_throws_unsupported_operation_exception',
        'aliased_arrays_as_list_add_throws_unsupported_operation_exception',
        'collection_view_var_decl_facts_feed_later_mutation_lowering',
    )
]


# Directional reference-view preparation; no normal producer/native acceptance.
UNIT_ONLY_COHORTS.add('native-number-local-default-domain')
COHORTS['native-number-local-default-domain'] = {}
UNIT_CONTRACTS['native-number-local-default-domain'] = [
    'signature::tests::number_static_default_local_view_does_not_synchronize_unpublished_source_owner',
    'signature::tests::number_forward_view_catalog_requires_current_native_root_slots',
    'signature::tests::provider_storage_joint_fixpoint_promotes_fields_and_preserves_local_owners',
    'signature::tests::direct_number_view_retains_the_mutable_nested_provider_owner',
    'signature::tests::callback_result_retention_promotes_only_the_original_protocol_provider_domain',
]
COHORTS['native-number-reference-domains'] = {
    'number_local_default_contracts': None,
    'source_number_provider_contracts': None,
    **COHORTS['native-codec-throwable-boundary-preservation'],
}
UNIT_CONTRACTS['native-number-reference-domains'] = [
    *UNIT_CONTRACTS['native-number-local-default-domain'],
    'conversion_plan::native_number_destination_domain_contracts::boxed_number_conversion_preserves_required_destination_domain',
    'conversion_plan::native_number_destination_domain_contracts::boxed_number_conversion_preserves_nullable_destination_domain',
    'conversion_plan::native_number_destination_domain_contracts::replaced_boxed_backend_cannot_publish_optional_number_domain_conversion',
]


def require_no_symlink_chain(path):
    for candidate in (path, *path.parents):
        if candidate.is_symlink():
            raise RuntimeError('source template symlink: ' + str(candidate))

def read_source_template(checkpoint):
    checkpoint = checkpoint.absolute()
    require_no_symlink_chain(checkpoint)
    checkpoint = checkpoint.resolve()
    paths = {name: checkpoint / name for name in ('RESULT.json', 'SOURCE-ROWS.json')}
    for path in paths.values():
        require_no_symlink_chain(path)
    provenance = {str(path): sha(path) for path in paths.values()}
    result = json.loads(paths['RESULT.json'].read_text())
    manifest = json.loads(paths['SOURCE-ROWS.json'].read_text())
    source = checkpoint / 'source'
    status = result.get('status')
    if (not isinstance(status, str) or not (status in ('PASS', 'FAIL') or status.startswith(('PASS_', 'FAIL_')))
            or result.get('final_guards_equal') is not True
            or result.get('all_started_children_reaped') is not True):
        raise RuntimeError('source template needs terminal PASS/FAIL and equal guards/reaped children')
    if result.get('source') != str(source):
        raise RuntimeError('source template RESULT source differs from its exact checkpoint/source path')
    require_no_symlink_chain(source)
    check_frozen_tree(source, manifest)
    for path, digest in provenance.items():
        if sha(path) != digest:
            raise RuntimeError('source template provenance changed: ' + path)
    return dict(checkpoint=checkpoint, source=source, manifest=manifest, provenance=provenance)

def source_template_plan(template, work):
    paths = source_paths(ROOT)
    manifest = relative_rows(ROOT, paths)
    destination_parent = work.parent
    while not destination_parent.exists():
        destination_parent = destination_parent.parent
    destination_device = destination_parent.stat().st_dev
    linked = set()
    copied_bytes = 0
    for relative in paths:
        current = ROOT / relative
        require_no_symlink_chain(current)
        original = template['source'] / relative
        if template['manifest'].get(relative) == manifest[relative]:
            if os.path.samefile(original, current):
                raise RuntimeError('source template links to live root input: ' + relative)
            if (original.stat().st_dev == destination_device
                    and original.stat().st_mode & 0o7777 == current.stat().st_mode & 0o7777):
                linked.add(relative)
                continue
        copied_bytes += current.stat().st_size
    return manifest, linked, copied_bytes

def guard_source_template(template, linked):
    require_no_symlink_chain(template['source'])
    for path, digest in template['provenance'].items():
        require_no_symlink_chain(Path(path))
        if sha(path) != digest:
            raise RuntimeError('source template provenance changed: ' + path)
    check_frozen_tree(template['source'], template['manifest'])
    for relative in linked:
        current = ROOT / relative
        require_no_symlink_chain(current)
        if os.path.samefile(template['source'] / relative, current):
            raise RuntimeError('source template links to live root input: ' + relative)

def freeze_from_source_template(template, source, manifest, linked, copied_bytes):
    guard_source_template(template, linked)
    if relative_rows(ROOT, source_paths(ROOT)) != manifest:
        raise RuntimeError('root source changed before template freeze')
    source.mkdir()
    for relative in manifest:
        destination = source / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        if relative in linked:
            # Link failure is explicit: silently copying a whole tree here could
            # exceed the preflight budget for the selected delta-only freeze.
            os.link(template['source'] / relative, destination)
        else:
            shutil.copy2(ROOT / relative, destination)
    check_frozen_tree(source, manifest)
    if relative_rows(ROOT, source_paths(ROOT)) != manifest:
        raise RuntimeError('root source changed during template freeze')
    guard_source_template(template, linked)
    return dict(checkpoint=str(template['checkpoint']), source=str(template['source']),
        provenance=dict(template['provenance']), linked_files=len(linked), copied_bytes=copied_bytes,
        result_sha256=template['provenance'][str(template['checkpoint'] / 'RESULT.json')],
        manifest_sha256=template['provenance'][str(template['checkpoint'] / 'SOURCE-ROWS.json')],
        method='hardlink-identical-immutable-template-files-copy-current-deltas', producer_reused=False)

def normal_syntax_dependency(build_log, dependency_dir, name):
    # A preceding compiler-unit build may leave another optimization profile in
    # deps. Only the authenticated normal Cargo invocation selects this input.
    records = [r for r in cargo_records(build_log)
        if r['target']['name'] == name and r['target']['kind'] == ['lib']
        and r['profile']['test'] is False and r['profile']['opt_level'] == '1']
    if len(records) != 1:
        raise RuntimeError('missing/ambiguous normal syntax dependency artifact: ' + name)
    paths = [Path(p) for p in records[0]['filenames'] if p.endswith('.rlib')]
    if len(paths) != 1 or paths[0].parent != dependency_dir or not paths[0].is_file() or paths[0].is_symlink():
        raise RuntimeError('normal syntax dependency has an invalid artifact path: ' + name)
    return paths[0]

def process_matches_exit(outcome, expected_exit):
    """Accept an intentional refusal without changing the recorded outcome."""
    return (outcome.get('started') is True
        and outcome.get('exit_code') == expected_exit
        and outcome.get('direct_child_reaped') is True
        and outcome.get('error') is None and outcome.get('pending_signal') is None
        and all(row.get('terminal_reaped') is True for row in outcome.get('cleanup', [])))


def diagnostic_output_cli_smoke(source, build, work, cli, env, tools, result, run, save, guard):
    """Real current CLI/shell/runner boundaries; no Cargo or native pass claims."""
    smoke = build / 'diagnostic-output-smoke'
    primary = smoke / 'java'
    primary.mkdir(parents=True)
    texts = {
        'A.java': 'class A { static int value() { return 7; } }\n',
        'B.java': 'class B { static int run() { return A.value(); } }\n',
    }
    inputs = []
    for name, text in texts.items():
        path = primary / name
        path.write_text(text, encoding='utf-8')
        inputs.append(path)
    result['guarded_smoke_inputs'] = {str(path): sha(path) for path in inputs}
    receipt = result['diagnostic_output_smoke'] = dict(
        scope='Actual diagnostic CLI/assembly-refusal/acceptance-guard smoke only; no generated Cargo or native program execution',
        whole_cli_accepted=False, native_translation_accepted=False,
        input_sha256=dict(result['guarded_smoke_inputs']), retained_evidence={})
    jdk = Path('/usr/lib/jvm/java-19-openjdk-amd64')
    for relative in ('bin/java', 'bin/javac', 'lib/modules', 'lib/libjava.so', 'lib/server/libjvm.so', 'release'):
        path = jdk / relative
        if not path.is_file():
            raise RuntimeError('diagnostic smoke requires pinned JDK19: ' + str(path))
        tools[str(path)] = sha(path)
    output = smoke / 'translation'
    generated = output / 'generated-crate/src/generated'
    phases = output / 'phase-events.tsv'
    workers = output / 'worker-events.tsv'
    command = [cli, 'translate-batch', '--primary', str(primary), '--out-dir', str(output),
        '--generated-dir', str(generated), '--jobs', '2',
        '--phase-events', str(phases), '--worker-events', str(workers)]
    for path in inputs:
        command += ['--diagnostic-output-primary-file', str(path)]

    def original_environment(name):
        workspace = smoke / name
        return dict(JAVA_HOME=str(jdk), JAVA2RUST_ORIGINAL_ANALYSIS_JDK=str(jdk),
            JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK=str(jdk),
            JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE=str(workspace),
            JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE=str(workspace))

    save()
    run('diagnostic-cli-smoke', command, env_overrides=original_environment('original-first'))
    markers = [output / 'diagnostic-output-selection.json', generated / 'diagnostic-output-selection.json']
    marker_bytes = [path.read_bytes() for path in markers]
    if marker_bytes[0] != marker_bytes[1]:
        raise RuntimeError('actual diagnostic dual markers differ')
    marker = json.loads(marker_bytes[0])
    if marker.get('status') != 'DIAGNOSTIC_PARTIAL_OUTPUT':
        raise RuntimeError('actual CLI did not retain diagnostic-only status')
    for flag in ('acceptance_eligible', 'whole_cli_accepted', 'native_translation_accepted'):
        if marker.get(flag) is not False:
            raise RuntimeError('selecting all inputs lost diagnostic refusal: ' + flag)
    wanted = {str(path) for path in inputs}
    for field in ('requested_body_paths', 'declared_deployment_primary_paths', 'actual_translation_record_paths'):
        if set(marker.get(field, [])) != wanted or len(marker[field]) != len(inputs):
            raise RuntimeError('actual diagnostic CLI selection/census differs: ' + field)
    if marker.get('not_lowered_in_diagnostic') != []:
        raise RuntimeError('all-input diagnostic unexpectedly omitted an input')
    retained = marker.get('analyzed_primary_inputs', [])
    if len(retained) != len(inputs) or {row.get('path') for row in retained} != wanted:
        raise RuntimeError('actual diagnostic retained-source census differs')
    for row in retained:
        expected = hashlib.sha256(texts[Path(row['path']).name].encode('utf-8')).hexdigest()
        if row.get('retained_decoded_utf8_sha256') != expected:
            raise RuntimeError('actual diagnostic marker lost retained text identity')
    status = output / 'status.tsv'
    lines = status.read_text().splitlines()
    if not lines or not lines[0].startswith('source\t'):
        raise RuntimeError('actual diagnostic status header missing')
    rows = [line.split('\t') for line in lines[1:]]
    if len(rows) != 2 or {row[0] for row in rows} != wanted or any(len(row) < 3 or row[2] not in ('ok', 'diagnostics') for row in rows):
        raise RuntimeError('actual diagnostic status does not contain both non-error source records')
    rust = sorted(generated.glob('*.rs'))
    if len(rust) != 2 or {str(path) for path in rust} != {row[1] for row in rows}:
        raise RuntimeError('actual diagnostic generated-source census differs')
    for path in rust:
        if not path.read_bytes():
            raise RuntimeError('actual diagnostic Rust file is empty')
    events = workers.read_text().splitlines()
    for phase in ('emit_start', 'emit_end'):
        selected = [line.split('\t') for line in events if line.startswith(phase + '\t')]
        if len(selected) != 2 or {row[2] for row in selected} != {'1', '2'}:
            raise RuntimeError('actual diagnostic did not lower both original input ordinals')
    stable_paths = [*markers, *rust, status, workers]
    stable = {str(path): sha(path) for path in stable_paths}
    result['guarded_smoke_inputs'].update(stable)
    receipt.update(marker=json.loads(marker_bytes[0]), status_rows=rows,
        retained_evidence=dict(stable), emit_event_count=4)
    save()

    # Reuse the actual generated directory. The refusal must happen before a
    # second emission, not because an analysis workspace was reused.
    run('diagnostic-cli-stale-retry', command, expected_exit=1,
        env_overrides=original_environment('original-stale-retry'))
    stderr = (work / 'diagnostic-cli-stale-retry.stderr').read_text()
    if 'diagnostic output requires an empty fresh generated directory' not in stderr:
        raise RuntimeError('stale retry failed at a different boundary')
    if sorted(generated.glob('*.rs')) != rust or stable != {str(path): sha(path) for path in stable_paths}:
        raise RuntimeError('stale retry changed Rust census/bytes, marker, status or emit events')
    receipt['stale_retry_rejected_before_emission'] = True

    # Invoke the REAL assembly script with the REAL markers. No fake Cargo
    # executable/results or fabricated completed-assembly prerequisites.
    run('diagnostic-shell-resume-refusal', ['bash', str(source / 'scripts/translate-focused-package.sh'),
        '--primary', str(primary), '--out', str(output), '--resume-assembly',
        '--skip-resolver-bench', '--offline-cargo'], expected_exit=2,
        env_overrides=dict(NEW_JAVA2RUST_BIN=cli, NEW_JAVA2RUST_BUILD_PROFILE='authenticated-normal-Native'))
    stderr = (work / 'diagnostic-shell-resume-refusal.stderr').read_text()
    stdout = (work / 'diagnostic-shell-resume-refusal.stdout').read_text()
    if 'Diagnostic output cannot be assembled or classified as full delivery' not in stderr:
        raise RuntimeError('actual shell did not refuse the diagnostic marker')
    if 'cargo_check\tskipped-diagnostic-output' not in stdout or 'assembly\tskipped-diagnostic-output' not in stdout:
        raise RuntimeError('actual shell did not report pre-Cargo refusal')
    if (output / 'compile.log').exists() or (output / 'generated-crate/Cargo.toml').exists():
        raise RuntimeError('actual shell unexpectedly entered assembly/Cargo preparation')
    if sorted(generated.glob('*.rs')) != rust or stable != {str(path): sha(path) for path in stable_paths}:
        raise RuntimeError('assembly refusal altered diagnostic evidence or Rust census')
    receipt['shell_resume_rejected_before_cargo'] = True

    # Use maintained acceptance code on the actual output artifacts, including
    # the all-input status census above. Marker presence remains decisive.
    spec = importlib.util.spec_from_file_location('native_smoke_corpus_guards', source / 'scripts/run-apache-commons-corpus.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    observed = module.observe_diagnostic_output_markers(output, lambda path: receipt['retained_evidence'].update({str(path): sha(path)}))
    if {row['path'] for row in observed} != {str(path) for path in markers}:
        raise RuntimeError('actual corpus marker observation missed real artifacts')
    try:
        module.require_complete_output_scope(output, {}, observed)
    except module.DiagnosticFailure as error:
        receipt['actual_corpus_guard_refusal'] = str(error)
    else:
        raise RuntimeError('maintained acceptance guard admitted actual diagnostic output')
    receipt['observed_markers'] = observed
    guard()
    save()


def static_source_field_trace_observational_contract(build, cli, run, result, save):
    from pathlib import Path
    import hashlib
    root = build / 'static-source-field-trace-contract'
    primary = root / 'java/trace'
    primary.mkdir(parents=True)
    sources = {
        'Util.java': 'package trace; final class Util { static final String[] EMPTY = {}; }\n',
        'Probe.java': '''package trace;
import static trace.Util.EMPTY;
import java.util.ArrayList;
import java.util.List;
public class Probe {
 private final List<String> values = new ArrayList<>();
 public String[] getValues() { return values.isEmpty() ? null : values.toArray(EMPTY); }
 public String[] local(String[] EMPTY) { return EMPTY; }
}
''',
    }
    for name, text in sources.items():
        (primary / name).write_text(text, encoding='utf-8')
    input_rows = {str(primary / name): hashlib.sha256(text.encode()).hexdigest() for name, text in sources.items()}
    result.setdefault('guarded_smoke_inputs', {}).update(input_rows)
    jdk = '/usr/lib/jvm/java-19-openjdk-amd64'
    observations = {}
    for label, selector in [('off', ''), ('on', '*::getValues::EMPTY'), ('nonmatch', '*::otherMethod::EMPTY')]:
        output = root / label
        workspace = root / ('original-' + label)
        command = [cli, 'translate-batch', '--primary', str(primary), '--out-dir', str(output),
                   '--diagnostic-output-primary-file', str(primary / 'Probe.java'), '--jobs', '1']
        overrides = dict(JAVA_HOME=jdk, JAVA2RUST_ORIGINAL_ANALYSIS_JDK=jdk,
            JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK=jdk,
            JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE=str(workspace),
            JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE=str(workspace),
            NEW_JAVA2RUST_TRACE_STATIC_SOURCE_FIELD=selector)
        entry = run('static-source-field-trace-' + label, command, env_overrides=overrides)
        log = Path(result['source']).parent / ('static-source-field-trace-' + label + '.stderr')
        trace = [line for line in log.read_text().splitlines()
                 if line.startswith('new_java2rust_static_source_field_trace\t')]
        rust = {path.name: path.read_bytes() for path in (output / 'generated').glob('*.rs')}
        if len(rust) != 1:
            raise RuntimeError('trace contract did not lower exactly original Probe')
        statuses = (output / 'status.tsv').read_text().splitlines()[1:]
        if len(statuses) != 1:
            raise RuntimeError('trace contract actual status census differs')
        # Paths differ per run; preserve and compare all diagnostics/counters.
        diagnostics = [row.split('\t')[2:] for row in statuses]
        observations[label] = dict(rust=rust, diagnostics=diagnostics, trace=trace)
        entry['trace_line_count'] = len(trace)
    if not observations['on']['trace']:
        raise RuntimeError('positive filtered natural-decision trace did not run')
    if observations['off']['trace'] or observations['nonmatch']['trace']:
        raise RuntimeError('disabled/nonmatching trace emitted targeted observations')
    for label in ('on', 'nonmatch'):
        if observations[label]['rust'] != observations['off']['rust']:
            raise RuntimeError('observational tracing changed emitted Rust')
        if observations[label]['diagnostics'] != observations['off']['diagnostics']:
            raise RuntimeError('observational tracing changed diagnostics/counters')
    stages = {line.split('\t')[1] for line in observations['on']['trace']}
    if 'existing-array-destination-selected' not in stages or 'explicit-argument-entry' not in stages:
        raise RuntimeError('trace did not cover actual original destination/consumer handoff')
    if not ({'field-handle-consumer-selected', 'generic-slot-conversion-selected',
             'static-getter-slot-selected', 'explicit-argument-native-sequence-selected',
             'explicit-argument-retained-carrier-selected', 'explicit-argument-field-handle-selected'} & stages):
        raise RuntimeError('trace did not reach a natural selected consumer')
    for path, expected in input_rows.items():
        if hashlib.sha256(Path(path).read_bytes()).hexdigest() != expected:
            raise RuntimeError('trace test altered original input')
    result['static_source_field_trace_contract'] = dict(
        scope='Observational emission equality only; no native/corpus acceptance',
        source_sha256=input_rows, trace_on_stages=sorted(stages),
        generated_sha256={name: hashlib.sha256(data).hexdigest()
                          for name, data in observations['off']['rust'].items()},
        trace_off_on_nonmatch_rust_and_diagnostics_equal=True)
    save()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--build-root', type=Path, required=True)
    parser.add_argument('--cohort', choices=COHORTS, required=True)
    parser.add_argument('--reuse-producer', type=Path, help='Authenticated normal pair; only reviewed test/recipe changes permitted')
    parser.add_argument('--check-only', action='store_true', help='Frozen cargo check only; produces no authenticated translator or runtime acceptance')
    parser.add_argument('--units-only', action='store_true', help='Frozen compiler unit host only; no normal producer or native acceptance')
    parser.add_argument('--compiler-test-threads', type=int, choices=(1, 2), default=1,
                        help='Compiler unit workers; two workers require the audited scalar-buffer cohort')
    parser.add_argument('--source-template', type=Path, help='Guarded terminal checkpoint; link identical frozen sources independently of producer selection')
    args = parser.parse_args()
    if args.cohort in UNIT_ONLY_COHORTS and not args.units_only:
        parser.error('diagnostic unit cohort requires --units-only')
    if args.check_only and args.reuse_producer:
        parser.error('--check-only cannot reuse an executable producer')
    if args.units_only and (args.check_only or args.reuse_producer or args.cohort not in UNIT_CONTRACTS):
        parser.error('--units-only requires a unit cohort and cannot combine with --check-only or --reuse-producer')
    if args.compiler_test_threads != 1:
        # Same frozen artifact passed all 38 cases serially and with two workers.
        # Keep every other cohort/native host serial. Re-audit additions and any
        # shared-state/temp-path changes before extending this recipe.
        audited_names_sha256 = 'd3956e9a7f8ffb6b0c5511f8dc574b68ed97ae3ea5c5b825734e4311187743e6'
        names = sorted(UNIT_CONTRACTS.get(args.cohort, ()))
        if (not args.units_only or args.cohort != 'native-buffer-scalar-compiler'
                or hashlib.sha256('\n'.join(names).encode()).hexdigest() != audited_names_sha256):
            parser.error('two compiler workers require the exact audited scalar-buffer unit cohort')
    work = args.out.resolve(); build = args.build_root.resolve()
    if work.exists() or build.exists() or work == build or work.is_relative_to(build) or build.is_relative_to(work):
        parser.error('evidence and build directories must be distinct and fresh')
    template = read_source_template(args.source_template) if args.source_template else None
    template_manifest, template_linked, template_copied_bytes = source_template_plan(template, work) if template else (None, set(), 0)
    reserve = 2 * 1024**3
    source_budget = template_copied_bytes + 20 * 1024**2 if template else 180 * 1024**2
    build_budget_mib = 300 if args.check_only else (600 if args.units_only else (400 if args.reuse_producer else 1100))
    if not args.check_only and not args.units_only and args.cohort in UNIT_CONTRACTS:
        build_budget_mib += 600
    if shutil.disk_usage(ROOT).free < reserve + source_budget or shutil.disk_usage(build.parent).free < reserve + build_budget_mib * 1024**2:
        parser.error('insufficient space for frozen sources and one normal compilation with 2GiB reserve')
    work.mkdir(parents=True); build.mkdir(parents=True)
    for name in ('hosts', 'tmp'): (build / name).mkdir()
    source = work / 'source'
    if template:
        manifest = template_manifest
        template_receipt = freeze_from_source_template(template, source, manifest, template_linked, template_copied_bytes)
    else:
        manifest = freeze(ROOT, source)
    atomic_json(work / 'SOURCE-ROWS.json', manifest)
    tc = Path('/home/mahogny/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin')
    tools = {str(tc / name): sha(tc / name) for name in ('cargo', 'rustc')}
    env = {k:v for k,v in os.environ.items() if not k.startswith(('JAVA2RUST_', 'NEW_JAVA2RUST_', 'CARGO_', 'RUST', 'RNG_'))
           and k not in ('JAVA_TOOL_OPTIONS', 'JDK_JAVA_OPTIONS', 'JDK_JAVAC_OPTIONS', '_JAVA_OPTIONS', 'CLASSPATH', 'LD_PRELOAD', 'LD_AUDIT')}
    env.update(PATH=f'{tc}:/usr/bin:/bin', CARGO=str(tc/'cargo'), RUSTC=str(tc/'rustc'),
        CARGO_MANIFEST_DIR=str(source), CARGO_HOME=str(ROOT/'.tmp/commons-sweep/s41/a99-numbers-complete-execution-cache-C-preparation/cargo-home'),
        CARGO_TARGET_DIR=str(build/'target'), CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0', CARGO_BUILD_JOBS='4',
        CARGO_PROFILE_DEV_OPT_LEVEL='1', CARGO_PROFILE_DEV_DEBUG='0', CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='true',
        CARGO_PROFILE_DEV_OVERFLOW_CHECKS='true', TMPDIR=str(build/'tmp'), RUST_MIN_STACK='8388608',
        PYTHONDONTWRITEBYTECODE='1', LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC')
    # Retain the actual successful generated inputs and nested test streams;
    # disposable Cargo targets are still removed by the common helper.
    env['JAVA2RUST_TEST_KEEP_GENERATED_SOURCES'] = '1'
    # Two owned-analysis fixtures plus shared-runtime assembly exceeded the
    # generic five-minute watchdog on the loaded host. Keep a bounded resource
    # budget for correctness; performance evidence comes from separate timings.
    if args.cohort in ('native-charset-coders-runtime', 'native-source-charset-coders'):
        env['NEW_JAVA2RUST_GENERATED_CRATE_TIMEOUT_SECS'] = '600'
    if args.check_only:
        env['CARGO_PROFILE_DEV_OPT_LEVEL'] = '0'
    result = dict(status='RUNNING', whole_cli_accepted=False, cohort=args.cohort,
        source=str(source), build_root=str(build), tools=tools, environment=env,
        roles={}, hosts={}, commands=[])
    if args.units_only:
        result['compiler_test_threads'] = args.compiler_test_threads
    if template:
        result['source_template'] = template_receipt
    proof = None
    proof_source = source; proof_log = work/'build.stdout'; old_manifest = None
    provenance_inputs = dict(template['provenance']) if template else {}
    dependency_dir=build/'target/debug/deps'
    def save(): atomic_json(work/'RESULT.json', result)
    def guard():
        check_frozen_tree(source, manifest)
        if relative_rows(ROOT, source_paths(ROOT)) != manifest: raise RuntimeError('root source changed')
        if template: guard_source_template(template, template_linked)
        for path,digest in tools.items():
            if sha(path) != digest: raise RuntimeError('tool changed: '+path)
        for row in [*result['roles'].values(), *result['hosts'].values(), *result.get('standalone_dependencies', {}).values()]:
            if sha(row['path']) != row['sha256']: raise RuntimeError('artifact changed')
        for path,digest in result.get('guarded_smoke_inputs', {}).items():
            if sha(path)!=digest:raise RuntimeError('diagnostic smoke evidence changed: '+path)
        for path,digest in provenance_inputs.items():
            if sha(path)!=digest:raise RuntimeError('producer provenance changed: '+path)
        if old_manifest is not None:check_frozen_tree(proof_source,old_manifest)
        if proof and not recreate_proof(proof,result['roles'],proof_log,proof_source,[]):
            raise RuntimeError('compiled dependency proof changed')
        if proof and args.reuse_producer:
            for role in proof['roles'].values():
                for path,digest in role['dependencies'].items():
                    relative=Path(path).relative_to(proof_source)
                    if sha(source/relative)!=digest or sha(ROOT/relative)!=digest:raise RuntimeError('current compiled input differs: '+str(relative))
    def run(label, command, timeout=1200, expected_exit=0, env_overrides=None):
        command_env = dict(env)
        if env_overrides:
            command_env.update(env_overrides)
        guard(); outcome=run_child(command,source,command_env,work/(label+'.stdout'),work/(label+'.stderr'),timeout)
        entry=dict(label=label,command=command,outcome=outcome,expected_exit_code=expected_exit)
        if env_overrides:
            entry['environment_overrides'] = dict(env_overrides)
        result['commands'].append(entry)
        guard();entry['guards_equal']=True;save()
        if not process_matches_exit(outcome, expected_exit):raise RuntimeError(label+' failed')
        return entry
    save()
    if args.check_only or args.units_only:
        success = 'PASS_COMPILER_UNITS_ONLY_NOT_CLI_ACCEPTANCE' if args.units_only else 'PASS_CHECK_ONLY'
        result['scope'] = ('Frozen compiler unit diagnostic; no normal CLI/library pair or native acceptance'
            if args.units_only else 'Frozen metadata-only compiler preflight; no executable producer or native acceptance')
        if args.units_only and args.cohort == 'diagnostic-output-selection':
            result['deferred_cli_contracts'] = CLI_UNIT_CONTRACTS['diagnostic-output-cli']
        try:
            if args.units_only:
                run('compiler-unit-build', [str(tc/'cargo'), 'test', '--offline', '--locked',
                    '--config', 'profile.test.opt-level=0', '--config', 'profile.test.debug=0',
                    '--lib', '--no-run', '--message-format=json'])
                records = [row for row in cargo_records(work/'compiler-unit-build.stdout')
                    if Path(row['manifest_path']) == source/'Cargo.toml'
                    and row['target']['kind'] == ['lib'] and row['profile']['test'] is True]
                if len(records) != 1 or records[0]['profile']['opt_level'] != '0' or records[0]['profile']['debuginfo'] != 0:
                    raise RuntimeError('compiler unit artifact role/profile missing or ambiguous')
                host = Path(records[0]['executable'])
                if not host.is_file() or host.is_symlink() or host.parent != dependency_dir:
                    raise RuntimeError('compiler unit executable path is invalid')
                result['hosts']['compiler-unit'] = dict(path=str(host), sha256=sha(host), cargo_artifact=records[0])
                save()
                run('compiler-unit-list', [str(host), '--list'])
                wanted = UNIT_CONTRACTS[args.cohort]
                if not wanted or not set(wanted) <= set(catalogue((work/'compiler-unit-list.stdout').read_text())):
                    raise RuntimeError('compiler unit test census changed')
                if args.cohort == 'native-charset-coders-compiler':
                    # Lead with the actual packet boundary before the broad
                    # preservation suite. Both runs use the same guarded host;
                    # PASS still requires the complete wanted census below.
                    priority = [
                        *('lower::native_charset_coders::contracts::' + name for name in (
                            'null_coder_arguments_resolve_only_unique_current_reference_descriptors',
                            'null_sequence_arguments_keep_concrete_selected_slots_for_generic_runtime_inputs',
                        )),
                    ]
                    if not set(priority) <= set(wanted):
                        raise RuntimeError('invalid native coder packet priority census')
                    first = run('compiler-actual-coder-packet', [str(host), '--exact', *priority,
                        '--nocapture', '--test-threads=1'])
                    first['verdict'] = verdict((work/'compiler-actual-coder-packet.stdout').read_text(), priority)
                    save()
                    if not first['verdict']['exact_nonzero_pass']:
                        raise RuntimeError('actual native coder packet priority verdict failed')
                entry = run('compiler-units', [str(host), '--exact', *wanted, '--nocapture',
                                             f'--test-threads={args.compiler_test_threads}'])
                entry['verdict'] = verdict((work/'compiler-units.stdout').read_text(), wanted)
                if not entry['verdict']['exact_nonzero_pass']:
                    raise RuntimeError('compiler unit exact verdict failed')
            else:
                run('check', [str(tc/'cargo'), 'check', '--offline', '--locked', '--lib', '--message-format=json'], 300)
            result['status'] = success
        except BaseException as error:
            result.update(status='FAIL_PRESERVED', error=repr(error))
        finally:
            try:
                guard(); result['final_guards_equal'] = True
            except BaseException as error:
                result.update(status='FAIL_PRESERVED', final_guard_error=repr(error))
            result['all_started_children_reaped'] = all(c['outcome']['direct_child_reaped'] for c in result['commands'])
            save()
        print(json.dumps({k:result.get(k) for k in ('status','error','final_guards_equal','all_started_children_reaped')}, indent=2))
        return 0 if result['status'] == success else 1
    def run_compiler_contracts():
        if args.cohort not in UNIT_CONTRACTS:
            return
        # Fail fast on the newly repaired shared namespace veto before the
        # longer owned-javac unit group. The complete unchanged census below
        # remains mandatory; priority execution never replaces any gate.
        if args.cohort == 'native-owned-initialization-hierarchy':
            priority = OWNED_INITIALIZATION_ENTRY_CONTRACTS
            if len(priority) != len(set(priority)) or not set(priority) <= set(UNIT_CONTRACTS[args.cohort]):
                raise RuntimeError('invalid owned initialization priority census')
            entry = run('compiler-owned-initialization-entry-contracts', [str(tc/'cargo'), 'test', '--offline', '--locked',
                '--config', 'profile.test.opt-level=0', '--config', 'profile.test.debug=0',
                '--lib', '--', '--exact', *priority, '--nocapture', '--test-threads=1'], timeout=3600)
            entry['verdict'] = verdict((work/'compiler-owned-initialization-entry-contracts.stdout').read_text(), priority)
            save()
            if not entry['verdict']['exact_nonzero_pass']:
                raise RuntimeError('owned initialization entry contract census/verdict failed')
        if args.cohort == 'native-source-throwable-getter-super':
            wanted = UNIT_CONTRACTS[args.cohort]
            priority = [name for name in wanted if name.startswith('native_operation_backend::tests::')
                or name in {
                    'usage::native_throwable_text_contracts::callback_root_catch_requires_native_owner_and_rejects_narrow_shadow_and_backend',
                    'usage::native_throwable_text_contracts::selected_nullable_text_results_flow_through_native_callback_signatures_and_storage',
                    'lower::native_throwable_init_cause::contracts::source_capture_materializes_fallible_birth_before_exporting_its_original_owner',
                    'lower::native_throwable_init_cause::contracts::source_capture_keeps_existing_header_alias_without_a_second_allocation',
                    'lower::native_throwable_init_cause::contracts::source_capture_does_not_wrap_a_constructor_that_already_owns_its_header',
                    'lower::native_throwable_text::contracts::native_text_common_shape_precedes_facade_required_summary',
                    'lower::native_throwable_text::contracts::native_text_actual_nullable_argument_does_not_add_second_option_shell',
                    'lower::native_throwable_text::contracts::native_text_common_shape_keeps_lexical_required_and_source_selected_contracts',
                    'usage::native_throwable_text_contracts::selected_nullable_text_results_flow_into_source_argument_signatures',
                }]
            if not priority or len(priority) != len(set(priority)) or not set(priority) <= set(wanted):
                raise RuntimeError('invalid getter/super priority unit census')
            entry = run('compiler-getter-super-entry-contracts', [str(tc/'cargo'), 'test', '--offline', '--locked',
                '--config', 'profile.test.opt-level=0', '--config', 'profile.test.debug=0',
                '--lib', '--', '--exact', *priority, '--nocapture', '--test-threads=1'], timeout=3600)
            entry['verdict'] = verdict((work/'compiler-getter-super-entry-contracts.stdout').read_text(), priority)
            save()
            if not entry['verdict']['exact_nonzero_pass']:
                raise RuntimeError('getter/super entry unit contract census/verdict failed')
        entry = run('compiler-late-empty-units', [str(tc/'cargo'), 'test', '--offline', '--locked',
            '--config', 'profile.test.opt-level=0', '--config', 'profile.test.debug=0',
            '--lib', '--', '--exact', *UNIT_CONTRACTS[args.cohort], '--nocapture', '--test-threads=1'],
            timeout=3600,
            env_overrides={'CARGO_TARGET_DIR': str(build/'compiler-unit-target')} if native_first else None)
        entry['verdict'] = verdict((work/'compiler-late-empty-units.stdout').read_text(), UNIT_CONTRACTS[args.cohort])
        save()
        if not entry['verdict']['exact_nonzero_pass']:
            raise RuntimeError('compiler late-empty unit contract census/verdict failed')

    # These batches lead with the actual repaired native path, before spending
    # time on the compiler suite. PASS still requires every native and unit gate.
    native_first = args.cohort in ('native-rng-stream-contracts', 'native-rng-stream-iterator', 'native-rng-stream-physical-slots',
        'native-codec-canonical-primitive-arrays', 'native-codec-hex-native-boundaries')
    result['verification_order'] = 'native-then-compiler' if native_first else 'compiler-then-native'
    try:
        if args.cohort in UNIT_CONTRACTS and args.reuse_producer:
            raise RuntimeError('compiler unit cohort requires a fresh producer build')
        if not native_first:
            run_compiler_contracts()
        if args.reuse_producer:
            old=args.reuse_producer.resolve()
            old_result=json.loads((old/'RESULT.json').read_text())
            if not any(c['label']=='build' and lifecycle_ok(c['outcome']) for c in old_result['commands']):
                raise RuntimeError('reused checkpoint has no successful ordinary build')
            for path,digest in old_result['tools'].items():
                if tools.get(path)!=digest or sha(path)!=digest:raise RuntimeError('producer toolchain differs')
            proof=json.loads((old/'DEP-INFO-PROOF.json').read_text());proof_source=Path(proof['source_root']);proof_log=old/'build.stdout'
            old_manifest=json.loads((old/'SOURCE-ROWS.json').read_text())
            allowed={'tests/common/mod.rs','tests/external_original_reference_runtime_contracts.rs',
                'tests/fixtures/native_buffer_nested_index/BufferNestedIndexProbe.java',  # reviewed authored SOURCE helper rename only; failed old image retained, compiled producer equality still mandatory
                'tests/date_environment_runtime_contracts.rs','scripts/verify-native-url-runtime.py',
                'scripts/verify-native-translator-contracts.py',
                'scripts/verify-codec-hex-cause-text.py',  # reviewed standalone oracle recipe; compiled dep-info equality remains mandatory
                'scripts/test_checkpoint_verifier.py',  # reviewed dependency-selector / diagnostic-scope regression contracts only
                'scripts/run-apache-commons-corpus.py',  # reviewed diagnostic marker observe/refusal helpers; not compiled translator input
                'scripts/test_diagnostic_output_guards.py',  # reviewed pure guard tests; not compiled translator input
                # Reviewed outer-semicolon extraction repair; these are not
                # compiled translator inputs. Compiled dep-info equality below
                # remains mandatory even for every allowed recipe delta.
                'scripts/merge-shared-support-facades.py',
                'scripts/test_shared_value_items.py',
                'scripts/translate-focused-package.sh','tests/native_url_production_contracts.rs',
                'tests/native_reflection_production_contracts.rs',
                'tests/numbers_contracts.rs',  # reviewed native entry-name / Result exception assertions only
                'tests/source_static_imports.rs',  # reviewed UTF-16 caller expected-value type only
                'tests/csv_erased_storage_contracts.rs',  # reviewed synchronized-header caller projections only
                'tests/owning_source_producer_ingress_contracts.rs',  # reviewed original-analysis production recipe only
                'tests/source_throwable_owner_contracts.rs',  # reviewed original-analysis request only; Java inputs/assertions unchanged
                'tests/native_erased_array_argument_contracts.rs',  # reviewed exact oracle fixture paths only; Java/native assertions unchanged
                'tests/native_constant_initialization_contracts.rs',  # reviewed exact oracle fixture path only; Java/native assertions unchanged
                'tests/native_primitive_array_policy_alias_contracts.rs',  # reviewed removal of unselected process bootstrap from thin caller only
                'tests/native_primitive_array_policy_factory_contracts.rs',  # reviewed removal of unselected process bootstrap from thin caller only
                'tests/fixtures/native_erased_array_argument/ErasedArrayArgumentOracle.java',  # oracle reports the existing successful run result; no production/translated fixture changes
                'tests/constructor_staging_contracts.rs',  # reviewed exact fixture/oracle recipe correction only
                'tests/native_source_throwable_getter_super_contracts.rs',  # new diagnostic host, not a compiled producer input
                'tests/native_charset_deferred_conversion_contracts.rs',  # reviewed harness uses public StandardCharsets resolver instead of an indirect Cargo dependency; assertions/Java oracle unchanged
                'tests/native_charset_coders_contracts.rs',  # reviewed thin-caller sentinel supplies the existing exception constructor's cause=None; Java inputs/assertions unchanged, compiled producer dependency equality remains mandatory
                'tests/string_charset_contracts.rs',  # reviewed exact existing lossless runtime closure (Charset/TextCase/Date), reproduced on old/current producer; all 173 providers and 2076 behavioral cases unchanged
                'tests/fixtures/NativeThrowableGetterProbe.java',  # new unchanged original-Java probe
                'tests/fixtures/NativeThrowableSuperTextProbe.java',  # new unchanged original-Java probe
                'tests/fixtures/NativeUnmodifiableCollectionProbe.java',  # reviewed typed-local factory caller and read-only query control; mutation assertions/order unchanged, never a compiled producer input
                'tests/fixtures/native_callback_capture_array/NativeCallbackCaptureArrayProbe.java',  # reviewed CLI same-owner builder static fixture correction only
                'tests/fixtures/OrderedFrozenInitializerProbe.java',  # new oracle input, no producer source change
                'tests/fixtures/DependentFrozenInitializerProbe.java',  # new oracle input, no producer source change
                'docs/commons-cli-native-scope-correction.txt',  # policy documentation; no compiled input
                'docs/commons-codec-xxhash32-delivery-goal.md',  # reviewed next-goal/status note only; no compiled input
                'docs/current-goal-proceed-plan.md',  # reviewed committed checkpoint only
                'docs/commons-codec-hex-throwable-virtual-text-plan.md',
                'docs/commons-codec-hex-throwable-text-checkpoint.md',
                'docs/commons-codec-hex-runtime-closure-audit.md',
                'docs/commons-codec-hex-getter-super-next-batch.md',
                'tests/fixtures/native_url/NativeUrlProductionProbe.java'}
            delta={rel for rel in set(old_manifest)|set(manifest) if old_manifest.get(rel)!=manifest.get(rel)}
            if not delta<=allowed:raise RuntimeError('producer reuse has unreviewed source changes: '+str(sorted(delta)))
            result['roles']=json.loads((old/'ROLES.json').read_text())
            for name in ['RESULT.json','SOURCE-ROWS.json','ROLES.json','DEP-INFO-PROOF.json','build.stdout']:
                path=old/name;provenance_inputs[str(path)]=sha(path)
            library=Path(result['roles']['regular-rlib']['path'])
            dependency_dir=library.parent if library.parent.name=='deps' else library.parent/'deps'
            result['producer_reuse']=dict(checkpoint=str(old),source=str(proof_source),reviewed_delta=sorted(delta),provenance=provenance_inputs)
            if template:
                # Source byte sharing grants no producer authority. The same
                # dependency replay and reviewed-delta gates above still prove
                # reuse; record the two independent choices without ambiguity.
                result['source_template']['producer_reused'] = True
            guard();atomic_json(work/'ROLES.json',result['roles']);atomic_json(work/'DEP-INFO-PROOF.json',proof)
        else:
            run('build',[str(tc/'cargo'),'build','--offline','--locked','--lib','--bin','new-java2rust','--message-format=json'],1800)
            records=cargo_records(work/'build.stdout')
            for role,kind in [('cli',['bin']),('regular-rlib',['lib'])]:
                selected=[r for r in records if Path(r['manifest_path'])==source/'Cargo.toml' and r['target']['kind']==kind and r['profile']['test'] is False]
                if len(selected)!=1:raise RuntimeError('normal artifact role missing/ambiguous: '+role)
                record=selected[0]
                if record['profile']['opt_level']!='1' or record['profile']['debuginfo']!=0:raise RuntimeError('normal profile differs')
                path=record['executable'] if role=='cli' else next(p for p in record['filenames'] if p.endswith('.rlib'))
                result['roles'][role]=dict(path=path,sha256=sha(path),cargo_artifact=record,cargo_json_sha256=sha(work/'build.stdout'))
            proof=capture_proof(result['roles'],work/'build.stdout',source,[],work/'dep-info')
            atomic_json(work/'DEP-INFO-PROOF.json',proof);atomic_json(work/'ROLES.json',result['roles'])
        cli=result['roles']['cli']['path'];env.update({'CARGO_BIN_EXE_new-java2rust':cli,'CARGO_BIN_EXE_new_java2rust':cli})
        env.update(JAVA2RUST_TEST_REGULAR_RLIB=result['roles']['regular-rlib']['path'],
            JAVA2RUST_TEST_DEPENDENCY_DIR=str(dependency_dir))
        result['environment']=env
        result['standalone_dependencies'] = {}
        for dependency in ('tree_sitter', 'tree_sitter_rust'):
            path = normal_syntax_dependency(proof_log, dependency_dir, dependency)
            result['standalone_dependencies'][dependency] = dict(path=str(path), sha256=sha(path))
        if args.cohort in CLI_UNIT_CONTRACTS:
            result['scope'] = 'Diagnostic output compiler/CLI contracts only; no full corpus compilation or parity'
            host = build / 'hosts' / 'compiler-cli-unit'
            command = [str(tc/'rustc'), '--edition=2024', '--test', str(source/'src/main.rs'),
                '--crate-name', 'new_java2rust_cli_contracts',
                '--extern', 'new_java2rust='+result['roles']['regular-rlib']['path'],
                '-L', 'dependency='+str(dependency_dir), '-C', 'opt-level=0',
                '-C', 'debuginfo=0', '-C', 'debug-assertions=on', '-C', 'overflow-checks=on',
                '-o', str(host)]
            for dependency in ('serde', 'serde_json', 'sha2'):
                path = normal_syntax_dependency(proof_log, dependency_dir, dependency)
                result['standalone_dependencies'][dependency] = dict(path=str(path), sha256=sha(path))
                command += ['--extern', dependency+'='+str(path)]
            save()
            run('compiler-cli-unit-build', command)
            result['hosts']['compiler-cli-unit'] = dict(path=str(host), sha256=sha(host),
                source=str(source/'src/main.rs'), source_sha256=sha(source/'src/main.rs'),
                host_opt_level='0', producer_opt_level='1')
            save()
            run('compiler-cli-unit-list', [str(host), '--list'])
            wanted = CLI_UNIT_CONTRACTS[args.cohort]
            if not wanted or not set(wanted) <= set(catalogue((work/'compiler-cli-unit-list.stdout').read_text())):
                raise RuntimeError('CLI unit test census changed')
            entry = run('compiler-cli-units', [str(host), '--exact', *wanted, '--nocapture', '--test-threads=1'])
            entry['verdict'] = verdict((work/'compiler-cli-units.stdout').read_text(), wanted)
            save()
            if not entry['verdict']['exact_nonzero_pass']:
                raise RuntimeError('CLI unit contract verdict failed')
            diagnostic_output_cli_smoke(source, build, work, cli, env, tools, result, run, save, guard)
        if args.cohort == 'native-cli-static-field-trace':
            result['scope'] = 'Static Source field trace emission equality only; no native or full CLI acceptance'
            static_source_field_trace_observational_contract(build, cli, run, result, save)
        save()
        for name, selection in COHORTS[args.cohort].items():
            host=build/'hosts'/name
            command=[str(tc/'rustc'),'--edition=2024','--test',str(source/'tests'/(name+'.rs')),
                '--crate-name',name,'--extern','new_java2rust='+result['roles']['regular-rlib']['path'],
                '-L','dependency='+str(dependency_dir),'-C','debuginfo=0','-C','debug-assertions=on',
                '-C','overflow-checks=on','-o',str(host)]
            for dependency in ('tree_sitter','tree_sitter_rust'):
                command+=['--extern',dependency+'='+result['standalone_dependencies'][dependency]['path']]
            run(name+'-build',command)
            result['hosts'][name]=dict(path=str(host),sha256=sha(host));save()
            run(name+'-list',[str(host),'--list'])
            names=catalogue((work/(name+'-list.stdout')).read_text())
            wanted=names if selection is None else selection
            if not wanted or not set(wanted)<=set(names):raise RuntimeError('contract census changed: '+name)
            if name=='external_original_reference_runtime_contracts' and len(wanted)!=4:raise RuntimeError('provider contract census changed')
            entry=run(name,[str(host),'--exact',*wanted,'--nocapture','--test-threads=1'])
            entry['verdict']=verdict((work/(name+'.stdout')).read_text(),wanted);save()
            if not entry['verdict']['exact_nonzero_pass']:raise RuntimeError('contract verdict failed: '+name)
        if native_first:
            run_compiler_contracts()
        result['status']='PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE'
    except BaseException as error:
        result.update(status='FAIL_PRESERVED',error=repr(error))
    finally:
        try:guard();result['final_guards_equal']=True
        except BaseException as error:result.update(status='FAIL_PRESERVED',final_guard_error=repr(error))
        result['all_started_children_reaped']=all(c['outcome']['direct_child_reaped'] for c in result['commands']);save()
    print(json.dumps({k:result.get(k) for k in ('status','error','final_guards_equal','all_started_children_reaped')},indent=2))
    return 0 if result['status']=='PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE' else 1

if __name__=='__main__':raise SystemExit(main())
