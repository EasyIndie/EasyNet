#ifndef EASYNET_CORE_IOS_H
#define EASYNET_CORE_IOS_H

#ifdef __cplusplus
extern "C" {
#endif

/// Calls the EasyNet mobile bridge. Returns a heap-allocated JSON string that
/// must be released with easynet_free_string().
char *easynet_call(const char *method, const char *args, const char *state_dir);

/// Event callback for streaming bridge methods (for example deploy logs).
typedef void (*easynet_event_callback)(const char *text, void *context);

/// Calls the shared mobile bridge with a streaming event callback. The callback
/// receives text chunks synchronously on the calling thread.
char *easynet_call_with_events(const char *method, const char *args,
                               const char *state_dir,
                               easynet_event_callback callback, void *context);

/// Frees a string returned by easynet_call() or easynet_call_with_events().
void easynet_free_string(char *ptr);

/// Installs the 32-byte platform master key for encrypted local secrets.
/// Returns 1 on success, 0 on invalid input.
int easynet_set_secret_key(const unsigned char *key, unsigned long len);

#ifdef __cplusplus
}
#endif

#endif
