// Android pthread-key multiplexer (see build.rs).
#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>

int __real_pthread_key_create(pthread_key_t *, void (*)(void *));
int __real_pthread_key_delete(pthread_key_t);
void *__real_pthread_getspecific(pthread_key_t);
int __real_pthread_setspecific(pthread_key_t, const void *);

// Virtual keys are real-looking small numbers offset far above anything bionic hands out (< 128).
#define VBASE 0x40000000u
#define MAX_VKEYS 4096

struct slot { atomic_int used; void (*dtor)(void *); };
static struct slot slots[MAX_VKEYS];
static atomic_uint next_slot = 0;
static pthread_mutex_t slots_lock = PTHREAD_MUTEX_INITIALIZER;

static pthread_key_t table_key;
static pthread_once_t table_once = PTHREAD_ONCE_INIT;
static int table_ok = 0;

struct table { uint32_t cap; void *v[]; };

static void table_dtor(void *p);

static void make_table_key(void) {
    table_ok = __real_pthread_key_create(&table_key, table_dtor) == 0;
}

static int is_virtual(pthread_key_t k) {
    return (uint32_t)k >= VBASE && (uint32_t)k < VBASE + MAX_VKEYS;
}

int __wrap_pthread_key_create(pthread_key_t *out, void (*dtor)(void *)) {
    pthread_once(&table_once, make_table_key);
    if (!table_ok) return __real_pthread_key_create(out, dtor);
    pthread_mutex_lock(&slots_lock);
    unsigned i = atomic_load(&next_slot);
    if (i >= MAX_VKEYS) { pthread_mutex_unlock(&slots_lock); return EAGAIN; }
    slots[i].dtor = dtor;
    atomic_store(&slots[i].used, 1);
    atomic_store(&next_slot, i + 1);
    pthread_mutex_unlock(&slots_lock);
    *out = (pthread_key_t)(VBASE + i);
    return 0;
}

int __wrap_pthread_key_delete(pthread_key_t k) {
    if (!is_virtual(k)) return __real_pthread_key_delete(k);
    unsigned i = (uint32_t)k - VBASE;
    atomic_store(&slots[i].used, 0);
    slots[i].dtor = 0;
    return 0;
}

void *__wrap_pthread_getspecific(pthread_key_t k) {
    if (!is_virtual(k)) return __real_pthread_getspecific(k);
    struct table *t = __real_pthread_getspecific(table_key);
    unsigned i = (uint32_t)k - VBASE;
    if (!t || i >= t->cap) return 0;
    return t->v[i];
}

int __wrap_pthread_setspecific(pthread_key_t k, const void *val) {
    if (!is_virtual(k)) return __real_pthread_setspecific(k, val);
    unsigned i = (uint32_t)k - VBASE;
    struct table *t = __real_pthread_getspecific(table_key);
    if (!t || i >= t->cap) {
        if (!val) return 0;
        uint32_t need = atomic_load(&next_slot);
        if (need <= i) need = i + 1;
        struct table *n = calloc(1, sizeof(struct table) + sizeof(void *) * need);
        if (!n) return ENOMEM;
        n->cap = need;
        if (t) for (uint32_t j = 0; j < t->cap; j++) n->v[j] = t->v[j];
        int r = __real_pthread_setspecific(table_key, n);
        if (r != 0) { free(n); return r; }
        free(t);
        t = n;
    }
    t->v[i] = (void *)val;
    return 0;
}

// Thread exit: bionic cleared table_key before calling us. Put the table back so destructors
// that read or write other thread locals still find their values, then run every destructor
// like bionic does (up to PTHREAD_DESTRUCTOR_ITERATIONS rounds, only for non-NULL values).
static void table_dtor(void *p) {
    struct table *t = p;
    __real_pthread_setspecific(table_key, t);
    for (int round = 0; round < PTHREAD_DESTRUCTOR_ITERATIONS; round++) {
        int again = 0;
        unsigned n = atomic_load(&next_slot);
        if (n > t->cap) n = t->cap;
        for (unsigned i = 0; i < n; i++) {
            void *v = t->v[i];
            void (*d)(void *) = slots[i].dtor;
            if (v && d && atomic_load(&slots[i].used)) {
                t->v[i] = 0;
                d(v);
            }
        }
        n = atomic_load(&next_slot);
        if (n > t->cap) n = t->cap;
        for (unsigned i = 0; i < n; i++)
            if (t->v[i] && slots[i].dtor && atomic_load(&slots[i].used)) { again = 1; break; }
        if (!again) break;
    }
    __real_pthread_setspecific(table_key, 0);
    free(t);
}
