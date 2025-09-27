#include "bridge.h"

#include "Core/MMKV.h"
#include "Core/MMKVLog.h"
#include "Core/MMBuffer.h"

#include <algorithm>
#include <cstdlib>
#include <cstring>
#include <iomanip>
#include <mutex>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>
#ifdef __OBJC__
#import <Foundation/Foundation.h>
#endif

struct mmkv_bridge_handle {
  MMKV_NAMESPACE_PREFIX::MMKV *instance;
};

namespace {
std::once_flag g_init_flag;
std::mutex g_open_mutex;
thread_local std::string g_last_error;

void set_error(std::string message) { g_last_error = std::move(message); }

void append_escaped(std::string &out, const std::string &value) {
  out.push_back('"');
  for (unsigned char ch : value) {
    switch (ch) {
    case '\\':
      out += "\\\\";
      break;
    case '"':
      out += "\\\"";
      break;
    case '\b':
      out += "\\b";
      break;
    case '\f':
      out += "\\f";
      break;
    case '\n':
      out += "\\n";
      break;
    case '\r':
      out += "\\r";
      break;
    case '\t':
      out += "\\t";
      break;
    default:
      if (ch < 0x20) {
        std::ostringstream oss;
        oss << "\\u" << std::hex << std::setw(4) << std::setfill('0')
            << static_cast<int>(ch);
        out += oss.str();
      } else {
        out.push_back(static_cast<char>(ch));
      }
      break;
    }
  }
  out.push_back('"');
}

std::string bytes_to_hex(const void *data, size_t len) {
  auto bytes = static_cast<const unsigned char *>(data);
  std::string out;
  out.reserve(len * 2);
  static const char *kHex = "0123456789abcdef";
  for (size_t i = 0; i < len; ++i) {
    out.push_back(kHex[bytes[i] >> 4]);
    out.push_back(kHex[bytes[i] & 0x0F]);
  }
  return out;
}

bool is_valid_utf8(const std::string &value) {
  const unsigned char *data = reinterpret_cast<const unsigned char *>(value.data());
  size_t i = 0;
  size_t len = value.size();
  while (i < len) {
    unsigned char c = data[i];
    size_t extra = 0;
    if (c <= 0x7F) {
      ++i;
      continue;
    } else if ((c >> 5) == 0x6) {
      extra = 1;
      if (c < 0xC2) {
        return false; // overlong two-byte sequence
      }
    } else if ((c >> 4) == 0xE) {
      extra = 2;
    } else if ((c >> 3) == 0x1E) {
      extra = 3;
    } else {
      return false;
    }
    if (i + extra >= len) {
      return false;
    }
    for (size_t j = 1; j <= extra; ++j) {
      if ((data[i + j] >> 6) != 0x2) {
        return false;
      }
    }
    // UTF-8 restricts code points to U+10FFFF
    if (extra == 3) {
      unsigned char c1 = data[i + 1];
      if (c == 0xF4 && c1 > 0x8F) {
        return false;
      }
      if (c > 0xF4) {
        return false;
      }
    }
    i += extra + 1;
  }
  return true;
}

std::string build_json_for_instance(MMKV_NAMESPACE_PREFIX::MMKV *mmkv) {
  std::vector<std::string> keys = mmkv->allKeys();
  std::sort(keys.begin(), keys.end());

  std::string json;
  json.push_back('{');
  bool first = true;

  for (const auto &key : keys) {
    if (!first) {
      json.push_back(',');
    }
    first = false;

    append_escaped(json, key);
    json.push_back(':');

    std::string stringValue;
    if (mmkv->getString(key, stringValue)) {
      if (is_valid_utf8(stringValue)) {
        append_escaped(json, stringValue);
      } else {
        std::string hex = bytes_to_hex(stringValue.data(), stringValue.size());
        std::string wrapped = "0x" + hex;
        append_escaped(json, wrapped);
      }
      continue;
    }

    bool hasBool = false;
    bool boolValue = mmkv->getBool(key, false, &hasBool);
    if (hasBool) {
      json += boolValue ? "true" : "false";
      continue;
    }

    bool hasInt32 = false;
    int32_t int32Value = mmkv->getInt32(key, 0, &hasInt32);
    if (hasInt32) {
      json += std::to_string(int32Value);
      continue;
    }

    bool hasInt64 = false;
    int64_t int64Value = mmkv->getInt64(key, 0, &hasInt64);
    if (hasInt64) {
      json += std::to_string(int64Value);
      continue;
    }

    bool hasUInt64 = false;
    uint64_t uint64Value = mmkv->getUInt64(key, 0, &hasUInt64);
    if (hasUInt64) {
      json += std::to_string(uint64Value);
      continue;
    }

    bool hasDouble = false;
    double doubleValue = mmkv->getDouble(key, 0.0, &hasDouble);
    if (hasDouble) {
      std::ostringstream oss;
      oss << doubleValue;
      json += oss.str();
      continue;
    }

    bool has_bytes = false;
#ifdef __OBJC__
    mmkv::MMBuffer bytes;
    {
      NSString *ns_key = [[NSString alloc] initWithBytes:key.data()
                                                  length:key.size()
                                                encoding:NSUTF8StringEncoding];
      if (ns_key) {
        bytes = mmkv->getBytes(ns_key);
        has_bytes = bytes.length() > 0;
        [ns_key release];
      }
    }
#else
    mmkv::MMBuffer bytes = mmkv->getBytes(key);
    has_bytes = bytes.length() > 0;
#endif
    if (has_bytes) {
      std::string hex = bytes_to_hex(bytes.getPtr(), bytes.length());
      std::string wrapped = "0x" + hex;
      append_escaped(json, wrapped);
      continue;
    }

    json += "null";
  }

  json.push_back('}');
  return json;
}

} // namespace

