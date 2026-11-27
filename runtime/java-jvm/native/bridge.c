#include "bridge.h"
#include <jni.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

_Static_assert(sizeof(jint)==sizeof(int32_t),"JNI int ABI");
_Static_assert(sizeof(jchar)==sizeof(uint16_t),"JNI char ABI");
_Static_assert(sizeof(jboolean)==sizeof(uint8_t),"JNI boolean ABI");
struct j2rjvm_vm { JavaVM *java;
  pthread_t creator;
  pthread_mutex_t scope_mutex;
  pthread_cond_t scope_changed;
  size_t owned_scopes;
  };
typedef struct { JNIEnv *env;
  JavaVM *vm;
  int attached;
  int frame;
  } scope;
static atomic_int attempted=0;
/* This record survives VM destruction. A stale native function pointer must
 * obtain a lease here before dereferencing JNIEnv, vm or borrowed Rust state. */
typedef struct retired_callback_class {
 jobject bridge;
 struct retired_callback_class *next;
} retired_callback_class;
typedef struct {int32_t operation,bci;jobject owner;jstring method,descriptor;} retained_callback_permit;
typedef struct {jobject helper;jmethodID capture;retained_callback_permit *permits;int32_t count;} callback_auth;
static struct {
 pthread_mutex_t mutex;
 pthread_cond_t changed;
 j2rjvm_vm *vm;
 int alive;
 int open;
 size_t entries;
 size_t handlers;
 void *bridge;
 void *context;
 callback_auth *auth;
 j2rjvm_callback_fn invoke;
 retired_callback_class *registration;
 retired_callback_class *retired;
} callbacks={.mutex=PTHREAD_MUTEX_INITIALIZER,.changed=PTHREAD_COND_INITIALIZER};
static int32_t callbacks_stop_vm(j2rjvm_vm *vm);


/* TLS guards may be forgotten by safe Rust. In particular thread::scope can
 * return before pthread TLS destructors run, so owned attachments hold a C
 * lifetime lease. Destroy waits for these leases before touching the JVM. */
typedef struct {
 j2rjvm_vm *vm;
 size_t depth;
 int owned_attachment;
} thread_scope;
static pthread_key_t thread_scope_key;
static pthread_once_t thread_scope_once=PTHREAD_ONCE_INIT;
static int thread_scope_key_status;

static void release_scope_lease(j2rjvm_vm *vm) {
 pthread_mutex_lock(&vm->scope_mutex);
 --vm->owned_scopes;
 pthread_cond_broadcast(&vm->scope_changed);
 pthread_mutex_unlock(&vm->scope_mutex);
}
static int32_t finish_thread_scope(thread_scope *state) {
 /* Already-attached scopes can outlive owner teardown after mem::forget on
  * the creator. Never dereference their vm pointer in TLS cleanup. */
 if(!state->owned_attachment){free(state);return 0;}
 j2rjvm_vm *vm=state->vm;
 JNIEnv *env=NULL;
 jint status=(*vm->java)->GetEnv(vm->java,(void **)&env,JNI_VERSION_1_8);
 /* A JVM TLS destructor may already have detached this exiting thread. */
 if(status!=JNI_EDETACHED){
  if(status!=JNI_OK)return J2RJVM_HOST_ENV;
  if((*vm->java)->DetachCurrentThread(vm->java)!=JNI_OK)return J2RJVM_HOST_ENV;
 }
 release_scope_lease(vm);
 free(state);
 return 0;
}
static void destroy_thread_scope(void *pointer) {
 thread_scope *state=pointer;
 if(!state)return;
 if(finish_thread_scope(state)!=0){
  /* Keep the lease if detachment unexpectedly fails. POSIX retries this
   * destructor a bounded number of times; shutdown may block, never free a
   * VM still reachable from an attached thread. */
  pthread_setspecific(thread_scope_key,state);
 }
}
static void make_thread_scope_key(void) {
 thread_scope_key_status=pthread_key_create(&thread_scope_key,destroy_thread_scope);
}
int32_t j2rjvm_thread_scope_enter(j2rjvm_vm *vm) {
 if(!vm||!vm->java)return J2RJVM_HOST_ARGUMENT;
 if(pthread_once(&thread_scope_once,make_thread_scope_key)!=0||thread_scope_key_status!=0)return J2RJVM_HOST_ENV;
 thread_scope *state=pthread_getspecific(thread_scope_key);
 if(state){
  if(state->vm!=vm||state->depth==SIZE_MAX)return J2RJVM_HOST_ARGUMENT;
  ++state->depth;
  return 0;
 }
 state=calloc(1,sizeof(*state));
 if(!state)return J2RJVM_HOST_RETAIN;
 state->vm=vm;
 state->depth=1;
 JNIEnv *env=NULL;
 jint status=(*vm->java)->GetEnv(vm->java,(void **)&env,JNI_VERSION_1_8);
 if(status==JNI_EDETACHED){
  JavaVMAttachArgs args={JNI_VERSION_1_8,NULL,NULL};
  if((*vm->java)->AttachCurrentThreadAsDaemon(vm->java,(void **)&env,&args)!=JNI_OK){free(state);return J2RJVM_HOST_ENV;}
  state->owned_attachment=1;
  pthread_mutex_lock(&vm->scope_mutex);
  ++vm->owned_scopes;
  pthread_mutex_unlock(&vm->scope_mutex);
 }else if(status!=JNI_OK){free(state);return J2RJVM_HOST_ENV;}
 if(pthread_setspecific(thread_scope_key,state)!=0){
  /* No Java frames have run since attaching. If detachment nevertheless
   * fails retain the lease and allocation, blocking unsafe VM destruction. */
  finish_thread_scope(state);
  return J2RJVM_HOST_ENV;
 }
 return 0;
}
int32_t j2rjvm_thread_scope_exit(j2rjvm_vm *vm) {
 if(pthread_once(&thread_scope_once,make_thread_scope_key)!=0||thread_scope_key_status!=0)return J2RJVM_HOST_ENV;
 thread_scope *state=pthread_getspecific(thread_scope_key);
 if(!state||state->vm!=vm||state->depth==0)return J2RJVM_HOST_ARGUMENT;
 if(state->depth>1){--state->depth;return 0;}
 if(pthread_setspecific(thread_scope_key,NULL)!=0)return J2RJVM_HOST_ENV;
 int32_t status=finish_thread_scope(state);
 if(status!=0)pthread_setspecific(thread_scope_key,state);
 return status;
}


/* Capture the real original Throwable before detaching or returning to Rust.
 * Retention failure is host failure, never a fabricated Java null/exception. */
static int32_t capture(JNIEnv *e,void **error) {
 if(!(*e)->ExceptionCheck(e))return J2RJVM_OK;
 jthrowable local=(*e)->ExceptionOccurred(e);
 (*e)->ExceptionClear(e);
 if(*error){(*e)->DeleteLocalRef(e,local);
 return J2RJVM_JAVA_THROWN;
 }
 jobject global=(*e)->NewGlobalRef(e,local);
 (*e)->DeleteLocalRef(e,local);
 if(!global||(*e)->ExceptionCheck(e)){
  (*e)->ExceptionClear(e);
 if(global)(*e)->DeleteGlobalRef(e,global);
 return J2RJVM_HOST_RETAIN;
 }
 *error=global;
 return J2RJVM_JAVA_THROWN;
}
static int32_t leave(scope *s,int32_t status,void **error) {
 int32_t pending=capture(s->env,error);
 if(pending)status=pending;
 if(s->frame)(*s->env)->PopLocalFrame(s->env,NULL);
 if(s->attached&&(*s->vm)->DetachCurrentThread(s->vm)!=JNI_OK&&status==0)status=J2RJVM_HOST_ENV;
 return status;
}
static int32_t enter(j2rjvm_vm *vm,scope *s,void **error) {
 memset(s,0,sizeof(*s));
 if(!error)return J2RJVM_HOST_ARGUMENT;
 *error=NULL;
 if(!vm||!vm->java)return J2RJVM_HOST_ARGUMENT;
 s->vm=vm->java;
 jint status=(*s->vm)->GetEnv(s->vm,(void **)&s->env,JNI_VERSION_1_8);
 if(status==JNI_EDETACHED){
  JavaVMAttachArgs args={JNI_VERSION_1_8,NULL,NULL};
  if((*s->vm)->AttachCurrentThreadAsDaemon(s->vm,(void **)&s->env,&args)!=JNI_OK)return J2RJVM_HOST_ENV;
  s->attached=1;
 }else if(status!=JNI_OK)return J2RJVM_HOST_ENV;
 if((*s->env)->PushLocalFrame(s->env,48)<0){
  int32_t result=capture(s->env,error);
 return leave(s,result?result:J2RJVM_HOST_RETAIN,error);
 }
 s->frame=1;
 return 0;
}
#define START(vm,error) scope s;int32_t status=enter(vm,&s,error);if(status)return status;JNIEnv *e=s.env
#define END(code) return leave(&s,(code),error)
#define CHECK() do{if((*e)->ExceptionCheck(e)){END(0);}}while(0)
static int32_t type_check(JNIEnv *e,jobject value,const char *binary,void **error) {
 if(!value)return J2RJVM_HOST_TYPE;
 jclass type=(*e)->FindClass(e,binary);
 int32_t status=capture(e,error);
 if(status)return status;
 if(!type)return J2RJVM_HOST_RETAIN;
 jboolean valid=(*e)->IsInstanceOf(e,value,type);
 status=capture(e,error);
 return status?status:(valid?0:J2RJVM_HOST_TYPE);
}
#define TYPE(value,binary) do{status=type_check(e,(jobject)(value),binary,error);if(status){END(status);}}while(0)
static int32_t promote(JNIEnv *e,jobject local,void **result,void **error) {
 int32_t status=capture(e,error);
 if(status)return status;
 if(!local){*result=NULL;
 return 0;
 }
 *result=(*e)->NewGlobalRef(e,local);
 status=capture(e,error);
 return status?status:(*result?0:J2RJVM_HOST_RETAIN);
}
static int32_t null_receiver(JNIEnv *e,void **error) {
 jclass type=(*e)->FindClass(e,"java/lang/NullPointerException");
 int32_t status=capture(e,error);
 if(status)return status;
 if(!type)return J2RJVM_HOST_RETAIN;
 jint thrown=(*e)->ThrowNew(e,type,NULL);
 status=capture(e,error);
 return status?status:(thrown==JNI_OK?J2RJVM_HOST_RETAIN:J2RJVM_HOST_ENV);
}
static int32_t strings_equal(JNIEnv *e,jstring a,jstring b,int *same,void **error) {
 *same=0;
 jsize an=(*e)->GetStringLength(e,a);
 int32_t status=capture(e,error);
 if(status)return status;
 jsize bn=(*e)->GetStringLength(e,b);
 status=capture(e,error);
 if(status)return status;
 if(an!=bn)return 0;
 jchar left[128],right[128];
 for(jsize at=0;at<an;){jsize n=an-at;
 if(n>128)n=128;
  (*e)->GetStringRegion(e,a,at,n,left);
 status=capture(e,error);
 if(status)return status;
  (*e)->GetStringRegion(e,b,at,n,right);
 status=capture(e,error);
 if(status)return status;
  if(memcmp(left,right,(size_t)n*sizeof(jchar))!=0)return 0;
 at+=n;
 }
 *same=1;
 return 0;
}
static int32_t object_call(JNIEnv *e,jobject receiver,const char *owner,const char *name,const char *descriptor,jobject *result,void **error) {
 *result=NULL;
 jclass type=(*e)->FindClass(e,owner);
 int32_t status=capture(e,error);
 if(status)return status;
 if(!type)return J2RJVM_HOST_RETAIN;
 jmethodID method=(*e)->GetMethodID(e,type,name,descriptor);
 status=capture(e,error);
 if(status)return status;
 if(!method)return J2RJVM_HOST_RETAIN;
 *result=(*e)->CallObjectMethod(e,receiver,method);
 return capture(e,error);
}

