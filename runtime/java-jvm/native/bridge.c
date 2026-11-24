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
static jobject JNICALL callback_thunk(JNIEnv *e,jclass bridge,jint operation,jobject receiver,jobjectArray arguments) {
 /* No JNIEnv call or borrowed pointer access precedes this permanent gate. */
 pthread_mutex_lock(&callbacks.mutex);
 if(!callbacks.alive){pthread_mutex_unlock(&callbacks.mutex);callback_host_failure("entry after JVM shutdown admission closed");}
 ++callbacks.entries;
 int admitted=callbacks.open;
 void *context=NULL;
 j2rjvm_callback_fn invoke=NULL;
 jobject expected=NULL;
 if(admitted){++callbacks.handlers;context=callbacks.context;invoke=callbacks.invoke;expected=callbacks.bridge;}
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
int32_t j2rjvm_callbacks_begin(j2rjvm_vm *vm,void *bridge_class,j2rjvm_callback_fn invoke,void *context,void **error) {
 if(!invoke||!context)return J2RJVM_HOST_ARGUMENT;
 START(vm,error);
 TYPE(bridge_class,"java/lang/Class");
 status=callback_bridge_contract(e,bridge_class,error);if(status){END(status);}
 jobject retained=(*e)->NewGlobalRef(e,bridge_class);CHECK();if(!retained){END(J2RJVM_HOST_RETAIN);}
 retired_callback_class *registration=calloc(1,sizeof(*registration));
 if(!registration){(*e)->DeleteGlobalRef(e,retained);END(J2RJVM_HOST_RETAIN);}
 registration->bridge=retained;
 pthread_mutex_lock(&callbacks.mutex);
 if(callbacks.vm!=vm||!callbacks.alive||callbacks.open||callbacks.bridge){
  pthread_mutex_unlock(&callbacks.mutex);(*e)->DeleteGlobalRef(e,retained);free(registration);END(-103);
 }
 for(retired_callback_class *prior=callbacks.retired;prior;prior=prior->next){
  if((*e)->IsSameObject(e,prior->bridge,bridge_class)){
   pthread_mutex_unlock(&callbacks.mutex);(*e)->DeleteGlobalRef(e,retained);free(registration);END(-106);
  }
 }
 callbacks.registration=registration;
 callbacks.open=1;callbacks.bridge=retained;callbacks.context=context;callbacks.invoke=invoke;
 pthread_mutex_unlock(&callbacks.mutex);
 JNINativeMethod method={"invoke","(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",(void *)callback_thunk};
 jint registered=(*e)->RegisterNatives(e,bridge_class,&method,1);
 status=capture(e,error);
 if(status||registered!=JNI_OK){
  void *rollback_error=NULL;
  j2rjvm_callbacks_end(vm,&rollback_error);
  if(rollback_error)(*e)->DeleteGlobalRef(e,rollback_error);
  END(status?status:J2RJVM_HOST_ENV);
 }
 status=leave(&s,0,error);
 if(status){
  void *rollback_error=NULL;
  j2rjvm_callbacks_end(vm,&rollback_error);
  if(rollback_error)j2rjvm_global_delete(vm,rollback_error);
 }
 return status;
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
 callbacks.context=NULL;callbacks.invoke=NULL;callbacks.bridge=NULL;
 callbacks.registration->next=callbacks.retired;
 callbacks.retired=callbacks.registration;
 callbacks.registration=NULL;
 pthread_mutex_unlock(&callbacks.mutex);
 return status;
}
