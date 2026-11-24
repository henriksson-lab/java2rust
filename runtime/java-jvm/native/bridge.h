#ifndef JAVA2RUST_JVM_BRIDGE_H
#define JAVA2RUST_JVM_BRIDGE_H
#include <stdint.h>

/* Low-level JVM mechanics only. No Java access/constructor/compiler authority.
 * 0: success; 1: original owned global Throwable in *error; negative: host
 * contract/setup failure. All nonnull returned references are owned globals.
 * Every reference/field belongs to vm, remains alive for a call, and is deleted
 * before creator-thread destroy. Never pass a JNI local reference to this ABI.
 */
typedef struct j2rjvm_vm j2rjvm_vm;
enum {
 J2RJVM_OK=0, J2RJVM_JAVA_THROWN=1,
 J2RJVM_HOST_ARGUMENT=-1, J2RJVM_HOST_ENV=-2,
 J2RJVM_HOST_RETAIN=-3, J2RJVM_HOST_TYPE=-4,
 J2RJVM_HOST_DESCRIPTOR=-5, J2RJVM_HOST_STATIC=-6,
 J2RJVM_HOST_FINAL=-7, J2RJVM_HOST_REFERENCE_TYPE=-8,
 J2RJVM_HOST_RECEIVER=-9, J2RJVM_HOST_FIELD_KIND=-10,
 J2RJVM_HOST_UNSUPPORTED_KIND=-11, J2RJVM_HOST_DESTROY_THREAD=-12
};
enum { J2RJVM_FIELD_INT=1, J2RJVM_FIELD_BOOLEAN=2,
       J2RJVM_FIELD_CHAR=3, J2RJVM_FIELD_REFERENCE=4 };
/* Caller must preserve this metadata unchanged. All three references below
 * are independently owned globals; delete them once after the field's last use.
 * JNI field IDs are acquired only during a validated actual field access.
 */
typedef struct {
 void *declaring_class;
 void *field_type;
 void *reflected_field;
 int32_t kind;
 int32_t is_static;
 int32_t is_final;
} j2rjvm_field_info;

/* Exact single static JNI thunk: Object invoke(int,Object,Object[]).
 * Input globals transfer to invoke; returned object is BORROWED until release.
 * release must not unwind; it owns/reclaims the returned Rust reference owner. */
typedef struct {
 int32_t status;
 void *object;
 void *release_context;
 void (*release)(void *);
} j2rjvm_callback_output;
typedef j2rjvm_callback_output (*j2rjvm_callback_fn)(void *,int32_t,void *,void **,int32_t,int32_t);
int32_t j2rjvm_callbacks_begin(j2rjvm_vm *vm,void *bridge_class,j2rjvm_callback_fn invoke,void *context,void **error);
int32_t j2rjvm_callbacks_end(j2rjvm_vm *vm,void **error);

int32_t j2rjvm_create(const char *classpath,int32_t check_jni,j2rjvm_vm **result);
int32_t j2rjvm_destroy(j2rjvm_vm *vm);
/* A thread-local, nestable attachment scope. A scope borrowed by Rust is never
 * movable across threads. Forgot guards are cleaned by a pthread TLS destructor;
 * creator shutdown waits for owned native attachments to finish cleanup. */
int32_t j2rjvm_thread_scope_enter(j2rjvm_vm *vm);
int32_t j2rjvm_thread_scope_exit(j2rjvm_vm *vm);
int32_t j2rjvm_global_clone(j2rjvm_vm *vm,void *object,void **result,void **error);
int32_t j2rjvm_global_delete(j2rjvm_vm *vm,void *object);
int32_t j2rjvm_same_object(j2rjvm_vm *vm,void *left,void *right,int32_t *same,void **error);
int32_t j2rjvm_string_new(j2rjvm_vm *vm,const uint16_t *units,int32_t count,void **result,void **error);
int32_t j2rjvm_string_length(j2rjvm_vm *vm,void *string,int32_t *length,void **error);
int32_t j2rjvm_string_copy(j2rjvm_vm *vm,void *string,uint16_t *units,int32_t count,void **error);
int32_t j2rjvm_load_class(j2rjvm_vm *vm,void *name,int32_t initialize,void **result,void **error);
/* Definition provenance mechanics: an empty URL loader with system parent,
 * followed by JNI DefineClass using the classfile's embedded name. No lookup
 * fallback, SOURCE algorithm permission, or arbitrary-loader-world claim. */
int32_t j2rjvm_new_definition_loader(j2rjvm_vm *vm,void **result,void **error);
int32_t j2rjvm_define_class(j2rjvm_vm *vm,void *loader,const uint8_t *bytes,int32_t count,void **result,void **error);
/* Mechanical invocation receiver check, not SOURCE body/access authority. */
int32_t j2rjvm_check_receiver(j2rjvm_vm *vm,void *actual_class,void *nullable_object,void **error);
int32_t j2rjvm_class_of(j2rjvm_vm *vm,void *object,void **result,void **error);
int32_t j2rjvm_class_name(j2rjvm_vm *vm,void *klass,void **result,void **error);
int32_t j2rjvm_throwable_message(j2rjvm_vm *vm,void *throwable,void **result,void **error);
/* Fixture/runtime primitive: actual public getConstructor([]).newInstance([]).
 * This is not an executable SOURCE constructor receipt or an access grant.
 */
int32_t j2rjvm_public_zero_constructor(j2rjvm_vm *vm,void *klass,void **result,void **error);
/* Mechanical public zeroarg void call, not Method.invoke/access authority. */
int32_t j2rjvm_public_void_zero(j2rjvm_vm *vm,void *receiver,void *method_name,void **error);
/* name/descriptor are actual UTF16 Java String globals. Lookup is DECLARED
 * only (no superclass search); descriptor compares Field.type.descriptorString.
 */
int32_t j2rjvm_declared_field(j2rjvm_vm *vm,void *klass,void *name,void *descriptor,j2rjvm_field_info *result,void **error);
int32_t j2rjvm_field_get_int(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,int32_t *value,void **error);
int32_t j2rjvm_field_set_int(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,int32_t value,void **error);
int32_t j2rjvm_field_get_boolean(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,uint8_t *value,void **error);
int32_t j2rjvm_field_set_boolean(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,uint8_t value,void **error);
int32_t j2rjvm_field_get_char(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,uint16_t *value,void **error);
int32_t j2rjvm_field_set_char(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,uint16_t value,void **error);
int32_t j2rjvm_field_get_reference(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,void **result,void **error);
int32_t j2rjvm_field_set_reference(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,void *value,void **error);
#endif