int32_t j2rjvm_create(const char *classpath,int32_t check_jni,j2rjvm_vm **result) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 if(!classpath||atomic_exchange(&attempted,1))return J2RJVM_HOST_ARGUMENT;
 size_t n=strlen(classpath);
 if(n>SIZE_MAX-19)return J2RJVM_HOST_ARGUMENT;
 char *path=malloc(n+19);
 j2rjvm_vm *vm=calloc(1,sizeof(*vm));
 if(!path||!vm){free(path);
 free(vm);
 return J2RJVM_HOST_RETAIN;
 }
 if(pthread_mutex_init(&vm->scope_mutex,NULL)!=0){free(path);free(vm);return J2RJVM_HOST_ENV;}
 if(pthread_cond_init(&vm->scope_changed,NULL)!=0){pthread_mutex_destroy(&vm->scope_mutex);free(path);free(vm);return J2RJVM_HOST_ENV;}
 strcpy(path,"-Djava.class.path=");
 strcat(path,classpath);
 JavaVMOption options[3]={{path,NULL},{"-Xss8m",NULL},{"-Xcheck:jni",NULL}};
 JavaVMInitArgs args={JNI_VERSION_1_8,check_jni?3:2,options,JNI_FALSE};
 JNIEnv *e=NULL;
 jint status=JNI_CreateJavaVM(&vm->java,(void **)&e,&args);
 free(path);
 if(status!=JNI_OK){pthread_cond_destroy(&vm->scope_changed);
 pthread_mutex_destroy(&vm->scope_mutex);
 free(vm);
 return status<0?status:J2RJVM_HOST_ENV;
 }
 vm->creator=pthread_self();
 pthread_mutex_lock(&callbacks.mutex);
 callbacks.vm=vm;
 callbacks.alive=1;
 pthread_mutex_unlock(&callbacks.mutex);
 *result=vm;
 return 0;
}
int32_t j2rjvm_destroy(j2rjvm_vm *vm) {
 if(!vm||!vm->java)return J2RJVM_HOST_ARGUMENT;
 if(!pthread_equal(vm->creator,pthread_self()))return J2RJVM_HOST_DESTROY_THREAD;
 int32_t callback_status=callbacks_stop_vm(vm);
 if(callback_status)return callback_status;
 /* Retired identities are immutable metadata, never Java field payload. They
  * prevent old fetched native entries from being rebound to a new context. */
 JNIEnv *creator_env=NULL;
 if((*vm->java)->GetEnv(vm->java,(void **)&creator_env,JNI_VERSION_1_8)!=JNI_OK)return J2RJVM_HOST_ENV;
 pthread_mutex_lock(&callbacks.mutex);
 retired_callback_class *retired=callbacks.retired;
 callbacks.retired=NULL;
 pthread_mutex_unlock(&callbacks.mutex);
 while(retired){
  retired_callback_class *next=retired->next;
  (*creator_env)->DeleteGlobalRef(creator_env,retired->bridge);
  free(retired);
  retired=next;
 }
 pthread_mutex_lock(&vm->scope_mutex);
 while(vm->owned_scopes!=0){
  if(pthread_cond_wait(&vm->scope_changed,&vm->scope_mutex)!=0){pthread_mutex_unlock(&vm->scope_mutex);return J2RJVM_HOST_ENV;}
 }
 pthread_mutex_unlock(&vm->scope_mutex);
 jint status=(*vm->java)->DestroyJavaVM(vm->java);
 if(status==JNI_OK){vm->java=NULL;
 pthread_cond_destroy(&vm->scope_changed);
 pthread_mutex_destroy(&vm->scope_mutex);
 free(vm);
 }else{
 pthread_mutex_lock(&callbacks.mutex);
 callbacks.alive=1;
 pthread_mutex_unlock(&callbacks.mutex);
 }return status;
}
int32_t j2rjvm_global_clone(j2rjvm_vm *vm,void *object,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 if(!object){END(J2RJVM_HOST_ARGUMENT);
 }*result=(*e)->NewGlobalRef(e,object);
 CHECK();
 END(*result?0:J2RJVM_HOST_RETAIN);
}
int32_t j2rjvm_global_delete(j2rjvm_vm *vm,void *object) {
 /* Drop must not allocate a local frame or Throwable global. DeleteGlobalRef
  * itself cannot throw. Attaching is necessary only for detached Rust workers. */
 if(!vm||!vm->java)return J2RJVM_HOST_ARGUMENT;
 JNIEnv *e=NULL;
 jint status=(*vm->java)->GetEnv(vm->java,(void **)&e,JNI_VERSION_1_8);
 int attached=0;
 if(status==JNI_EDETACHED){
  JavaVMAttachArgs args={JNI_VERSION_1_8,NULL,NULL};
  if((*vm->java)->AttachCurrentThreadAsDaemon(vm->java,(void **)&e,&args)!=JNI_OK)return J2RJVM_HOST_ENV;
  attached=1;
 }else if(status!=JNI_OK)return J2RJVM_HOST_ENV;
 if(object)(*e)->DeleteGlobalRef(e,object);
 if(attached&&(*vm->java)->DetachCurrentThread(vm->java)!=JNI_OK)return J2RJVM_HOST_ENV;
 return 0;
}
int32_t j2rjvm_same_object(j2rjvm_vm *vm,void *left,void *right,int32_t *same,void **error) {
 if(!same)return J2RJVM_HOST_ARGUMENT;
 *same=0;
 START(vm,error);
 *same=(*e)->IsSameObject(e,left,right)?1:0;
 END(0);
}
int32_t j2rjvm_string_new(j2rjvm_vm *vm,const uint16_t *units,int32_t count,void **result,void **error) {
 if(!result||count<0||(!units&&count))return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 jobject string=(*e)->NewString(e,(const jchar *)units,count);
 END(promote(e,string,result,error));
}
int32_t j2rjvm_string_length(j2rjvm_vm *vm,void *string,int32_t *length,void **error) {
 if(!length)return J2RJVM_HOST_ARGUMENT;
 *length=0;
 START(vm,error);
 TYPE(string,"java/lang/String");
 *length=(*e)->GetStringLength(e,string);
 END(0);
}
int32_t j2rjvm_string_copy(j2rjvm_vm *vm,void *string,uint16_t *units,int32_t count,void **error) {
 if(count<0||(!units&&count))return J2RJVM_HOST_ARGUMENT;
 START(vm,error);
 TYPE(string,"java/lang/String");
 jsize actual=(*e)->GetStringLength(e,string);
 CHECK();
 if(actual!=count){END(J2RJVM_HOST_ARGUMENT);
 }
 if(count)(*e)->GetStringRegion(e,string,0,count,(jchar *)units);
 END(0);
}
int32_t j2rjvm_load_class(j2rjvm_vm *vm,void *name,int32_t initialize,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 if(name)TYPE(name,"java/lang/String");
 jclass loader_class=(*e)->FindClass(e,"java/lang/ClassLoader");
 CHECK();
 if(!loader_class){END(J2RJVM_HOST_RETAIN);
 }
 jmethodID system=(*e)->GetStaticMethodID(e,loader_class,"getSystemClassLoader","()Ljava/lang/ClassLoader;");
 CHECK();
 if(!system){END(J2RJVM_HOST_RETAIN);
 }
 jobject loader=(*e)->CallStaticObjectMethod(e,loader_class,system);
 CHECK();
 jclass class_class=(*e)->FindClass(e,"java/lang/Class");
 CHECK();
 if(!class_class){END(J2RJVM_HOST_RETAIN);
 }
 jmethodID method=(*e)->GetStaticMethodID(e,class_class,"forName","(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;");
 CHECK();
 if(!method){END(J2RJVM_HOST_RETAIN);
 }
 jobject value=(*e)->CallStaticObjectMethod(e,class_class,method,name,initialize?JNI_TRUE:JNI_FALSE,loader);
 CHECK();
 END(promote(e,value,result,error));
}
int32_t j2rjvm_new_definition_loader(j2rjvm_vm *vm,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 jclass loader_class=(*e)->FindClass(e,"java/lang/ClassLoader");
 CHECK();
 if(!loader_class){END(J2RJVM_HOST_RETAIN);}
 jmethodID system=(*e)->GetStaticMethodID(e,loader_class,"getSystemClassLoader","()Ljava/lang/ClassLoader;");
 CHECK();
 if(!system){END(J2RJVM_HOST_RETAIN);}
 jobject parent=(*e)->CallStaticObjectMethod(e,loader_class,system);
 CHECK();
 jclass url_class=(*e)->FindClass(e,"java/net/URL");
 CHECK();
 if(!url_class){END(J2RJVM_HOST_RETAIN);}
 jobjectArray urls=(*e)->NewObjectArray(e,0,url_class,NULL);
 CHECK();
 if(!urls){END(J2RJVM_HOST_RETAIN);}
 jclass url_loader_class=(*e)->FindClass(e,"java/net/URLClassLoader");
 CHECK();
 if(!url_loader_class){END(J2RJVM_HOST_RETAIN);}
 jmethodID constructor=(*e)->GetMethodID(e,url_loader_class,"<init>","([Ljava/net/URL;Ljava/lang/ClassLoader;)V");
 CHECK();
 if(!constructor){END(J2RJVM_HOST_RETAIN);}
 jobject loader=(*e)->NewObject(e,url_loader_class,constructor,urls,parent);
 CHECK();
 if(!loader){END(J2RJVM_HOST_RETAIN);}
 END(promote(e,loader,result,error));
}
int32_t j2rjvm_define_class(j2rjvm_vm *vm,void *loader,const uint8_t *bytes,int32_t count,void **result,void **error) {
 if(!result||count<0||(!bytes&&count))return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 TYPE(loader,"java/lang/ClassLoader");
 /* Supply a valid address even for an empty buffer; the VM diagnoses the
  * malformed classfile. A null NAME means use the actual classfile name. */
 const uint8_t empty=0;
 const jbyte *buffer=(const jbyte *)(bytes?bytes:&empty);
 jclass defined=(*e)->DefineClass(e,NULL,loader,buffer,count);
 CHECK();
 if(!defined){END(J2RJVM_HOST_RETAIN);}
 END(promote(e,defined,result,error));
}
int32_t j2rjvm_check_receiver(j2rjvm_vm *vm,void *actual_class,void *nullable_object,void **error) {
 START(vm,error);
 TYPE(actual_class,"java/lang/Class");
 if(!nullable_object){END(null_receiver(e,error));}
 jboolean compatible=(*e)->IsInstanceOf(e,nullable_object,actual_class);
 CHECK();
 END(compatible?J2RJVM_OK:J2RJVM_HOST_RECEIVER);
}
int32_t j2rjvm_class_of(j2rjvm_vm *vm,void *object,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 if(!object){END(null_receiver(e,error));
 }
 jobject type=(*e)->GetObjectClass(e,object);
 END(promote(e,type,result,error));
}
int32_t j2rjvm_class_name(j2rjvm_vm *vm,void *klass,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 TYPE(klass,"java/lang/Class");
 jobject name=NULL;
 status=object_call(e,klass,"java/lang/Class","getName","()Ljava/lang/String;",(jobject *)&name,error);
 if(status){END(status);
 }if(!name){END(J2RJVM_HOST_RETAIN);
 }END(promote(e,name,result,error));
}
int32_t j2rjvm_throwable_is_instance(j2rjvm_vm *vm,void *klass,void *throwable,int32_t *result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=0;
 START(vm,error);
 TYPE(klass,"java/lang/Class");
 TYPE(throwable,"java/lang/Throwable");
 jboolean matches=(*e)->IsInstanceOf(e,throwable,klass);
 CHECK();
 *result=matches!=JNI_FALSE;
 END(0);
}
int32_t j2rjvm_throwable_message(j2rjvm_vm *vm,void *throwable,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 TYPE(throwable,"java/lang/Throwable");
 jobject message=NULL;
 status=object_call(e,throwable,"java/lang/Throwable","getMessage","()Ljava/lang/String;",(jobject *)&message,error);
 if(status){END(status);
 }END(promote(e,message,result,error));
}
int32_t j2rjvm_public_zero_constructor(j2rjvm_vm *vm,void *klass,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 TYPE(klass,"java/lang/Class");
 jclass cc=(*e)->FindClass(e,"java/lang/Class");
 CHECK();
 if(!cc){END(J2RJVM_HOST_RETAIN);
 }
 jobjectArray parameters=(*e)->NewObjectArray(e,0,cc,NULL);
 CHECK();
 if(!parameters){END(J2RJVM_HOST_RETAIN);
 }
 jmethodID lookup=(*e)->GetMethodID(e,cc,"getConstructor","([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;");
 CHECK();
 if(!lookup){END(J2RJVM_HOST_RETAIN);
 }
 jobject ctor=(*e)->CallObjectMethod(e,klass,lookup,parameters);
 CHECK();
 if(!ctor){END(J2RJVM_HOST_RETAIN);
 }
 jclass object_class=(*e)->FindClass(e,"java/lang/Object");
 CHECK();
 if(!object_class){END(J2RJVM_HOST_RETAIN);
 }
 jobjectArray args=(*e)->NewObjectArray(e,0,object_class,NULL);
 CHECK();
 if(!args){END(J2RJVM_HOST_RETAIN);
 }
 jclass ct=(*e)->FindClass(e,"java/lang/reflect/Constructor");
 CHECK();
 if(!ct){END(J2RJVM_HOST_RETAIN);
 }
 jmethodID invoke=(*e)->GetMethodID(e,ct,"newInstance","([Ljava/lang/Object;)Ljava/lang/Object;");
 CHECK();
 if(!invoke){END(J2RJVM_HOST_RETAIN);
 }
 jobject value=(*e)->CallObjectMethod(e,ctor,invoke,args);
 CHECK();
 END(promote(e,value,result,error));
}