void mmkv_bridge_initialize(const char *root_dir) {
  std::call_once(g_init_flag, [root_dir] {
    MMKVPath_t path;
    if (root_dir && root_dir[0] != '\0') {
      path = string2MMKVPath_t(root_dir);
    } else {
      path = string2MMKVPath_t(".");
    }
    MMKV_NAMESPACE_PREFIX::MMKV::initializeMMKV(path);
  });
}

mmkv_bridge_handle *mmkv_bridge_open(const char *root_dir, const char *mmap_id,
                                     const uint8_t *crypt_key,
                                     size_t crypt_key_len) {
  mmkv_bridge_clear_error();

  if (mmap_id == nullptr || mmap_id[0] == '\0') {
    set_error("mmap_id must not be empty");
    return nullptr;
  }

  mmkv_bridge_initialize(root_dir);

  std::lock_guard<std::mutex> lock(g_open_mutex);

  MMKVPath_t root_path;
  if (root_dir && root_dir[0] != '\0') {
    root_path = string2MMKVPath_t(root_dir);
  } else {
    root_path = MMKV_NAMESPACE_PREFIX::MMKV::getRootDir();
  }

  std::string key;
  const std::string *key_ptr = nullptr;
  if (crypt_key && crypt_key_len > 0) {
    key.assign(reinterpret_cast<const char *>(crypt_key), crypt_key_len);
    key_ptr = &key;
  }

  auto *instance = MMKV_NAMESPACE_PREFIX::MMKV::mmkvWithID(mmap_id,
                                                           MMKV_NAMESPACE_PREFIX::MMKVMode::MMKV_SINGLE_PROCESS,
                                                           key_ptr, &root_path);
  if (!instance) {
    set_error("failed to open mmkv instance");
    return nullptr;
  }

  auto *handle = new mmkv_bridge_handle{instance};
  return handle;
}

bool mmkv_bridge_clear_all(mmkv_bridge_handle *handle) {
  if (!handle || !handle->instance) {
    set_error("invalid handle");
    return false;
  }
  handle->instance->clearAll();
  return true;
}

bool mmkv_bridge_set_string(mmkv_bridge_handle *handle,
                            const char *key,
                            const char *value,
                            size_t value_len) {
  if (!handle || !handle->instance || !key) {
    set_error("invalid parameter");
    return false;
  }

  std::string str_value;
  if (value_len > 0) {
    if (!value) {
      set_error("invalid string buffer");
      return false;
    }
    str_value.assign(value, value + value_len);
  } else {
    str_value.clear();
  }

  bool ok = handle->instance->set(str_value, std::string(key));
  if (!ok) {
    set_error("failed to set string");
  }
  return ok;
}

