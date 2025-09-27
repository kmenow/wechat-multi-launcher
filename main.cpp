#include <MMKV/MMKV.h>
#include <algorithm>
#include <cstdint>
#include <filesystem>
#include <iomanip>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>

namespace fs = std::filesystem;

#if defined(MMKV_APPLE)
using MMKVClass = mmkv::MMKV;
constexpr auto kMMKVSingleProcess = mmkv::MMKV_SINGLE_PROCESS;
#else
using MMKVClass = ::MMKV;
constexpr auto kMMKVSingleProcess = ::MMKV_SINGLE_PROCESS;
#endif

namespace {

void printEntry(MMKVClass *store, const std::string &key) {
    std::string strValue;
    if (store->getString(key, strValue)) {
        std::cout << "  " << key << " = \"" << strValue << "\"" << std::endl;
        return;
    }

    bool hasValue = false;
    const bool boolValue = store->getBool(key, false, &hasValue);
    if (hasValue) {
        std::cout << "  " << key << " = " << std::boolalpha << boolValue << std::noboolalpha << " (bool)" << std::endl;
        return;
    }

    hasValue = false;
    const auto int32Value = store->getInt32(key, 0, &hasValue);
    if (hasValue) {
        std::cout << "  " << key << " = " << int32Value << " (int32)" << std::endl;
        return;
    }

    hasValue = false;
    const auto int64Value = store->getInt64(key, 0, &hasValue);
    if (hasValue) {
        std::cout << "  " << key << " = " << int64Value << " (int64)" << std::endl;
        return;
    }

    hasValue = false;
    const auto uint64Value = store->getUInt64(key, 0, &hasValue);
    if (hasValue) {
        std::cout << "  " << key << " = " << uint64Value << " (uint64)" << std::endl;
        return;
    }

    hasValue = false;
    const auto doubleValue = store->getDouble(key, 0.0, &hasValue);
    if (hasValue) {
        std::cout << "  " << key << " = " << doubleValue << " (double)" << std::endl;
        return;
    }

    const auto bytes = store->getBytes(key);
    if (bytes.length() > 0) {
        std::cout << "  " << key << " = 0x";
        const auto *data = static_cast<const uint8_t *>(bytes.getPtr());
        for (size_t index = 0; index < bytes.length(); ++index) {
            std::cout << std::hex << std::setw(2) << std::setfill('0') << static_cast<int>(data[index]);
        }
        std::cout << std::dec << " (" << bytes.length() << " bytes)" << std::endl;
        return;
    }

    std::cout << "  " << key << " = <empty>" << std::endl;
}

void dumpStore(MMKVClass *store) {
    auto keys = store->allKeys();
    if (keys.empty()) {
        std::cout << "  (no entries)" << std::endl;
        return;
    }

    std::sort(keys.begin(), keys.end());
    for (const auto &key : keys) {
        printEntry(store, key);
    }
}

} // namespace

int main() {
    try {
        const fs::path storageRoot = fs::current_path() / "mmkv_storage";
        std::error_code ec;
        fs::create_directories(storageRoot, ec);
        if (ec) {
            std::cerr << "Failed to create MMKV root directory: " << ec.message() << std::endl;
            return 1;
        }

        const auto storageRootNative = storageRoot.native();
        MMKVClass::initializeMMKV(storageRootNative);

        std::string initialKey = "xwechat_crypt_key"; // 16-byte AES key

        auto reopened = MMKVClass::mmkvWithID("upgrade_v4", kMMKVSingleProcess, &initialKey);
        if (!reopened) {
            std::cerr << "Reopening with initial key failed" << std::endl;
            return 1;
        }
        MMKV::setLogLevel(MMKVLogNone);

        std::cout << "Found " << reopened->count() << " entries:" << std::endl;
        dumpStore(reopened);

        reopened->close();
        return 0;
    } catch (const std::exception &ex) {
        std::cerr << "Unexpected failure: " << ex.what() << std::endl;
        return 1;
    }
}