static int32_t reflected_modifiers(JNIEnv *e,jobject reflected,const char *owner,jint *modifiers,void **error) {
 jclass type=(*e)->FindClass(e,owner);
 int32_t status=capture(e,error);
 if(status)return status;
 if(!type)return J2RJVM_HOST_RETAIN;
 jmethodID method=(*e)->GetMethodID(e,type,"getModifiers","()I");
 status=capture(e,error);
 if(status)return status;
 if(!method)return J2RJVM_HOST_RETAIN;
 *modifiers=(*e)->CallIntMethod(e,reflected,method);
 return capture(e,error);
}
int32_t j2rjvm_public_void_zero(j2rjvm_vm *vm,void *receiver,void *method_name,void **error) {
 START(vm,error);
 if(!receiver){END(null_receiver(e,error));
 }TYPE(method_name,"java/lang/String");
 jclass owner=(*e)->GetObjectClass(e,receiver);
 CHECK();
 if(!owner){END(J2RJVM_HOST_RETAIN);
 }
 jclass cc=(*e)->FindClass(e,"java/lang/Class");
 CHECK();
 if(!cc){END(J2RJVM_HOST_RETAIN);
 }
 jobjectArray parameters=(*e)->NewObjectArray(e,0,cc,NULL);
 CHECK();
 if(!parameters){END(J2RJVM_HOST_RETAIN);
 }
 jmethodID lookup=(*e)->GetMethodID(e,cc,"getMethod","(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;");
 CHECK();
 if(!lookup){END(J2RJVM_HOST_RETAIN);
 }
 jobject method=(*e)->CallObjectMethod(e,owner,lookup,method_name,parameters);
 CHECK();
 if(!method){END(J2RJVM_HOST_RETAIN);
 }
 jint modifiers=0;
 status=reflected_modifiers(e,method,"java/lang/reflect/Method",&modifiers,error);
 if(status){END(status);
 }
 if(!(modifiers&1)||(modifiers&8)){END(J2RJVM_HOST_TYPE);
 }
 jobject returned=NULL;
 status=object_call(e,method,"java/lang/reflect/Method","getReturnType","()Ljava/lang/Class;",(jobject *)&returned,error);
 if(status){END(status);
 }if(!returned){END(J2RJVM_HOST_RETAIN);
 }
 jstring descriptor=NULL;
 status=object_call(e,returned,"java/lang/Class","descriptorString","()Ljava/lang/String;",(jobject *)&descriptor,error);
 if(status){END(status);
 }if(!descriptor){END(J2RJVM_HOST_RETAIN);
 }
 jchar unit=0;
 jsize count=(*e)->GetStringLength(e,descriptor);
 CHECK();
 if(count!=1){END(J2RJVM_HOST_TYPE);
 }
 (*e)->GetStringRegion(e,descriptor,0,1,&unit);
 CHECK();
 if(unit!='V'){END(J2RJVM_HOST_TYPE);
 }
 jmethodID id=(*e)->FromReflectedMethod(e,method);
 CHECK();
 if(!id){END(J2RJVM_HOST_RETAIN);
 }
 (*e)->CallVoidMethod(e,receiver,id);
 END(0);
}

int32_t j2rjvm_declared_field(j2rjvm_vm *vm,void *klass,void *name,void *descriptor,j2rjvm_field_info *result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 memset(result,0,sizeof(*result));
 START(vm,error);
 TYPE(klass,"java/lang/Class");
 TYPE(name,"java/lang/String");
 TYPE(descriptor,"java/lang/String");
 jclass cc=(*e)->FindClass(e,"java/lang/Class");
 CHECK();
 if(!cc){END(J2RJVM_HOST_RETAIN);
 }
 jmethodID lookup=(*e)->GetMethodID(e,cc,"getDeclaredField","(Ljava/lang/String;)Ljava/lang/reflect/Field;");
 CHECK();
 if(!lookup){END(J2RJVM_HOST_RETAIN);
 }
 jobject field=(*e)->CallObjectMethod(e,klass,lookup,name);
 CHECK();
 if(!field){END(J2RJVM_HOST_RETAIN);
 }
 jobject owner=NULL;
 status=object_call(e,field,"java/lang/reflect/Field","getDeclaringClass","()Ljava/lang/Class;",(jobject *)&owner,error);
 if(status){END(status);
 }if(!owner){END(J2RJVM_HOST_RETAIN);
 }
 if(!(*e)->IsSameObject(e,owner,klass)){END(J2RJVM_HOST_TYPE);
 }
 jobject type=NULL;
 status=object_call(e,field,"java/lang/reflect/Field","getType","()Ljava/lang/Class;",(jobject *)&type,error);
 if(status){END(status);
 }if(!type){END(J2RJVM_HOST_RETAIN);
 }
 jstring actual=NULL;
 status=object_call(e,type,"java/lang/Class","descriptorString","()Ljava/lang/String;",(jobject *)&actual,error);
 if(status){END(status);
 }if(!actual){END(J2RJVM_HOST_RETAIN);
 }
 int same=0;
 status=strings_equal(e,actual,descriptor,&same,error);
 if(status){END(status);
 }if(!same){END(J2RJVM_HOST_DESCRIPTOR);
 }
 jsize length=(*e)->GetStringLength(e,actual);
 CHECK();
 if(length<1){END(J2RJVM_HOST_DESCRIPTOR);
 }
 jchar head=0;
 (*e)->GetStringRegion(e,actual,0,1,&head);
 CHECK();
 int32_t kind=head=='I'?J2RJVM_FIELD_INT:head=='Z'?J2RJVM_FIELD_BOOLEAN:head=='C'?J2RJVM_FIELD_CHAR:(head=='L'||head=='[')?J2RJVM_FIELD_REFERENCE:0;
 if(!kind){END(J2RJVM_HOST_UNSUPPORTED_KIND);
 }
 jint modifiers=0;
 status=reflected_modifiers(e,field,"java/lang/reflect/Field",&modifiers,error);
 if(status){END(status);
 }
 void *global_owner=NULL,*global_type=NULL,*global_field=NULL;
 status=promote(e,owner,&global_owner,error);
 if(!status)status=promote(e,type,&global_type,error);
 if(!status)status=promote(e,field,&global_field,error);
 if(status){if(global_owner)(*e)->DeleteGlobalRef(e,global_owner);
 if(global_type)(*e)->DeleteGlobalRef(e,global_type);
 if(global_field)(*e)->DeleteGlobalRef(e,global_field);
 END(status);
 }
 result->declaring_class=global_owner;
 result->field_type=global_type;
 result->reflected_field=global_field;
 result->kind=kind;
 result->is_static=(modifiers&8)!=0;
 result->is_final=(modifiers&16)!=0;
 END(0);
}
static int32_t field_check(JNIEnv *e,const j2rjvm_field_info *field,jobject receiver,int32_t kind,int writing,void **error) {
 if(!field||!field->declaring_class||!field->field_type||!field->reflected_field)return J2RJVM_HOST_ARGUMENT;
 if(field->is_static)return J2RJVM_HOST_STATIC;
 if(writing&&field->is_final)return J2RJVM_HOST_FINAL;
 if(field->kind!=kind)return J2RJVM_HOST_FIELD_KIND;
 if(!receiver)return null_receiver(e,error);
 jboolean valid=(*e)->IsInstanceOf(e,receiver,field->declaring_class);
 int32_t status=capture(e,error);
 return status?status:(valid?0:J2RJVM_HOST_RECEIVER);
}
/* HotSpot FromReflectedField initializes its declaring class. Keep it out of
 * metadata lookup and rejected accesses. The retained reflected Field keeps
 * the exact declaration alive; this ID exists only for the current JNI call. */
static int32_t field_id(JNIEnv *e,const j2rjvm_field_info *field,jfieldID *id,void **error) {
 *id=(*e)->FromReflectedField(e,field->reflected_field);
 int32_t status=capture(e,error);
 return status?status:(*id?0:J2RJVM_HOST_RETAIN);
}
#define FIELD(kind,writing) do{status=field_check(e,field,receiver,kind,writing,error);if(status){END(status);}}while(0)
#define FIELD_ID() jfieldID id=NULL;status=field_id(e,field,&id,error);if(status){END(status);}
int32_t j2rjvm_field_get_int(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,int32_t *value,void **error){
 if(!value)return J2RJVM_HOST_ARGUMENT;
 *value=0;
 START(vm,error);
 FIELD(J2RJVM_FIELD_INT,0);
 FIELD_ID();
 *value=(*e)->GetIntField(e,receiver,id);
 END(0);
}
int32_t j2rjvm_field_set_int(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,int32_t value,void **error){START(vm,error);
 FIELD(J2RJVM_FIELD_INT,1);
 FIELD_ID();
 (*e)->SetIntField(e,receiver,id,(jint)value);
 END(0);
 }
int32_t j2rjvm_field_get_boolean(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,uint8_t *value,void **error){
 if(!value)return J2RJVM_HOST_ARGUMENT;
 *value=0;
 START(vm,error);
 FIELD(J2RJVM_FIELD_BOOLEAN,0);
 FIELD_ID();
 *value=(*e)->GetBooleanField(e,receiver,id)?1:0;
 END(0);
}
int32_t j2rjvm_field_set_boolean(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,uint8_t value,void **error){
 if(value>1)return J2RJVM_HOST_ARGUMENT;
 START(vm,error);
 FIELD(J2RJVM_FIELD_BOOLEAN,1);
 FIELD_ID();
 (*e)->SetBooleanField(e,receiver,id,value?JNI_TRUE:JNI_FALSE);
 END(0);
}
int32_t j2rjvm_field_get_char(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,uint16_t *value,void **error){
 if(!value)return J2RJVM_HOST_ARGUMENT;
 *value=0;
 START(vm,error);
 FIELD(J2RJVM_FIELD_CHAR,0);
 FIELD_ID();
 *value=(*e)->GetCharField(e,receiver,id);
 END(0);
}
int32_t j2rjvm_field_set_char(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,uint16_t value,void **error){START(vm,error);
 FIELD(J2RJVM_FIELD_CHAR,1);
 FIELD_ID();
 (*e)->SetCharField(e,receiver,id,(jchar)value);
 END(0);
 }
