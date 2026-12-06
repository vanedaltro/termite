/* Wake a blocking termite_poll from another thread, then post messages from
 * that thread and read them back in order with the poll_posted operation.
 *
 * Build against the C ABI library, for example:
 *   cc -std=c11 -I crates/termite-ffi/include tests/c/wake_poll.c \
 *       -L target/debug -ltermite_ffi -lpthread -o wake-poll
 * tests/verify-snapshot-bindings.sh runs it on Linux and macOS, and the
 * Windows job builds it with MSVC (Win32 threads). */
#if !defined(_WIN32) && !defined(_POSIX_C_SOURCE)
/* Strict -std=c11 hides nanosleep in glibc without a POSIX feature macro. */
#define _POSIX_C_SOURCE 200809L
#endif

#include "termite.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#ifdef _WIN32
#include <windows.h>
#else
#include <pthread.h>
#include <unistd.h>
#endif

enum { MESSAGES = 200 };

struct job {
    TermiteWaker waker;
    int post;
    int failures;
};

static void sleep_ms(unsigned milliseconds) {
#ifdef _WIN32
    Sleep(milliseconds);
#else
    struct timespec delay = {(time_t)(milliseconds / 1000), (long)(milliseconds % 1000) * 1000000L};
    nanosleep(&delay, NULL);
#endif
}

static double now_ms(void) {
    struct timespec now;
    timespec_get(&now, TIME_UTC);
    return (double)now.tv_sec * 1000.0 + (double)now.tv_nsec / 1e6;
}

static void work(struct job *job) {
    sleep_ms(50);
    if (!job->post) {
        if (termite_wake(job->waker) != TERMITE_OK) job->failures++;
        return;
    }
    for (unsigned index = 0; index < MESSAGES; index++) {
        char payload[32];
        int length = snprintf(payload, sizeof payload, "{\"n\":%u}", index);
        if (termite_post(job->waker, index, (const uint8_t *)payload, (size_t)length) != TERMITE_OK)
            job->failures++;
    }
}

#ifdef _WIN32
typedef HANDLE thread_t;
static DWORD WINAPI run(LPVOID argument) {
    work((struct job *)argument);
    return 0;
}
static int start(thread_t *thread, struct job *job) {
    *thread = CreateThread(NULL, 0, run, job, 0, NULL);
    return *thread != NULL;
}
static void join(thread_t thread) {
    WaitForSingleObject(thread, INFINITE);
    CloseHandle(thread);
}
#else
typedef pthread_t thread_t;
static void *run(void *argument) {
    work((struct job *)argument);
    return NULL;
}
static int start(thread_t *thread, struct job *job) {
    return pthread_create(thread, NULL, run, job) == 0;
}
static void join(thread_t thread) { pthread_join(thread, NULL); }
#endif

static int fail(const char *message, TermiteStatus status) {
    fprintf(stderr, "wake-poll: %s (status %d)\n", message, (int)status);
    return 1;
}

/* Run one document operation and copy its reply into `reply`. */
static TermiteStatus runtime(TermiteHandle handle, const char *request, char *reply,
                             size_t capacity) {
    size_t required = 0;
    TermiteStatus status =
        termite_runtime(handle, (const uint8_t *)request, strlen(request));
    if (status != TERMITE_OK) return status;
    status = termite_runtime_reply(handle, (uint8_t *)reply, capacity - 1, &required);
    if (status != TERMITE_OK) return status;
    reply[required] = '\0';
    return TERMITE_OK;
}

int main(void) {
    if (termite_abi_version() >> 16 != 1) return fail("unexpected ABI major", 0);
    uint64_t features = termite_event_loop_features();
    if (!(features & TERMITE_LOOP_WAKE) || !(features & TERMITE_LOOP_POST))
        return fail("the library lacks wake and post", 0);

    TermiteHandle handle = 0;
    TermiteStatus status = termite_open(1, 20, 4, &handle);
    if (status != TERMITE_OK) return fail("open", status);
    TermiteWaker waker = 0;
    status = termite_waker(handle, &waker);
    if (status != TERMITE_OK) return fail("waker", status);

    /* A wake from another thread ends a 30 second poll early. */
    struct job wake = {waker, 0, 0};
    thread_t thread;
    if (!start(&thread, &wake)) return fail("thread", 0);
    double started = now_ms();
    TermiteEvent event;
    memset(&event, 0xFF, sizeof event);
    status = termite_poll(handle, 30000, &event);
    double elapsed = now_ms() - started;
    join(thread);
    if (status != TERMITE_OK) return fail("poll", status);
    if (event.kind != TERMITE_IDLE || wake.failures) return fail("wake outcome", 0);
    if (elapsed > 10000.0) return fail("the wake did not interrupt the poll", 0);

    /* Posted messages arrive once, in posting order. */
    struct job post = {waker, 1, 0};
    if (!start(&thread, &post)) return fail("thread", 0);
    unsigned received = 0;
    char reply[256];
    while (received < MESSAGES) {
        if (now_ms() - started > 60000.0) return fail("messages stopped arriving", 0);
        status = termite_poll(handle, 1000, &event);
        if (status != TERMITE_OK) return fail("poll", status);
        for (;;) {
            status = runtime(handle, "{\"op\":\"poll_posted\"}", reply, sizeof reply);
            if (status != TERMITE_OK) return fail("poll_posted", status);
            if (strcmp(reply, "null") == 0) break;
            const char *tag = strstr(reply, "\"tag\":");
            if (!tag || strtoull(tag + 6, NULL, 10) != received) return fail(reply, 0);
            char expected[32];
            snprintf(expected, sizeof expected, "\"payload\":\"{\\\"n\\\":%u}\"", received);
            if (!strstr(reply, expected)) return fail(reply, 0);
            received++;
        }
    }
    join(thread);
    if (post.failures) return fail("post", 0);

    int64_t deadline = 0;
    status = termite_next_deadline_ms(handle, &deadline);
    if (status != TERMITE_OK || deadline != -1) return fail("next deadline", status);
    intptr_t ready = 0;
    status = termite_wait_handle(handle, &ready);
    if (status != TERMITE_OK) return fail("wait handle", status);

    status = termite_close(handle);
    if (status != TERMITE_OK) return fail("close", status);
    if (termite_wake(waker) != TERMITE_INVALID_HANDLE) return fail("waker outlived close", 0);
    printf("C: a thread woke a blocking poll after %.0f ms and posted %u ordered messages\n",
           elapsed, received);
    return 0;
}
