#ifndef MMKV_BRIDGE_BRIDGE_H
#define MMKV_BRIDGE_BRIDGE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct mmkv_bridge_handle mmkv_bridge_handle;

typedef struct {
  const char *data;
  size_t len;
} mmkv_bridge_string;

void mmkv_bridge_initialize(const char *root_dir);
mmkv_bridge_handle *mmkv_bridge_open(const char *root_dir,
                                     const char *mmap_id,
                                     const uint8_t *crypt_key,
                                     size_t crypt_key_len);
void mmkv_bridge_close(mmkv_bridge_handle *handle);

mmkv_bridge_string mmkv_bridge_dump_json(mmkv_bridge_handle *handle);
void mmkv_bridge_string_free(mmkv_bridge_string str);

bool mmkv_bridge_clear_all(mmkv_bridge_handle *handle);
bool mmkv_bridge_set_string(mmkv_bridge_handle *handle,
                            const char *key,
                            const char *value,
                            size_t value_len);
bool mmkv_bridge_set_bool(mmkv_bridge_handle *handle,
                          const char *key,
                          bool value);
bool mmkv_bridge_set_int32(mmkv_bridge_handle *handle,
                           const char *key,
                           int32_t value);
bool mmkv_bridge_set_int64(mmkv_bridge_handle *handle,
                           const char *key,
                           int64_t value);
bool mmkv_bridge_set_uint64(mmkv_bridge_handle *handle,
                            const char *key,
                            uint64_t value);
bool mmkv_bridge_set_double(mmkv_bridge_handle *handle,
                            const char *key,
                            double value);
bool mmkv_bridge_set_bytes(mmkv_bridge_handle *handle,
                           const char *key,
                           const uint8_t *data,
                           size_t data_len);
bool mmkv_bridge_sync(mmkv_bridge_handle *handle);

const char *mmkv_bridge_last_error(void);
void mmkv_bridge_clear_error(void);

#ifdef __cplusplus
}
#endif

#endif // MMKV_BRIDGE_BRIDGE_H