int32_t j2rjvm_field_get_reference(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,void **result,void **error){
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 FIELD(J2RJVM_FIELD_REFERENCE,0);
 FIELD_ID();
 jobject value=(*e)->GetObjectField(e,receiver,id);
 END(promote(e,value,result,error));
}
int32_t j2rjvm_field_set_reference(j2rjvm_vm *vm,const j2rjvm_field_info *field,void *receiver,void *value,void **error){
 START(vm,error);
 FIELD(J2RJVM_FIELD_REFERENCE,1);
 if(value&&!(*e)->IsInstanceOf(e,value,field->field_type)){CHECK();
 END(J2RJVM_HOST_REFERENCE_TYPE);
 }CHECK();
 FIELD_ID();
 (*e)->SetObjectField(e,receiver,id,value);
 END(0);
}

static void callback_host_failure(const char *detail) {
 fprintf(stderr,"java2rust-jvm host callback failure: %s\n",detail);
 fflush(stderr);
 abort();
}
static void callback_leave(int handler) {
 pthread_mutex_lock(&callbacks.mutex);
 if(handler)--callbacks.handlers;
 --callbacks.entries;
 pthread_cond_broadcast(&callbacks.changed);
 pthread_mutex_unlock(&callbacks.mutex);
}
static int32_t callbacks_stop_vm(j2rjvm_vm *vm) {
 pthread_mutex_lock(&callbacks.mutex);
 if(callbacks.vm!=vm||callbacks.open){pthread_mutex_unlock(&callbacks.mutex);return -103;}
 callbacks.alive=0;
 while(callbacks.entries!=0)pthread_cond_wait(&callbacks.changed,&callbacks.mutex);
 pthread_mutex_unlock(&callbacks.mutex);
 return 0;
}
static void callback_delete_inputs(JNIEnv *e,jobject receiver,void **slots,jsize count) {
 if(receiver)(*e)->DeleteGlobalRef(e,receiver);
 for(jsize i=0;i<count;++i)if(slots[i])(*e)->DeleteGlobalRef(e,slots[i]);
 free(slots);
}
static void callback_auth_free(JNIEnv *e,callback_auth *auth){
 if(!auth)return;
 if(auth->helper)(*e)->DeleteGlobalRef(e,auth->helper);
 for(int32_t i=0;i<auth->count;++i){retained_callback_permit *p=&auth->permits[i];if(p->owner)(*e)->DeleteGlobalRef(e,p->owner);if(p->method)(*e)->DeleteGlobalRef(e,p->method);if(p->descriptor)(*e)->DeleteGlobalRef(e,p->descriptor);}
 free(auth->permits);free(auth);
}
static int32_t callback_auth_build(JNIEnv *e,jobject helper,const j2rjvm_callback_permit *inputs,int32_t count,callback_auth **result,void **error){
 *result=NULL;if(!helper||!inputs||count<=0||(size_t)count>SIZE_MAX/sizeof(retained_callback_permit))return J2RJVM_HOST_ARGUMENT;
 callback_auth *auth=calloc(1,sizeof(*auth));if(!auth)return J2RJVM_HOST_RETAIN;
 auth->permits=calloc((size_t)count,sizeof(*auth->permits));if(!auth->permits){free(auth);return J2RJVM_HOST_RETAIN;}auth->count=count;
 int32_t status=0;
 auth->helper=(*e)->NewGlobalRef(e,helper);status=capture(e,error);if(status||!auth->helper){status=status?status:J2RJVM_HOST_RETAIN;goto failed;}
 /* GetStaticMethodID initializes only the exact runtime-owned helper, whose
  * definition contains JDK StackWalker metadata and no SOURCE code. */
 auth->capture=(*e)->GetStaticMethodID(e,helper,"capture","()[Ljava/lang/Object;");status=capture(e,error);if(status||!auth->capture){status=status?status:J2RJVM_HOST_RETAIN;goto failed;}
 for(int32_t i=0;i<count;++i){
  const j2rjvm_callback_permit *in=&inputs[i];retained_callback_permit *out=&auth->permits[i];
  if(in->operation<0||in->bci<0||!in->owner||!in->method||in->method_count<=0||!in->descriptor||in->descriptor_count<=0){status=J2RJVM_HOST_ARGUMENT;goto failed;}
  out->operation=in->operation;out->bci=in->bci;
  out->owner=(*e)->NewGlobalRef(e,in->owner);status=capture(e,error);if(status||!out->owner){status=status?status:J2RJVM_HOST_RETAIN;goto failed;}
  jstring method=(*e)->NewString(e,(const jchar *)in->method,in->method_count);status=capture(e,error);if(status||!method){status=status?status:J2RJVM_HOST_RETAIN;goto failed;}
  out->method=(*e)->NewGlobalRef(e,method);(*e)->DeleteLocalRef(e,method);status=capture(e,error);if(status||!out->method){status=status?status:J2RJVM_HOST_RETAIN;goto failed;}
  jstring descriptor=(*e)->NewString(e,(const jchar *)in->descriptor,in->descriptor_count);status=capture(e,error);if(status||!descriptor){status=status?status:J2RJVM_HOST_RETAIN;goto failed;}
  out->descriptor=(*e)->NewGlobalRef(e,descriptor);(*e)->DeleteLocalRef(e,descriptor);status=capture(e,error);if(status||!out->descriptor){status=status?status:J2RJVM_HOST_RETAIN;goto failed;}
 }
 *result=auth;return 0;
failed:callback_auth_free(e,auth);return status;
}
static int callback_auth_matches(JNIEnv *e,const callback_auth *auth,jobject bridge,jint operation){
 jobject tuple=(*e)->CallStaticObjectMethod(e,auth->helper,auth->capture);
 if((*e)->ExceptionCheck(e))return 0;
 jclass array=(*e)->FindClass(e,"[Ljava/lang/Object;");if((*e)->ExceptionCheck(e))return 0;
 if(!tuple||!(*e)->IsInstanceOf(e,tuple,array)||(*e)->GetArrayLength(e,tuple)!=12)return 0;
 jclass clazz=(*e)->FindClass(e,"java/lang/Class");if((*e)->ExceptionCheck(e))return 0;
 jclass string=(*e)->FindClass(e,"java/lang/String");if((*e)->ExceptionCheck(e))return 0;
 jclass integer=(*e)->FindClass(e,"java/lang/Integer");if((*e)->ExceptionCheck(e))return 0;
 jmethodID int_value=(*e)->GetMethodID(e,integer,"intValue","()I");if((*e)->ExceptionCheck(e)||!int_value)return 0;
 jobject parts[12];jint bci[3];
 for(int i=0;i<12;++i){parts[i]=(*e)->GetObjectArrayElement(e,tuple,i);if((*e)->ExceptionCheck(e))return 0;if(!parts[i]||!(*e)->IsInstanceOf(e,parts[i],i%4==0?clazz:(i%4==3?integer:string)))return 0;}
 for(int i=0;i<3;++i){bci[i]=(*e)->CallIntMethod(e,parts[i*4+3],int_value);if((*e)->ExceptionCheck(e))return 0;}
 if(!(*e)->IsSameObject(e,parts[0],auth->helper)||!(*e)->IsSameObject(e,parts[4],bridge)||bci[0]<0||bci[1]!=-1)return 0;
 jstring capture_name=(*e)->NewStringUTF(e,"capture");if((*e)->ExceptionCheck(e))return 0;
 jstring capture_desc=(*e)->NewStringUTF(e,"()[Ljava/lang/Object;");if((*e)->ExceptionCheck(e))return 0;
 jstring invoke_name=(*e)->NewStringUTF(e,"invoke");if((*e)->ExceptionCheck(e))return 0;
 jstring invoke_desc=(*e)->NewStringUTF(e,"(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;");if((*e)->ExceptionCheck(e))return 0;
 void *error=NULL;int same=0;int32_t status;
 jobject left[4]={parts[1],parts[2],parts[5],parts[6]};jobject right[4]={capture_name,capture_desc,invoke_name,invoke_desc};
 for(int i=0;i<4;++i){status=strings_equal(e,left[i],right[i],&same,&error);if(status)goto failed;if(!same)return 0;}
 /* Exactly helper/current-native-bridge were consumed. In particular do not
  * skip an older native bridge frame to find an approved SOURCE deeper down. */
 for(int32_t i=0;i<auth->count;++i){const retained_callback_permit *p=&auth->permits[i];if(p->operation!=operation||p->bci!=bci[2]||!(*e)->IsSameObject(e,p->owner,parts[8]))continue;
  status=strings_equal(e,p->method,parts[9],&same,&error);if(status)goto failed;if(!same)continue;
  status=strings_equal(e,p->descriptor,parts[10],&same,&error);if(status)goto failed;if(same)return 1;
 }
 return 0;
failed:if(error){(*e)->Throw(e,error);(*e)->DeleteGlobalRef(e,error);}return 0;
}
static int32_t callback_auth_drop(j2rjvm_vm *vm,callback_auth *auth){
 if(!auth)return 0;
 JNIEnv *e=NULL;jint status=(*vm->java)->GetEnv(vm->java,(void **)&e,JNI_VERSION_1_8);int attached=0;
 if(status==JNI_EDETACHED){JavaVMAttachArgs args={JNI_VERSION_1_8,NULL,NULL};if((*vm->java)->AttachCurrentThreadAsDaemon(vm->java,(void **)&e,&args)!=JNI_OK)return J2RJVM_HOST_ENV;attached=1;}else if(status!=JNI_OK)return J2RJVM_HOST_ENV;
 callback_auth_free(e,auth);if(attached&&(*vm->java)->DetachCurrentThread(vm->java)!=JNI_OK)return J2RJVM_HOST_ENV;return 0;
}
static jobject JNICALL callback_thunk(JNIEnv *e,jclass bridge,jint operation,jobject receiver,jobjectArray arguments) {
 /* No JNIEnv call or borrowed pointer access precedes this permanent gate. */
 pthread_mutex_lock(&callbacks.mutex);
 if(!callbacks.alive){pthread_mutex_unlock(&callbacks.mutex);callback_host_failure("entry after JVM shutdown admission closed");}
 ++callbacks.entries;
 int admitted=callbacks.open;
 void *context=NULL;
 j2rjvm_callback_fn invoke=NULL;
 jobject expected=NULL;callback_auth *auth=NULL;
 if(admitted){++callbacks.handlers;context=callbacks.context;invoke=callbacks.invoke;expected=callbacks.bridge;auth=callbacks.auth;}
 pthread_mutex_unlock(&callbacks.mutex);
 if(!admitted){
  jclass error=(*e)->FindClass(e,"java/lang/UnsatisfiedLinkError");
  if(!(*e)->ExceptionCheck(e)&&error)(*e)->ThrowNew(e,error,"JVM callback session is closed");
  callback_leave(0);
  return NULL;
 }
 if(!(*e)->IsSameObject(e,bridge,expected)){
  jclass error=(*e)->FindClass(e,"java/lang/UnsatisfiedLinkError");
  if(!(*e)->ExceptionCheck(e)&&error)(*e)->ThrowNew(e,error,"JVM callback class session is retired");
  callback_leave(1);
  return NULL;
 }
 if((*e)->PushLocalFrame(e,48)<0){callback_leave(1);return NULL;}
 if(auth&&!callback_auth_matches(e,auth,bridge,operation)){
  if(!(*e)->ExceptionCheck(e)){jclass denied=(*e)->FindClass(e,"java/lang/IllegalAccessError");if(!(*e)->ExceptionCheck(e)&&denied)(*e)->ThrowNew(e,denied,"JVM callback did not originate at its permitted wrapper callsite");}
  (*e)->PopLocalFrame(e,NULL);callback_leave(1);return NULL;
 }
 jobject global_receiver=NULL;
 void **slots=NULL;
 jsize count=0;
 jsize retained=0;
 if(receiver){
  global_receiver=(*e)->NewGlobalRef(e,receiver);
  if((*e)->ExceptionCheck(e))goto import_failed;
  if(!global_receiver)callback_host_failure("receiver global retention without Throwable");
 }
 if(arguments){
  count=(*e)->GetArrayLength(e,arguments);
  if((*e)->ExceptionCheck(e))goto import_failed;
  if((size_t)count>SIZE_MAX/sizeof(void *))callback_host_failure("argument count overflow");
  if(count){slots=calloc((size_t)count,sizeof(void *));if(!slots)callback_host_failure("host argument allocation");}
  for(jsize i=0;i<count;++i){
   jobject local=(*e)->GetObjectArrayElement(e,arguments,i);
   if((*e)->ExceptionCheck(e))goto import_failed;
   if(local){
    slots[i]=(*e)->NewGlobalRef(e,local);
    (*e)->DeleteLocalRef(e,local);
    if((*e)->ExceptionCheck(e)){retained=i+1;goto import_failed;}
    if(!slots[i])callback_host_failure("argument global retention without Throwable");
   }
   retained=i+1;
  }
 }
 /* Rust adopts ALL input globals before entering the handler. C retains only
  * the temporary pointer array. The handler output owner stays live until the
  * JNI local/pending Throwable has been installed. */
 j2rjvm_callback_output output=invoke(context,operation,global_receiver,slots,count,arguments==NULL);
 free(slots);
 jobject result=NULL;
 if(output.status==0){
  if(output.object)result=(*e)->NewLocalRef(e,output.object);
 }else if(output.status==1){
  if(!output.object)callback_host_failure("missing original Throwable");
  /* Error::Java carries an untyped safe JavaRef. Validate its actual bootstrap
   * class before JNI Throw; a String is not a legal jthrowable argument. */
  jclass throwable=(*e)->FindClass(e,"java/lang/Throwable");
  if((*e)->ExceptionCheck(e)||!throwable)callback_host_failure("Throwable validation lookup failed");
  jboolean valid=(*e)->IsInstanceOf(e,output.object,throwable);
  if((*e)->ExceptionCheck(e)||!valid)callback_host_failure("non-Throwable Java error object");
  if((*e)->Throw(e,output.object)!=JNI_OK&&!(*e)->ExceptionCheck(e))callback_host_failure("Throw failed without pending Throwable");
 }else callback_host_failure(output.status==-105?"Rust panic":"Rust host/protocol refusal");
 if(output.release)output.release(output.release_context);
 result=(*e)->PopLocalFrame(e,result);
 callback_leave(1);
 return result;
import_failed:
 callback_delete_inputs(e,global_receiver,slots,retained);
 (*e)->PopLocalFrame(e,NULL);
 callback_leave(1);
 return NULL;
}