bool mmkv_bridge_set_bool(mmkv_bridge_handle *handle,
                          const char *key,
                          bool value) {
  if (!handle || !handle->instance || !key) {
    set_error("invalid parameter");
    return false;
  }
  bool ok = handle->instance->set(value, std::string(key));
  if (!ok) {
    set_error("failed to set bool");
  }
  return ok;
}

bool mmkv_bridge_set_int32(mmkv_bridge_handle *handle,
                           const char *key,
                           int32_t value) {
  if (!handle || !handle->instance || !key) {
    set_error("invalid parameter");
    return false;
  }
  bool ok = handle->instance->set(value, std::string(key));
  if (!ok) {
    set_error("failed to set int32");
  }
  return ok;
}

bool mmkv_bridge_set_int64(mmkv_bridge_handle *handle,
                           const char *key,
                           int64_t value) {
  if (!handle || !handle->instance || !key) {
    set_error("invalid parameter");
    return false;
  }
  bool ok = handle->instance->set(value, std::string(key));
  if (!ok) {
    set_error("failed to set int64");
  }
  return ok;
}

bool mmkv_bridge_set_uint64(mmkv_bridge_handle *handle,
                            const char *key,
                            uint64_t value) {
  if (!handle || !handle->instance || !key) {
    set_error("invalid parameter");
    return false;
  }
  bool ok = handle->instance->set(value, std::string(key));
  if (!ok) {
    set_error("failed to set uint64");
  }
  return ok;
}

bool mmkv_bridge_set_double(mmkv_bridge_handle *handle,
                            const char *key,
                            double value) {
  if (!handle || !handle->instance || !key) {
    set_error("invalid parameter");
    return false;
  }
  bool ok = handle->instance->set(value, std::string(key));
  if (!ok) {
    set_error("failed to set double");
  }
  return ok;
}

bool mmkv_bridge_set_bytes(mmkv_bridge_handle *handle,
                           const char *key,
                           const uint8_t *data,
                           size_t data_len) {
  if (!handle || !handle->instance || !key) {
    set_error("invalid parameter");
    return false;
  }
  if (data_len > 0 && data == nullptr) {
    set_error("invalid bytes buffer");
    return false;
  }

  mmkv::MMBuffer buffer(data_len);
  if (data_len > 0) {
    std::memcpy(buffer.getPtr(), data, data_len);
  }

  bool ok = handle->instance->set(buffer, std::string(key));
  if (!ok) {
    set_error("failed to set bytes");
  }
  return ok;
}

bool mmkv_bridge_sync(mmkv_bridge_handle *handle) {
  if (!handle || !handle->instance) {
    set_error("invalid handle");
    return false;
  }
  handle->instance->sync(MMKV_NAMESPACE_PREFIX::MMKV_SYNC);
  return true;
}
void mmkv_bridge_close(mmkv_bridge_handle *handle) {
  if (!handle) {
    return;
  }
  if (handle->instance) {
    handle->instance->close();
    handle->instance = nullptr;
  }
  delete handle;
}

mmkv_bridge_string mmkv_bridge_dump_json(mmkv_bridge_handle *handle) {
  mmkv_bridge_string result{nullptr, 0};
  if (!handle || !handle->instance) {
    set_error("invalid handle");
    return result;
  }

  try {
    std::string json = build_json_for_instance(handle->instance);
    auto *buffer = static_cast<char *>(std::malloc(json.size()));
    if (!buffer) {
      set_error("allocation failure");
      return result;
    }
    std::memcpy(buffer, json.data(), json.size());
    result.data = buffer;
    result.len = json.size();
    return result;
  } catch (const std::exception &ex) {
    set_error(ex.what());
  } catch (...) {
    set_error("unknown error while dumping mmkv");
  }
  return result;
}

void mmkv_bridge_string_free(mmkv_bridge_string str) {
  if (str.data) {
    std::free(const_cast<char *>(str.data));
  }
}

const char *mmkv_bridge_last_error(void) {
  return g_last_error.empty() ? nullptr : g_last_error.c_str();
}

void mmkv_bridge_clear_error(void) { g_last_error.clear(); }
