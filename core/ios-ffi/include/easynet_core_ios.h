#ifndef EASYNET_CORE_IOS_H
#define EASYNET_CORE_IOS_H

#ifdef __cplusplus
extern "C" {
#endif

/// Calls the EasyNet mobile bridge. Returns a heap-allocated JSON string that
/// must be released with easynet_free_string().
char *easynet_call(const char *method, const char *args, const char *state_dir);

/// Frees a string returned by easynet_call().
void easynet_free_string(char *ptr);

/// Installs the 32-byte platform master key for encrypted local secrets.
/// Returns 1 on success, 0 on invalid input.
int easynet_set_secret_key(const unsigned char *key, unsigned long len);

#ifdef __cplusplus
}
#endif

#endif