/* Verify the dedicated class has exactly one native method, static
 * Object invoke(int,Object,Object[]). No FromReflectedMethod/GetMethodID on
 * that class: registration metadata must not initialize its owner. */
static int32_t callback_bridge_contract(JNIEnv *e,jobject bridge,void **error) {
 jobject methods=NULL;
 int32_t status=object_call(e,bridge,"java/lang/Class","getDeclaredMethods","()[Ljava/lang/reflect/Method;",&methods,error);
 if(status)return status;
 if(!methods)return J2RJVM_HOST_RETAIN;
 jsize count=(*e)->GetArrayLength(e,methods);
 status=capture(e,error);if(status)return status;
 jobject selected=NULL;
 int natives=0;
 for(jsize i=0;i<count;++i){
  jobject method=(*e)->GetObjectArrayElement(e,methods,i);
  status=capture(e,error);if(status)return status;
  jint flags=0;status=reflected_modifiers(e,method,"java/lang/reflect/Method",&flags,error);if(status)return status;
  if(flags&0x100){++natives;selected=method;if(!(flags&8))return -104;}
  else (*e)->DeleteLocalRef(e,method);
 }
 if(natives!=1||!selected)return -104;
 jobject name=NULL;status=object_call(e,selected,"java/lang/reflect/Method","getName","()Ljava/lang/String;",&name,error);if(status)return status;
 jstring invoke_name=(*e)->NewStringUTF(e,"invoke");status=capture(e,error);if(status)return status;
 int same=0;status=strings_equal(e,name,invoke_name,&same,error);if(status)return status;if(!same)return -104;
 jobject returned=NULL;status=object_call(e,selected,"java/lang/reflect/Method","getReturnType","()Ljava/lang/Class;",&returned,error);if(status)return status;
 jclass object=(*e)->FindClass(e,"java/lang/Object");status=capture(e,error);if(status)return status;
 if(!object||!(*e)->IsSameObject(e,returned,object))return -104;
 jobject parameters=NULL;status=object_call(e,selected,"java/lang/reflect/Method","getParameterTypes","()[Ljava/lang/Class;",&parameters,error);if(status)return status;
 jsize arity=(*e)->GetArrayLength(e,parameters);status=capture(e,error);if(status)return status;if(arity!=3)return -104;
 jclass integer=(*e)->FindClass(e,"java/lang/Integer");status=capture(e,error);if(status)return status;if(!integer)return J2RJVM_HOST_RETAIN;
 jfieldID type_id=(*e)->GetStaticFieldID(e,integer,"TYPE","Ljava/lang/Class;");status=capture(e,error);if(status)return status;if(!type_id)return J2RJVM_HOST_RETAIN;
 jobject int_type=(*e)->GetStaticObjectField(e,integer,type_id);status=capture(e,error);if(status)return status;
 jclass array=(*e)->FindClass(e,"[Ljava/lang/Object;");status=capture(e,error);if(status)return status;if(!array)return J2RJVM_HOST_RETAIN;
 jobject expected[3]={int_type,object,array};
 for(jsize i=0;i<3;++i){
  jobject parameter=(*e)->GetObjectArrayElement(e,parameters,i);status=capture(e,error);if(status)return status;
  if(!(*e)->IsSameObject(e,parameter,expected[i]))return -104;
 }
 return 0;
}
static int32_t callbacks_begin_impl(j2rjvm_vm *vm,void *bridge_class,void *helper,const j2rjvm_callback_permit *permits,int32_t count,j2rjvm_callback_fn invoke,void *context,void **error) {
 if(!invoke||!context)return J2RJVM_HOST_ARGUMENT;
 START(vm,error);
 TYPE(bridge_class,"java/lang/Class");
 status=callback_bridge_contract(e,bridge_class,error);if(status){END(status);}
 callback_auth *auth=NULL;
 if(helper){TYPE(helper,"java/lang/Class");status=callback_auth_build(e,helper,permits,count,&auth,error);if(status){END(status);}}
 jobject retained=(*e)->NewGlobalRef(e,bridge_class);status=capture(e,error);
 if(status||!retained){callback_auth_free(e,auth);END(status?status:J2RJVM_HOST_RETAIN);}
 retired_callback_class *registration=calloc(1,sizeof(*registration));
 if(!registration){(*e)->DeleteGlobalRef(e,retained);callback_auth_free(e,auth);END(J2RJVM_HOST_RETAIN);}
 registration->bridge=retained;
 pthread_mutex_lock(&callbacks.mutex);
 if(callbacks.vm!=vm||!callbacks.alive||callbacks.open||callbacks.bridge){
  pthread_mutex_unlock(&callbacks.mutex);(*e)->DeleteGlobalRef(e,retained);free(registration);callback_auth_free(e,auth);END(-103);
 }
 for(retired_callback_class *prior=callbacks.retired;prior;prior=prior->next){
  if((*e)->IsSameObject(e,prior->bridge,bridge_class)){
   pthread_mutex_unlock(&callbacks.mutex);(*e)->DeleteGlobalRef(e,retained);free(registration);callback_auth_free(e,auth);END(-106);
  }
 }
 callbacks.registration=registration;
 callbacks.open=1;callbacks.bridge=retained;callbacks.context=context;callbacks.invoke=invoke;callbacks.auth=auth;
 pthread_mutex_unlock(&callbacks.mutex);
 JNINativeMethod method={"invoke","(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",(void *)callback_thunk};
 jint registered=(*e)->RegisterNatives(e,bridge_class,&method,1);
 status=capture(e,error);
 if(status||registered!=JNI_OK){void *rollback_error=NULL;j2rjvm_callbacks_end(vm,&rollback_error);if(rollback_error)(*e)->DeleteGlobalRef(e,rollback_error);END(status?status:J2RJVM_HOST_ENV);}
 status=leave(&s,0,error);
 if(status){void *rollback_error=NULL;j2rjvm_callbacks_end(vm,&rollback_error);if(rollback_error)j2rjvm_global_delete(vm,rollback_error);}
 return status;
}
int32_t j2rjvm_callbacks_begin(j2rjvm_vm *vm,void *bridge_class,j2rjvm_callback_fn invoke,void *context,void **error){return callbacks_begin_impl(vm,bridge_class,NULL,NULL,0,invoke,context,error);}
int32_t j2rjvm_callbacks_begin_authenticated(j2rjvm_vm *vm,void *bridge_class,void *helper,const j2rjvm_callback_permit *permits,int32_t count,j2rjvm_callback_fn invoke,void *context,void **error){
 if(!helper||!permits||count<=0)return J2RJVM_HOST_ARGUMENT;
 return callbacks_begin_impl(vm,bridge_class,helper,permits,count,invoke,context,error);
}

static int32_t callback_unregister(j2rjvm_vm *vm,jobject bridge,void **error) {
 START(vm,error);
 jint status_code=(*e)->UnregisterNatives(e,bridge);
 CHECK();
 END(status_code==JNI_OK?0:J2RJVM_HOST_ENV);
}
int32_t j2rjvm_callbacks_end(j2rjvm_vm *vm,void **error) {
 if(!error)return J2RJVM_HOST_ARGUMENT;
 *error=NULL;
 pthread_mutex_lock(&callbacks.mutex);
 if(callbacks.vm!=vm||!callbacks.open){pthread_mutex_unlock(&callbacks.mutex);return -103;}
 callbacks.open=0;
 jobject bridge=callbacks.bridge;
 pthread_mutex_unlock(&callbacks.mutex);
 int32_t status=callback_unregister(vm,bridge,error);
 pthread_mutex_lock(&callbacks.mutex);
 while(callbacks.handlers!=0)pthread_cond_wait(&callbacks.changed,&callbacks.mutex);
 callback_auth *auth=callbacks.auth;callbacks.auth=NULL;
 callbacks.context=NULL;callbacks.invoke=NULL;callbacks.bridge=NULL;
 callbacks.registration->next=callbacks.retired;
 callbacks.retired=callbacks.registration;
 callbacks.registration=NULL;
 pthread_mutex_unlock(&callbacks.mutex);
 int32_t auth_status=callback_auth_drop(vm,auth);
 return status?status:auth_status;
}

/* Metadata loops release each temporary owner Class local immediately. */
static int32_t platform_object_call(JNIEnv *e,jobject receiver,const char *owner,const char *name,const char *descriptor,jobject *result,void **error) {
 *result=NULL;
 jclass type=(*e)->FindClass(e,owner);
 int32_t status=capture(e,error);if(status)return status;if(!type)return J2RJVM_HOST_RETAIN;
 jmethodID method=(*e)->GetMethodID(e,type,name,descriptor);
 status=capture(e,error);
 if(!status&&method){*result=(*e)->CallObjectMethod(e,receiver,method);status=capture(e,error);}
 else if(!status)status=J2RJVM_HOST_RETAIN;
 (*e)->DeleteLocalRef(e,type);
 return status;
}
/* Actual declared-member metadata. Immutable Class handles describe types;
 * they never contain mirrored Java object values or a mutable JNI ID cache. */
struct j2rjvm_member {
 j2rjvm_vm *vm;
 jobject owner,reflected,name,descriptor,result_type;
 jobject *parameters;
 int32_t *kinds;
 int32_t arity,result_kind,is_static,is_constructor,is_interface,is_abstract,is_private;
};
static void member_free(JNIEnv *e,j2rjvm_member *m) {
 if(!m)return;
 jobject refs[5]={m->owner,m->reflected,m->name,m->descriptor,m->result_type};
 for(size_t i=0;i<5;++i)if(refs[i])(*e)->DeleteGlobalRef(e,refs[i]);
 for(int32_t i=0;i<m->arity;++i)if(m->parameters&&m->parameters[i])(*e)->DeleteGlobalRef(e,m->parameters[i]);
 free(m->parameters);
 free(m->kinds);
 free(m);
}
static int32_t class_boolean(JNIEnv *e,jobject owner,const char *name,jboolean *result,void **error) {
 jclass cc=(*e)->FindClass(e,"java/lang/Class");
 int32_t status=capture(e,error);
 if(status)return status;
 if(!cc)return J2RJVM_HOST_RETAIN;
 jmethodID id=(*e)->GetMethodID(e,cc,name,"()Z");
 status=capture(e,error);
 if(status)return status;
 if(!id)return J2RJVM_HOST_RETAIN;
 *result=(*e)->CallBooleanMethod(e,owner,id);
 return capture(e,error);
}
static int32_t type_kind(JNIEnv *e,jobject type,int32_t *kind,void **error) {
 jobject descriptor=NULL;
 int32_t status=platform_object_call(e,type,"java/lang/Class","descriptorString","()Ljava/lang/String;",&descriptor,error);
 if(status)return status;
 if(!descriptor)return J2RJVM_HOST_RETAIN;
 jchar head=0;
 (*e)->GetStringRegion(e,descriptor,0,1,&head);
 status=capture(e,error);
 (*e)->DeleteLocalRef(e,descriptor);
 if(status)return status;
 *kind=head=='V'?0:head=='I'?1:head=='Z'?2:head=='C'?3:head=='D'?J2RJVM_VALUE_DOUBLE:(head=='L'||head=='[')?4:-1;
 return *kind<0?-107:0;
}
static int32_t append_class_descriptor(JNIEnv *e,jobject type,jchar **buffer,size_t *count,void **error) {
 jobject descriptor=NULL;
 int32_t status=platform_object_call(e,type,"java/lang/Class","descriptorString","()Ljava/lang/String;",&descriptor,error);
 if(status)return status;
 if(!descriptor)return J2RJVM_HOST_RETAIN;
 jsize n=(*e)->GetStringLength(e,descriptor);
 status=capture(e,error);
 if(status)return status;
 if(*count>INT32_MAX-(size_t)n){(*e)->DeleteLocalRef(e,descriptor);
 return J2RJVM_HOST_ARGUMENT;
 }
 jchar *grown=realloc(*buffer,(*count+(size_t)n)*sizeof(jchar));
 if(!grown){(*e)->DeleteLocalRef(e,descriptor);
 return J2RJVM_HOST_RETAIN;
 }
 *buffer=grown;
 (*e)->GetStringRegion(e,descriptor,0,n,grown+*count);
 status=capture(e,error);
 (*e)->DeleteLocalRef(e,descriptor);
 if(status)return status;
 *count+=(size_t)n;
 return 0;
}
static int32_t reflected_descriptor(JNIEnv *e,jobject reflected,int ctor,jstring *result,void **error) {
 const char *type=ctor?"java/lang/reflect/Constructor":"java/lang/reflect/Method";
 jobject parameters=NULL;
 int32_t status=platform_object_call(e,reflected,type,"getParameterTypes","()[Ljava/lang/Class;",&parameters,error);
 if(status)return status;
 if(!parameters)return J2RJVM_HOST_RETAIN;
 jsize n=(*e)->GetArrayLength(e,parameters);
 status=capture(e,error);
 if(status)return status;
 jchar *buffer=malloc(sizeof(jchar));
 if(!buffer)return J2RJVM_HOST_RETAIN;
 buffer[0]='(';
 size_t count=1;
 for(jsize i=0;i<n&&!status;++i){
  jobject parameter=(*e)->GetObjectArrayElement(e,parameters,i);
 status=capture(e,error);
  if(!status)status=append_class_descriptor(e,parameter,&buffer,&count,error);
  if(parameter)(*e)->DeleteLocalRef(e,parameter);
 }
 (*e)->DeleteLocalRef(e,parameters);
 if(status){free(buffer);
 return status;
 }
 jchar *grown=realloc(buffer,(count+2)*sizeof(jchar));
 if(!grown){free(buffer);
 return J2RJVM_HOST_RETAIN;
 }buffer=grown;
 buffer[count++]=')';
 if(ctor)buffer[count++]='V';
 else{
  jobject returned=NULL;
 status=platform_object_call(e,reflected,type,"getReturnType","()Ljava/lang/Class;",&returned,error);
  if(!status)status=append_class_descriptor(e,returned,&buffer,&count,error);
  if(returned)(*e)->DeleteLocalRef(e,returned);
 }
 if(!status){*result=(*e)->NewString(e,buffer,(jsize)count);
 status=capture(e,error);
 if(!status&&!*result)status=J2RJVM_HOST_RETAIN;
 }
 free(buffer);
 return status;
}
int32_t j2rjvm_member_lookup(j2rjvm_vm *vm,void *owner,void *name,void *descriptor,int32_t ctor,j2rjvm_member **result,j2rjvm_member_shape *shape,void **error) {
 if(!result||!shape)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 memset(shape,0,sizeof(*shape));
 START(vm,error);
 TYPE(owner,"java/lang/Class");
 TYPE(name,"java/lang/String");
 TYPE(descriptor,"java/lang/String");
 jobject declared=NULL;
 status=platform_object_call(e,owner,"java/lang/Class",ctor?"getDeclaredConstructors":"getDeclaredMethods",ctor?"()[Ljava/lang/reflect/Constructor;":"()[Ljava/lang/reflect/Method;",&declared,error);
 if(status){END(status);
 }if(!declared){END(J2RJVM_HOST_RETAIN);
 }
 if(ctor){jstring init=(*e)->NewStringUTF(e,"<init>");
 CHECK();
 int same=0;
 status=strings_equal(e,name,init,&same,error);
 if(status){END(status);
 }if(!same){END(-110);
 }}
 jsize count=(*e)->GetArrayLength(e,declared);
 CHECK();
 jobject selected=NULL;
 const char *reflection=ctor?"java/lang/reflect/Constructor":"java/lang/reflect/Method";
 for(jsize i=0;i<count;++i){
  jobject candidate=(*e)->GetObjectArrayElement(e,declared,i);
 CHECK();
  int same=1;
  if(!ctor){jobject actual_name=NULL;
 status=platform_object_call(e,candidate,reflection,"getName","()Ljava/lang/String;",&actual_name,error);
 if(status){END(status);
 }
   status=strings_equal(e,name,actual_name,&same,error);
 if(actual_name)(*e)->DeleteLocalRef(e,actual_name);
 if(status){END(status);
 }}
  if(same){jstring actual=NULL;
 status=reflected_descriptor(e,candidate,ctor,&actual,error);
 if(status){END(status);
 }
   status=strings_equal(e,descriptor,actual,&same,error);
 if(actual)(*e)->DeleteLocalRef(e,actual);
 if(status){END(status);
 }}
  if(same){if(selected){END(-110);
 }selected=(*e)->NewLocalRef(e,candidate);
 CHECK();
 if(!selected){END(J2RJVM_HOST_RETAIN);
 }}
  (*e)->DeleteLocalRef(e,candidate);
 }
 if(!selected){END(-110);
 }
 jobject declaring=NULL;
 status=platform_object_call(e,selected,reflection,"getDeclaringClass","()Ljava/lang/Class;",&declaring,error);
 if(status){END(status);
 }
 if(!declaring||!(*e)->IsSameObject(e,declaring,owner)){END(J2RJVM_HOST_TYPE);
 }
 j2rjvm_member *m=calloc(1,sizeof(*m));
 if(!m){END(J2RJVM_HOST_RETAIN);
 }m->vm=vm;
 m->is_constructor=ctor!=0;
 jint flags=0;
 status=reflected_modifiers(e,selected,reflection,&flags,error);
 jboolean is_interface=JNI_FALSE;
 if(!status)status=class_boolean(e,owner,"isInterface",&is_interface,error);
 m->is_interface=is_interface!=0;
 m->is_static=(flags&8)!=0;
 m->is_private=(flags&2)!=0;
 m->is_abstract=(flags&0x400)!=0;
 jobject parameters=NULL;
 if(!status)status=platform_object_call(e,selected,reflection,"getParameterTypes","()[Ljava/lang/Class;",&parameters,error);
 if(!status){m->arity=(*e)->GetArrayLength(e,parameters);
 status=capture(e,error);
 }
 if(!status&&m->arity){m->parameters=calloc((size_t)m->arity,sizeof(jobject));
 m->kinds=calloc((size_t)m->arity,sizeof(int32_t));
 if(!m->parameters||!m->kinds)status=J2RJVM_HOST_RETAIN;
 }
 for(int32_t i=0;i<m->arity&&!status;++i){
  jobject parameter=(*e)->GetObjectArrayElement(e,parameters,i);
 status=capture(e,error);
  if(!status)status=type_kind(e,parameter,&m->kinds[i],error);
  if(!status&&m->kinds[i]==0)status=-107;
  if(!status)status=promote(e,parameter,(void **)&m->parameters[i],error);
  if(parameter)(*e)->DeleteLocalRef(e,parameter);
 }
 jobject returned=NULL;
 if(!status&&!ctor)status=platform_object_call(e,selected,reflection,"getReturnType","()Ljava/lang/Class;",&returned,error);
 if(!status&&!ctor)status=type_kind(e,returned,&m->result_kind,error);
 if(!status)status=promote(e,owner,(void **)&m->owner,error);
 if(!status)status=promote(e,selected,(void **)&m->reflected,error);
 if(!status)status=promote(e,name,(void **)&m->name,error);
 if(!status)status=promote(e,descriptor,(void **)&m->descriptor,error);
 if(!status&&returned)status=promote(e,returned,(void **)&m->result_type,error);
 if(status){member_free(e,m);
 END(status);
 }
 shape->result_kind=m->result_kind;
 shape->arity=m->arity;
 shape->is_static=m->is_static;
 shape->is_interface=m->is_interface;
 shape->is_abstract=m->is_abstract;
 shape->is_private=m->is_private;
 *result=m;
 END(0);
}
int32_t j2rjvm_member_drop(j2rjvm_vm *vm,j2rjvm_member *m) {
 if(!m)return 0;
 if(!vm||m->vm!=vm)return J2RJVM_HOST_ARGUMENT;
 JNIEnv *e=NULL;
 jint status=(*vm->java)->GetEnv(vm->java,(void **)&e,JNI_VERSION_1_8);
 int attached=0;
 if(status==JNI_EDETACHED){JavaVMAttachArgs args={JNI_VERSION_1_8,NULL,NULL};
 if((*vm->java)->AttachCurrentThreadAsDaemon(vm->java,(void **)&e,&args)!=JNI_OK)return J2RJVM_HOST_ENV;
 attached=1;
 }
 else if(status!=JNI_OK)return J2RJVM_HOST_ENV;
 member_free(e,m);
 if(attached&&(*vm->java)->DetachCurrentThread(vm->java)!=JNI_OK)return J2RJVM_HOST_ENV;
 return 0;
}
static int32_t member_arguments(JNIEnv *e,const j2rjvm_member *m,const j2rjvm_value *args,int32_t count,jvalue **result,void **error) {
 *result=NULL;
 if(count!=m->arity||count<0||(!args&&count))return -111;
 jvalue *values=count?calloc((size_t)count,sizeof(jvalue)):NULL;
 if(count&&!values)return J2RJVM_HOST_RETAIN;
 for(int32_t i=0;i<count;++i){
  if(args[i].kind!=m->kinds[i]){free(values);
 return -112;
 }
  switch(args[i].kind){
  case 1:values[i].i=args[i].payload.i;
 break;
  case 2:if(args[i].payload.z>1){free(values);
 return -112;
 }values[i].z=args[i].payload.z;
 break;
  case 3:values[i].c=args[i].payload.c;
 break;
  case J2RJVM_VALUE_DOUBLE:values[i].d=args[i].payload.d;
 break;
  case 4:if(args[i].payload.reference&&!(*e)->IsInstanceOf(e,args[i].payload.reference,m->parameters[i])){int32_t status=capture(e,error);
 free(values);
 return status?status:J2RJVM_HOST_REFERENCE_TYPE;
 }values[i].l=args[i].payload.reference;
 break;
  default:free(values);
 return -107;
  }
 }
 *result=values;
 return 0;
}
/* A prepared public interface MethodHandle. The Rust owner retains member for
 * the entire lifetime of this immutable object; no SOURCE JNI IDs are used. */
enum { INTERFACE_PRIMITIVE_LANES=4 };
static int interface_primitive_lane(int32_t kind) {
 switch(kind){case 1:return 0;case 2:return 1;case 3:return 2;case J2RJVM_VALUE_DOUBLE:return 3;default:return -1;}
}
struct j2rjvm_interface_callsite {
 j2rjvm_vm *vm;
 const j2rjvm_member *member;
 jobject handle;
 jclass method_handle,object,wrappers[INTERFACE_PRIMITIVE_LANES];
 jmethodID invoke,box[INTERFACE_PRIMITIVE_LANES],unbox[INTERFACE_PRIMITIVE_LANES];
};
static void interface_free(JNIEnv *e,j2rjvm_interface_callsite *site) {
 if(!site)return;
 if(site->handle)(*e)->DeleteGlobalRef(e,site->handle);
 if(site->method_handle)(*e)->DeleteGlobalRef(e,site->method_handle);
 if(site->object)(*e)->DeleteGlobalRef(e,site->object);
 for(int i=0;i<INTERFACE_PRIMITIVE_LANES;i++)if(site->wrappers[i])(*e)->DeleteGlobalRef(e,site->wrappers[i]);
 free(site);
}
static int32_t interface_bootstrap_class(JNIEnv *e,const char *name,jclass *result,void **error) {
 jclass local=(*e)->FindClass(e,name);
 int32_t status=capture(e,error);
 if(status)return status;
 if(!local)return J2RJVM_HOST_RETAIN;
 status=promote(e,local,(void **)result,error);
 (*e)->DeleteLocalRef(e,local);
 return status;
}
static int32_t interface_bootstrap_method(JNIEnv *e,jclass type,const char *name,const char *descriptor,int is_static,jmethodID *result,void **error) {
 *result=is_static?(*e)->GetStaticMethodID(e,type,name,descriptor):(*e)->GetMethodID(e,type,name,descriptor);
 int32_t status=capture(e,error);
 return status?status:(*result?0:J2RJVM_HOST_RETAIN);
}
int32_t j2rjvm_interface_prepare(j2rjvm_vm *vm,const j2rjvm_member *m,j2rjvm_interface_callsite **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 if(!m||m->vm!=vm){END(J2RJVM_HOST_ARGUMENT);}
 if(m->is_constructor||m->is_static||!m->is_interface){END(-108);}
 jint method_flags=0,owner_flags=0;
 status=reflected_modifiers(e,m->reflected,"java/lang/reflect/Method",&method_flags,error);
 if(!status)status=reflected_modifiers(e,m->owner,"java/lang/Class",&owner_flags,error);
 if(status){END(status);}
 if(!(method_flags&1)||!(owner_flags&1)){END(-108);}
 j2rjvm_interface_callsite *site=calloc(1,sizeof(*site));
 if(!site){END(J2RJVM_HOST_RETAIN);}
 site->vm=vm;site->member=m;
 jclass handles=(*e)->FindClass(e,"java/lang/invoke/MethodHandles");
 status=capture(e,error);
 if(!status&&!handles)status=J2RJVM_HOST_RETAIN;
 jclass lookup_class=NULL;
 if(!status){lookup_class=(*e)->FindClass(e,"java/lang/invoke/MethodHandles$Lookup");status=capture(e,error);if(!status&&!lookup_class)status=J2RJVM_HOST_RETAIN;}
 jmethodID public_lookup=NULL,unreflect=NULL,fixed=NULL;
 if(!status)status=interface_bootstrap_method(e,handles,"publicLookup","()Ljava/lang/invoke/MethodHandles$Lookup;",1,&public_lookup,error);
 if(!status)status=interface_bootstrap_method(e,lookup_class,"unreflect","(Ljava/lang/reflect/Method;)Ljava/lang/invoke/MethodHandle;",0,&unreflect,error);
 if(!status)status=interface_bootstrap_class(e,"java/lang/invoke/MethodHandle",&site->method_handle,error);
 if(!status)status=interface_bootstrap_method(e,site->method_handle,"asFixedArity","()Ljava/lang/invoke/MethodHandle;",0,&fixed,error);
 if(!status)status=interface_bootstrap_method(e,site->method_handle,"invokeWithArguments","([Ljava/lang/Object;)Ljava/lang/Object;",0,&site->invoke,error);
 jobject lookup=NULL,raw_handle=NULL,handle=NULL;
 if(!status){lookup=(*e)->CallStaticObjectMethod(e,handles,public_lookup);status=capture(e,error);if(!status&&!lookup)status=J2RJVM_HOST_RETAIN;}
 if(!status){raw_handle=(*e)->CallObjectMethod(e,lookup,unreflect,m->reflected);status=capture(e,error);if(!status&&!raw_handle)status=J2RJVM_HOST_RETAIN;}
 if(!status){handle=(*e)->CallObjectMethod(e,raw_handle,fixed);status=capture(e,error);if(!status&&!handle)status=J2RJVM_HOST_RETAIN;}
 if(!status)status=promote(e,handle,(void **)&site->handle,error);
 if(!status)status=interface_bootstrap_class(e,"java/lang/Object",&site->object,error);
 const char *wrappers[]={"java/lang/Integer","java/lang/Boolean","java/lang/Character","java/lang/Double"};
 const char *box_descriptors[]={"(I)Ljava/lang/Integer;","(Z)Ljava/lang/Boolean;","(C)Ljava/lang/Character;","(D)Ljava/lang/Double;"};
 const char *unbox_names[]={"intValue","booleanValue","charValue","doubleValue"};
 const char *unbox_descriptors[]={"()I","()Z","()C","()D"};
 for(int i=0;i<INTERFACE_PRIMITIVE_LANES&&!status;i++){
  status=interface_bootstrap_class(e,wrappers[i],&site->wrappers[i],error);
  if(!status)status=interface_bootstrap_method(e,site->wrappers[i],"valueOf",box_descriptors[i],1,&site->box[i],error);
  if(!status)status=interface_bootstrap_method(e,site->wrappers[i],unbox_names[i],unbox_descriptors[i],0,&site->unbox[i],error);
 }
 if(status){interface_free(e,site);END(status);}
 *result=site;
 END(0);
}
int32_t j2rjvm_interface_drop(j2rjvm_vm *vm,j2rjvm_interface_callsite *site) {
 if(!site)return 0;
 if(!vm||site->vm!=vm||!vm->java)return J2RJVM_HOST_ARGUMENT;
 JNIEnv *e=NULL;int attached=0;
 jint status=(*vm->java)->GetEnv(vm->java,(void **)&e,JNI_VERSION_1_8);
 if(status==JNI_EDETACHED){
  JavaVMAttachArgs args={JNI_VERSION_1_8,NULL,NULL};
  if((*vm->java)->AttachCurrentThreadAsDaemon(vm->java,(void **)&e,&args)!=JNI_OK)return J2RJVM_HOST_ENV;
  attached=1;
 }else if(status!=JNI_OK)return J2RJVM_HOST_ENV;
 interface_free(e,site);
 if(attached&&(*vm->java)->DetachCurrentThread(vm->java)!=JNI_OK)return J2RJVM_HOST_ENV;
 return 0;
}
int32_t j2rjvm_interface_call(j2rjvm_vm *vm,const j2rjvm_member *m,const j2rjvm_interface_callsite *site,void *receiver,const j2rjvm_value *args,int32_t count,j2rjvm_value *result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 memset(result,0,sizeof(*result));
 START(vm,error);
 if(!m||m->vm!=vm||!site||site->vm!=vm||site->member!=m){END(J2RJVM_HOST_ARGUMENT);}
 if(m->is_constructor||m->is_static||!m->is_interface){END(-108);}
 /* All SOURCE operands have already been evaluated and converted by the caller.
  * Detect a null receiver before transport-only boxing/array allocation. */
 if(!receiver){END(null_receiver(e,error));}
 if(!(*e)->IsInstanceOf(e,receiver,m->owner)){CHECK();END(J2RJVM_HOST_RECEIVER);}
 jvalue *values=NULL;
 status=member_arguments(e,m,args,count,&values,error);
 if(status){END(status);}
 if(count==INT32_MAX){free(values);END(J2RJVM_HOST_ARGUMENT);}
 jobjectArray carrier=(*e)->NewObjectArray(e,count+1,site->object,NULL);
 status=capture(e,error);
 if(!status&&!carrier)status=J2RJVM_HOST_RETAIN;
 if(!status){(*e)->SetObjectArrayElement(e,carrier,0,receiver);status=capture(e,error);}
 for(int32_t i=0;i<count&&!status;i++){
  jobject boxed=NULL;
  if(m->kinds[i]==4)boxed=values[i].l;
  else{
   int lane=interface_primitive_lane(m->kinds[i]);
   if(lane<0){status=-107;break;}
   boxed=(*e)->CallStaticObjectMethodA(e,site->wrappers[lane],site->box[lane],&values[i]);
   status=capture(e,error);
   if(!status&&!boxed)status=J2RJVM_HOST_RETAIN;
  }
  if(!status){(*e)->SetObjectArrayElement(e,carrier,i+1,boxed);status=capture(e,error);}
  if(m->kinds[i]!=4&&boxed)(*e)->DeleteLocalRef(e,boxed);
 }
 free(values);
 if(status){END(status);}
 jobject returned=(*e)->CallObjectMethod(e,site->handle,site->invoke,carrier);
 status=capture(e,error);
 if(status){END(status);}
 result->kind=m->result_kind;
 if(m->result_kind==0){if(returned){END(J2RJVM_HOST_REFERENCE_TYPE);}}
 else if(m->result_kind==4){
  if(returned&&!(*e)->IsInstanceOf(e,returned,m->result_type)){CHECK();END(J2RJVM_HOST_REFERENCE_TYPE);}
  status=promote(e,returned,&result->payload.reference,error);
 }else{
  int lane=interface_primitive_lane(m->result_kind);
  if(lane<0){END(-107);}
  if(!returned||!(*e)->IsInstanceOf(e,returned,site->wrappers[lane])){CHECK();END(J2RJVM_HOST_REFERENCE_TYPE);}
  if(lane==0)result->payload.i=(*e)->CallIntMethod(e,returned,site->unbox[lane]);
  else if(lane==1)result->payload.z=(*e)->CallBooleanMethod(e,returned,site->unbox[lane]);
  else if(lane==2)result->payload.c=(*e)->CallCharMethod(e,returned,site->unbox[lane]);
  else result->payload.d=(*e)->CallDoubleMethod(e,returned,site->unbox[lane]);
  status=capture(e,error);
 }
 END(status);
}

static int32_t member_id(JNIEnv *e,const j2rjvm_member *m,jmethodID *result,void **error) {
 const char *name=(*e)->GetStringUTFChars(e,m->name,NULL);
 int32_t status=capture(e,error);
 if(status)return status;
 if(!name)return J2RJVM_HOST_RETAIN;
 const char *descriptor=(*e)->GetStringUTFChars(e,m->descriptor,NULL);
 status=capture(e,error);
 if(status||!descriptor){(*e)->ReleaseStringUTFChars(e,m->name,name);
 return status?status:J2RJVM_HOST_RETAIN;
 }
 *result=m->is_static?(*e)->GetStaticMethodID(e,m->owner,name,descriptor):(*e)->GetMethodID(e,m->owner,name,descriptor);
 status=capture(e,error);
 (*e)->ReleaseStringUTFChars(e,m->descriptor,descriptor);
 (*e)->ReleaseStringUTFChars(e,m->name,name);
 return status?status:(*result?0:J2RJVM_HOST_RETAIN);
}
#define PLATFORM_VALID() do{if(!m||m->vm!=vm){END(J2RJVM_HOST_ARGUMENT);}}while(0)
int32_t j2rjvm_member_call(j2rjvm_vm *vm,const j2rjvm_member *m,int32_t mode,void *receiver,const j2rjvm_value *args,int32_t count,j2rjvm_value *result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 memset(result,0,sizeof(*result));
 START(vm,error);
 PLATFORM_VALID();
 if(m->is_constructor||mode<0||mode>2||m->is_static!=(mode==2)){END(-109);
 }
 /* Both ID mechanisms measured extra interface initialization on JDK19.
  * Interface execution uses the separately prepared public callsite API. */
 if(mode!=2&&m->is_interface){END(-108);
 }
 if(mode==1&&m->is_abstract){END(-108);
 }
 if(mode==2&&receiver){END(J2RJVM_HOST_ARGUMENT);
 }
 if(mode!=2){
  if(!receiver){END(null_receiver(e,error));
 }
  if(!(*e)->IsInstanceOf(e,receiver,m->owner)){END(J2RJVM_HOST_RECEIVER);
 }
  if(m->is_private){jclass actual=(*e)->GetObjectClass(e,receiver);
 CHECK();
 if(!(*e)->IsSameObject(e,actual,m->owner)){END(-108);
 }}
 }
 jvalue *values=NULL;
 status=member_arguments(e,m,args,count,&values,error);
 if(status){END(status);
 }
 jmethodID id=NULL;
 status=member_id(e,m,&id,error);
 if(status){free(values);
 END(status);
 }
 result->kind=m->result_kind;
 jobject object=NULL;
#define CALL_VALUE(kind,field) do{if(mode==2)result->payload.field=(*e)->CallStatic##kind##MethodA(e,m->owner,id,values);else if(mode==1)result->payload.field=(*e)->CallNonvirtual##kind##MethodA(e,receiver,m->owner,id,values);else result->payload.field=(*e)->Call##kind##MethodA(e,receiver,id,values);}while(0)
 switch(m->result_kind){
 case 0:if(mode==2)(*e)->CallStaticVoidMethodA(e,m->owner,id,values);
 else if(mode==1)(*e)->CallNonvirtualVoidMethodA(e,receiver,m->owner,id,values);
 else (*e)->CallVoidMethodA(e,receiver,id,values);
 break;
 case 1:CALL_VALUE(Int,i);
 break;
 case 2:CALL_VALUE(Boolean,z);
 break;
 case 3:CALL_VALUE(Char,c);
 break;
 case J2RJVM_VALUE_DOUBLE:CALL_VALUE(Double,d);
 break;
 case 4:if(mode==2)object=(*e)->CallStaticObjectMethodA(e,m->owner,id,values);
 else if(mode==1)object=(*e)->CallNonvirtualObjectMethodA(e,receiver,m->owner,id,values);
 else object=(*e)->CallObjectMethodA(e,receiver,id,values);
 break;
 default:free(values);
 END(-107);
 }
#undef CALL_VALUE
 free(values);
 status=capture(e,error);
 if(status){END(status);
 }
 if(m->result_kind==4){if(object&&!(*e)->IsInstanceOf(e,object,m->result_type)){END(J2RJVM_HOST_REFERENCE_TYPE);
 }status=promote(e,object,&result->payload.reference,error);
 }
 END(status);
}
int32_t j2rjvm_member_new(j2rjvm_vm *vm,const j2rjvm_member *m,const j2rjvm_value *args,int32_t count,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 PLATFORM_VALID();
 if(!m->is_constructor){END(-109);
 }
 jvalue *values=NULL;
 status=member_arguments(e,m,args,count,&values,error);
 if(status){END(status);
 }
 jmethodID id=NULL;
 status=member_id(e,m,&id,error);
 if(status){free(values);
 END(status);
 }
 jobject value=(*e)->NewObjectA(e,m->owner,id,values);
 free(values);
 END(promote(e,value,result,error));
}
int32_t j2rjvm_birth_begin(j2rjvm_vm *vm,const j2rjvm_member *m,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 PLATFORM_VALID();
 if(!m->is_constructor){END(-109);
 }
 jobject value=(*e)->AllocObject(e,m->owner);
 END(promote(e,value,result,error));
}
int32_t j2rjvm_birth_finish(j2rjvm_vm *vm,const j2rjvm_member *m,void *receiver,const j2rjvm_value *args,int32_t count,void **error) {
 START(vm,error);
 PLATFORM_VALID();
 if(!m->is_constructor||!receiver){END(-109);
 }
 jclass actual=(*e)->GetObjectClass(e,receiver);
 CHECK();
 if(!(*e)->IsSameObject(e,actual,m->owner)){END(J2RJVM_HOST_RECEIVER);
 }
 jvalue *values=NULL;
 status=member_arguments(e,m,args,count,&values,error);
 if(status){END(status);
 }
 jmethodID id=NULL;
 status=member_id(e,m,&id,error);
 if(status){free(values);
 END(status);
 }
 (*e)->CallNonvirtualVoidMethodA(e,receiver,m->owner,id,values);
 free(values);
 END(0);
}
static int32_t static_field_check(const j2rjvm_field_info *field,int32_t kind,int writing) {
 if(!field||!field->declaring_class||!field->field_type||!field->reflected_field)return J2RJVM_HOST_ARGUMENT;
 if(!field->is_static)return -109;
 if(writing&&field->is_final)return J2RJVM_HOST_FINAL;
 return field->kind==kind?0:J2RJVM_HOST_FIELD_KIND;
}
int32_t j2rjvm_static_get(j2rjvm_vm *vm,const j2rjvm_field_info *field,int32_t kind,j2rjvm_value *result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 memset(result,0,sizeof(*result));
 START(vm,error);
 status=static_field_check(field,kind,0);
 if(status){END(status);
 }jfieldID id=NULL;
 status=field_id(e,field,&id,error);
 if(status){END(status);
 }result->kind=kind;
 switch(kind){case 1:result->payload.i=(*e)->GetStaticIntField(e,field->declaring_class,id);
 break;
 case 2:result->payload.z=(*e)->GetStaticBooleanField(e,field->declaring_class,id);
 break;
 case 3:result->payload.c=(*e)->GetStaticCharField(e,field->declaring_class,id);
 break;
 case 4:{jobject value=(*e)->GetStaticObjectField(e,field->declaring_class,id);
 END(promote(e,value,&result->payload.reference,error));
 }default:END(-107);
 }
 END(0);
}
int32_t j2rjvm_static_set(j2rjvm_vm *vm,const j2rjvm_field_info *field,const j2rjvm_value *value,void **error) {
 if(!value)return J2RJVM_HOST_ARGUMENT;
 START(vm,error);
 status=static_field_check(field,value->kind,1);
 if(status){END(status);
 }
 if(value->kind==2&&value->payload.z>1){END(J2RJVM_HOST_ARGUMENT);
 }
 if(value->kind==4&&value->payload.reference&&!(*e)->IsInstanceOf(e,value->payload.reference,field->field_type)){END(J2RJVM_HOST_REFERENCE_TYPE);
 }
 jfieldID id=NULL;
 status=field_id(e,field,&id,error);
 if(status){END(status);
 }
 switch(value->kind){case 1:(*e)->SetStaticIntField(e,field->declaring_class,id,value->payload.i);
 break;
 case 2:(*e)->SetStaticBooleanField(e,field->declaring_class,id,value->payload.z);
 break;
 case 3:(*e)->SetStaticCharField(e,field->declaring_class,id,value->payload.c);
 break;
 case 4:(*e)->SetStaticObjectField(e,field->declaring_class,id,value->payload.reference);
 break;
 default:END(-107);
 }
 END(0);
}
static int32_t platform_java_error(JNIEnv *e,const char *binary,const char *message,void **error) {
 jclass type=(*e)->FindClass(e,binary);
 int32_t status=capture(e,error);if(status)return status;
 if(!type)return J2RJVM_HOST_RETAIN;
 jint thrown=(*e)->ThrowNew(e,type,message);status=capture(e,error);
 return status?status:(thrown==JNI_OK?J2RJVM_HOST_RETAIN:J2RJVM_HOST_ENV);
}
static int32_t array_size_check(JNIEnv *e,int32_t count,void **error) {
 if(count>=0)return 0;
 char message[32];snprintf(message,sizeof(message),"%d",count);
 return platform_java_error(e,"java/lang/NegativeArraySizeException",message,error);
}
static int32_t array_index_check(JNIEnv *e,jarray array,int32_t index,void **error) {
 jsize count=(*e)->GetArrayLength(e,array);int32_t status=capture(e,error);if(status)return status;
 if(index>=0&&index<count)return 0;
 char message[96];snprintf(message,sizeof(message),"Index %d out of bounds for length %d",index,(int)count);
 return platform_java_error(e,"java/lang/ArrayIndexOutOfBoundsException",message,error);
}
int32_t j2rjvm_array_length(j2rjvm_vm *vm,void *array,int32_t *result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=0;
 START(vm,error);
 if(!array){END(null_receiver(e,error));
 }
 jclass actual=(*e)->GetObjectClass(e,array);
 CHECK();
 jboolean valid=JNI_FALSE;
 status=class_boolean(e,actual,"isArray",&valid,error);
 if(status){END(status);
 }if(!valid){END(J2RJVM_HOST_TYPE);
 }*result=(*e)->GetArrayLength(e,array);
 END(0);
}
int32_t j2rjvm_char_array_new(j2rjvm_vm *vm,int32_t count,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 status=array_size_check(e,count,error);if(status){END(status);}
 jobject array=(*e)->NewCharArray(e,count);
 END(promote(e,array,result,error));
}
int32_t j2rjvm_char_array_get(j2rjvm_vm *vm,void *array,int32_t index,uint16_t *result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=0;
 START(vm,error);
 if(!array){END(null_receiver(e,error));
 }TYPE(array,"[C");
 status=array_index_check(e,array,index,error);if(status){END(status);}
 (*e)->GetCharArrayRegion(e,array,index,1,(jchar *)result);
 END(0);
}
int32_t j2rjvm_char_array_set(j2rjvm_vm *vm,void *array,int32_t index,uint16_t value,void **error) {
 START(vm,error);
 if(!array){END(null_receiver(e,error));
 }TYPE(array,"[C");
 status=array_index_check(e,array,index,error);if(status){END(status);}
 jchar unit=value;
 (*e)->SetCharArrayRegion(e,array,index,1,&unit);
 END(0);
}
int32_t j2rjvm_object_array_new(j2rjvm_vm *vm,void *component,int32_t count,void *initial,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 TYPE(component,"java/lang/Class");
 jboolean primitive=JNI_FALSE;
 status=class_boolean(e,component,"isPrimitive",&primitive,error);
 if(status){END(status);
 }if(primitive){END(J2RJVM_HOST_TYPE);
 }
 if(initial&&!(*e)->IsInstanceOf(e,initial,component)){END(J2RJVM_HOST_REFERENCE_TYPE);
 }
 status=array_size_check(e,count,error);if(status){END(status);}
 jobject array=(*e)->NewObjectArray(e,count,component,initial);
 END(promote(e,array,result,error));
}
int32_t j2rjvm_object_array_get(j2rjvm_vm *vm,void *array,int32_t index,void **result,void **error) {
 if(!result)return J2RJVM_HOST_ARGUMENT;
 *result=NULL;
 START(vm,error);
 if(!array){END(null_receiver(e,error));
 }TYPE(array,"[Ljava/lang/Object;");
 status=array_index_check(e,array,index,error);if(status){END(status);}
 jobject value=(*e)->GetObjectArrayElement(e,array,index);
 END(promote(e,value,result,error));
}
int32_t j2rjvm_object_array_set(j2rjvm_vm *vm,void *array,int32_t index,void *value,void **error) {
 START(vm,error);
 if(!array){END(null_receiver(e,error));
 }TYPE(array,"[Ljava/lang/Object;");
 status=array_index_check(e,array,index,error);if(status){END(status);}
 (*e)->SetObjectArrayElement(e,array,index,value);
 END(0);
}
